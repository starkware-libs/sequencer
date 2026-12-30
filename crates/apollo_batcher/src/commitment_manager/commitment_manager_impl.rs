use std::num::NonZeroUsize;
use std::sync::Arc;

use apollo_batcher_config::config::{
    BatcherConfig,
    CommitmentManagerConfig,
    FirstBlockWithPartialBlockHash,
};
use apollo_committer_types::committer_types::{
    CommitBlockRequest,
    CommitBlockResponse,
    ReadPathsAndCommitBlockRequest,
    RevertBlockRequest,
};
use apollo_committer_types::communication::{CommitterRequestLabelValue, SharedCommitterClient};
use apollo_storage::accessed_keys::AccessedKeys as StorageAccessedKeys;
use lru::LruCache;
use starknet_api::block::{BlockHash, BlockNumber};
use starknet_api::block_hash::block_hash_calculator::{
    calculate_block_hash,
    PartialBlockHashComponents,
};
use starknet_api::core::StateDiffCommitment;
use starknet_api::state::ThinStateDiff;
use starknet_committer::patricia_merkle_tree::types::CompressedStateCommitmentInfos;
use tokio::sync::mpsc::error::{TryRecvError, TrySendError};
use tokio::sync::mpsc::{channel, Receiver, Sender};
use tokio::time::{sleep, Duration};
use tracing::{debug, info, warn};

use crate::batcher::{BatcherStorageReader, BatcherStorageWriter};
use crate::commitment_manager::errors::CommitmentManagerError;
use crate::commitment_manager::state_committer::{StateCommitter, StateCommitterTrait};
use crate::commitment_manager::types::{
    CommitmentTaskOutput,
    CommitterTaskInput,
    CommitterTaskOutput,
    FinalBlockCommitment,
    RevertTaskOutput,
    TaskTimer,
};
use crate::metrics::{
    COMMITMENT_MANAGER_COMMIT_BLOCK_COUNT,
    COMMITMENT_MANAGER_COMMIT_BLOCK_LATENCY,
    COMMITMENT_MANAGER_NUM_COMMIT_RESULTS,
    COMMITMENT_MANAGER_REVERT_BLOCK_COUNT,
    COMMITMENT_MANAGER_REVERT_BLOCK_LATENCY,
    GLOBAL_ROOT_HEIGHT,
};

// TODO(Amos): Add this to config.
const TASK_SEND_RETRY_DELAY: Duration = Duration::from_millis(100);
const N_RECENT_BLOCK_HASHES: NonZeroUsize = NonZeroUsize::new(30).unwrap();
const N_RECENT_STATE_COMMITMENT_INFOS: NonZeroUsize = NonZeroUsize::new(20).unwrap();

pub(crate) type CommitmentManagerResult<T> = Result<T, CommitmentManagerError>;
pub(crate) type ApolloCommitmentManager = CommitmentManager<StateCommitter>;

/// Encapsulates the block hash calculation logic.
// TODO(Amos): Add storage reader & storage writer fields.
pub(crate) struct CommitmentManager<S: StateCommitterTrait> {
    pub(crate) tasks_sender: Sender<CommitterTaskInput>,
    pub(crate) results_receiver: Receiver<CommitterTaskOutput>,
    pub(crate) config: CommitmentManagerConfig,
    pub(crate) commitment_task_offset: BlockNumber,
    #[expect(dead_code)]
    pub(crate) state_committer: S,
    pub(crate) task_timer: TaskTimer,
    pub(crate) recent_block_hashes_cache: LruCache<BlockNumber, BlockHash>,
    pub(crate) recent_state_commitment_infos_cache:
        LruCache<BlockNumber, CompressedStateCommitmentInfos>,
}

impl<S: StateCommitterTrait> CommitmentManager<S> {
    // Public methods.

    /// Creates and initializes the commitment manager.
    pub(crate) async fn create_commitment_manager<R: BatcherStorageReader + ?Sized>(
        commitment_manager_config: &CommitmentManagerConfig,
        storage_reader: Arc<R>,
        committer_client: SharedCommitterClient,
    ) -> Self {
        let global_root_height = storage_reader
            .global_root_height()
            .expect("Failed to get global root height from storage.");
        info!("Initializing commitment manager.");
        CommitmentManager::initialize(
            commitment_manager_config,
            global_root_height,
            committer_client,
        )
    }

    pub(crate) fn get_commitment_task_offset(&self) -> BlockNumber {
        self.commitment_task_offset
    }

    /// Adds a commitment task to the state committer. If the task height does not match the
    /// task offset, an error is returned.
    #[expect(clippy::too_many_arguments)]
    pub(crate) async fn add_commitment_task<
        R: BatcherStorageReader + ?Sized,
        W: BatcherStorageWriter + ?Sized,
    >(
        &mut self,
        height: BlockNumber,
        state_diff: ThinStateDiff,
        state_diff_commitment: Option<StateDiffCommitment>,
        first_block_with_partial_block_hash: &Option<FirstBlockWithPartialBlockHash>,
        storage_reader: Arc<R>,
        storage_writer: &mut Box<W>,
        // When present, the task issues `ReadPathsAndCommitBlock` to also fetch the Patricia
        // witnesses; otherwise it falls back to `CommitBlock`.
        accessed_keys: Option<StorageAccessedKeys>,
    ) -> CommitmentManagerResult<()> {
        if height != self.commitment_task_offset {
            return Err(CommitmentManagerError::WrongCommitmentTaskHeight {
                expected: self.commitment_task_offset,
                actual: height,
                state_diff_commitment,
            });
        }
        let commit_request = CommitBlockRequest { height, state_diff, state_diff_commitment };
        let task_input = match accessed_keys {
            Some(accessed_keys) => {
                CommitterTaskInput::ReadPathsAndCommitBlock(ReadPathsAndCommitBlockRequest {
                    commit: commit_request,
                    accessed_keys,
                })
            }
            None => CommitterTaskInput::Commit(commit_request),
        };
        let commit_label = task_input.task_type();
        self.add_task_with_retries(
            task_input,
            first_block_with_partial_block_hash,
            storage_reader,
            storage_writer,
        )
        .await?;
        self.successfully_added_commitment_task(height, state_diff_commitment, commit_label);
        Ok(())
    }

    /// Adds a task to the tasks channel. If the tasks channel is full, the behavior depends on the
    /// config: if `panic_if_task_channel_full` is true, it will panic; otherwise, it will retry
    /// after reading results from the tasks channel.
    /// Any other error when sending the task will also cause a panic.
    async fn add_task_with_retries<
        R: BatcherStorageReader + ?Sized,
        W: BatcherStorageWriter + ?Sized,
    >(
        &mut self,
        mut task_input: CommitterTaskInput,
        first_block_with_partial_block_hash: &Option<FirstBlockWithPartialBlockHash>,
        storage_reader: Arc<R>,
        storage_writer: &mut Box<W>,
    ) -> CommitmentManagerResult<()> {
        loop {
            let err_msg = format!("Failed to send task {task_input} to state committer. error: ");
            let result = self.tasks_sender.try_send(task_input);
            match result {
                Ok(_) => return Ok(()),
                Err(TrySendError::Full(t_input)) => {
                    // Use returned value to avoid cloning the task input.
                    task_input = t_input;
                    let channel_size = self.tasks_sender.max_capacity();
                    let channel_is_full_msg = format!(
                        "The commitment manager tasks channel is full. channel size: \
                         {channel_size}.\n"
                    );
                    if self.config.panic_if_task_channel_full {
                        panic!(
                            "{channel_is_full_msg} Panicking because `panic_if_task_channel_full` \
                             is set to true.",
                        );
                    } else {
                        info!(
                            "{channel_is_full_msg} Will retry after reading results from the \
                             results channel."
                        );
                        self.get_commitment_results_and_write_to_storage(
                            first_block_with_partial_block_hash,
                            storage_reader.clone(),
                            storage_writer,
                        )?;
                        sleep(TASK_SEND_RETRY_DELAY).await;
                    }
                }
                Err(err) => panic!("{err_msg}{err}"),
            }
        }
    }

    /// Evicts the reverted height from the caches. Must run after the commitment results that were
    /// pending when the revert was requested are written, since they may include the reverted
    /// height itself.
    pub(crate) fn evict_reverted_height(&mut self, height: BlockNumber) {
        self.recent_block_hashes_cache.pop(&height);
        self.recent_state_commitment_infos_cache.pop(&height);
    }

    /// Fetches all ready commitment results from the state committer. Panics if any task is a
    /// revert.
    pub(crate) fn get_commitment_results(&mut self) -> Vec<CommitmentTaskOutput> {
        let mut results = Vec::new();
        loop {
            match self.results_receiver.try_recv() {
                Ok(result) => {
                    let task_label = result.task_label();
                    let commitment_task_output = result.expect_commitment();
                    self.update_task_duration_metric(task_label, commitment_task_output.height);
                    results.push(commitment_task_output)
                }
                Err(TryRecvError::Empty) => break,
                Err(err) => {
                    panic!("Failed to receive commitment result from state committer. error: {err}")
                }
            }
        }
        COMMITMENT_MANAGER_NUM_COMMIT_RESULTS.increment(
            u64::try_from(results.len()).expect("Conversion from usize to u64 should not fail."),
        );
        if !results.is_empty() {
            debug!("Received {} commitment results from the state committer.", results.len());
        }
        results
    }

    /// Fetches all ready commitment results from the state committer, until a revert result is
    /// received.
    pub(crate) async fn wait_for_revert_result(
        &mut self,
    ) -> (Vec<CommitmentTaskOutput>, RevertTaskOutput) {
        let mut commitment_results = Vec::new();
        loop {
            // Sleep until a message is sent or the channel is closed.
            let result =
                self.results_receiver.recv().await.unwrap_or_else(|| {
                    panic!("Channel closed while waiting for commitment results.")
                });
            self.update_task_duration_metric(result.task_label(), result.height());
            match result {
                CommitterTaskOutput::Commit(commitment_task_result) => {
                    commitment_results.push(commitment_task_result)
                }
                CommitterTaskOutput::ReadPathsAndCommitBlock(read_path_and_commit_task_result) => {
                    commitment_results.push(read_path_and_commit_task_result)
                }
                CommitterTaskOutput::Revert(revert_task_result) => {
                    return (commitment_results, revert_task_result);
                }
            }
        }
    }

    pub(crate) fn write_commitment_results_to_storage<
        R: BatcherStorageReader + ?Sized,
        W: BatcherStorageWriter + ?Sized,
    >(
        &mut self,
        commitment_results: Vec<CommitmentTaskOutput>,
        first_block_with_partial_block_hash: &Option<FirstBlockWithPartialBlockHash>,
        storage_reader: Arc<R>,
        storage_writer: &mut Box<W>,
    ) -> CommitmentManagerResult<()> {
        for commitment_task_output in commitment_results.into_iter() {
            let height = commitment_task_output.height;
            debug!("Writing commitment results to storage for height {}.", height);

            // Decide whether to finalize the block hash based on the config.
            let should_finalize_block_hash = match first_block_with_partial_block_hash.as_ref() {
                Some(FirstBlockWithPartialBlockHash { block_number, .. }) => {
                    height >= *block_number
                }
                None => true,
            };

            // Get the final commitment.
            let FinalBlockCommitment { height, block_hash, global_root, state_commitment_infos } =
                Self::finalize_commitment_output(
                    &self.config,
                    storage_reader.clone(),
                    commitment_task_output,
                    should_finalize_block_hash,
                )?;

            // Verify the first new block hash matches the configured block hash.
            if let Some(FirstBlockWithPartialBlockHash {
                block_number,
                block_hash: expected_block_hash,
                ..
            }) = first_block_with_partial_block_hash.as_ref()
            {
                if height == *block_number {
                    match expected_block_hash {
                        Some(expected_block_hash) => assert_eq!(
                            *expected_block_hash,
                            block_hash.expect(
                                "The block hash of the first new block should be finalized and \
                                 therefore set."
                            ),
                            "The block hash of the first new block ({block_hash:?}) does not \
                             match the configured block hash ({expected_block_hash:?})"
                        ),
                        None => warn!("The calculated hash of block {height} is not verified."),
                    }
                }
            }

            // Write the block hash and global root to storage.
            storage_writer.set_global_root_and_block_hash(height, global_root, block_hash)?;
            GLOBAL_ROOT_HEIGHT.increment(1);

            // Add block hash and commitments to cache.
            if let Some(block_hash) = block_hash {
                self.recent_block_hashes_cache.put(height, block_hash);
            }
            if let Some(state_commitment_infos) = state_commitment_infos {
                self.recent_state_commitment_infos_cache.put(height, state_commitment_infos);
            }
        }

        Ok(())
    }

    /// Writes the ready commitment results to storage.
    pub(crate) fn get_commitment_results_and_write_to_storage<
        R: BatcherStorageReader + ?Sized,
        W: BatcherStorageWriter + ?Sized,
    >(
        &mut self,
        first_block_with_partial_block_hash: &Option<FirstBlockWithPartialBlockHash>,
        storage_reader: Arc<R>,
        storage_writer: &mut Box<W>,
    ) -> CommitmentManagerResult<()> {
        let commitment_results = self.get_commitment_results();
        self.write_commitment_results_to_storage(
            commitment_results,
            first_block_with_partial_block_hash,
            storage_reader.clone(),
            storage_writer,
        )?;
        Ok(())
    }

    // Private methods.

    fn successfully_added_commitment_task(
        &mut self,
        height: BlockNumber,
        state_diff_commitment: Option<StateDiffCommitment>,
        commit_label: CommitterRequestLabelValue,
    ) {
        self.task_timer.start_timer(commit_label, height);
        debug!(
            "Sent {commit_label:?} task for block {height} and state diff \
             {state_diff_commitment:?} to state committer."
        );
        self.increase_commitment_task_offset();
    }

    fn successfully_added_revert_task(&mut self, height: BlockNumber) {
        self.task_timer.start_timer(CommitterRequestLabelValue::RevertBlock, height);
        debug!("Sent revert task for block {height}.");
        self.decrease_commitment_task_offset();
    }

    /// Initializes the CommitmentManager. This includes starting the state committer task.
    fn initialize(
        config: &CommitmentManagerConfig,
        global_root_height: BlockNumber,
        committer_client: SharedCommitterClient,
    ) -> Self {
        info!("Initializing CommitmentManager with config {config:?}");
        let (tasks_sender, tasks_receiver) = channel(config.tasks_channel_size);
        let (results_sender, results_receiver) = channel(config.results_channel_size);

        let state_committer = S::create(tasks_receiver, results_sender, committer_client);
        let task_timer = TaskTimer::new();

        Self {
            tasks_sender,
            results_receiver,
            config: config.clone(),
            commitment_task_offset: global_root_height,
            state_committer,
            task_timer,
            recent_block_hashes_cache: LruCache::new(N_RECENT_BLOCK_HASHES),
            recent_state_commitment_infos_cache: LruCache::new(N_RECENT_STATE_COMMITMENT_INFOS),
        }
    }

    fn increase_commitment_task_offset(&mut self) {
        self.commitment_task_offset =
            self.commitment_task_offset.next().expect("Block number overflowed.");
    }

    pub(crate) fn decrease_commitment_task_offset(&mut self) {
        self.commitment_task_offset =
            self.commitment_task_offset.prev().expect("Can't revert before the genesis block.");
    }

    async fn read_commitment_input_and_add_task<
        R: BatcherStorageReader + ?Sized,
        W: BatcherStorageWriter + ?Sized,
    >(
        &mut self,
        height: BlockNumber,
        batcher_storage_reader: Arc<R>,
        batcher_config: &BatcherConfig,
        storage_writer: &mut Box<W>,
    ) {
        let state_diff = match batcher_storage_reader.get_state_diff(height) {
            Ok(Some(diff)) => diff,
            Ok(None) => panic!("Missing state diff for height {height}."),
            Err(err) => panic!("Failed to read state diff for height {height}: {err}"),
        };
        let no_state_diff_commitment = matches!(&batcher_config.static_config.first_block_with_partial_block_hash,
            Some(config) if height < config.block_number);

        let state_diff_commitment = if no_state_diff_commitment {
            None
        } else {
            // TODO(Amos): Add method to fetch only hash commitment and use it here.
            match batcher_storage_reader.get_parent_hash_and_partial_block_hash_components(height) {
                Ok((_, Some(PartialBlockHashComponents { header_commitments, .. }))) => {
                    Some(header_commitments.state_diff_commitment)
                }
                Ok((_, None)) => panic!("Missing hash commitment for height {height}."),
                Err(err) => panic!("Failed to read hash commitment for height {height}: {err}"),
            }
        };
        // If accessed keys were persisted for this height, the task fetches the Patricia witnesses
        // via `ReadPathsAndCommitBlock`; otherwise it falls back to `CommitBlock`.
        let accessed_keys =
            batcher_storage_reader.get_accessed_keys(height).unwrap_or_else(|err| {
                panic!("Failed to read accessed keys for height {height}: {err}")
            });
        self.add_commitment_task(
            height,
            state_diff,
            state_diff_commitment,
            &batcher_config.static_config.first_block_with_partial_block_hash,
            batcher_storage_reader,
            storage_writer,
            accessed_keys,
        )
        .await
        .unwrap();
        info!(
            "Added commitment task for block {height}, {state_diff_commitment:?} to commitment \
             manager."
        );
    }

    /// Adds missing commitment tasks to the commitment manager. Missing tasks are caused by
    /// unfinished commitment tasks / results not written to storage when the sequencer is shut
    /// down.
    pub(crate) async fn add_missing_commitment_tasks<
        R: BatcherStorageReader + ?Sized,
        W: BatcherStorageWriter + ?Sized,
    >(
        &mut self,
        current_block_height: BlockNumber,
        batcher_config: &BatcherConfig,
        batcher_storage_reader: Arc<R>,
        storage_writer: &mut Box<W>,
    ) {
        let start = self.get_commitment_task_offset();
        let end = current_block_height;
        for height in start.iter_up_to(end) {
            self.read_commitment_input_and_add_task(
                height,
                batcher_storage_reader.clone(),
                batcher_config,
                storage_writer,
            )
            .await;
        }
        info!("Added missing commitment tasks for blocks [{start}, {end}) to commitment manager.");
    }

    // Associated functions.

    pub(crate) async fn add_revert_task<
        R: BatcherStorageReader + ?Sized,
        W: BatcherStorageWriter + ?Sized,
    >(
        &mut self,
        height: BlockNumber,
        reversed_state_diff: ThinStateDiff,
        first_block_with_partial_block_hash: &Option<FirstBlockWithPartialBlockHash>,
        storage_reader: Arc<R>,
        storage_writer: &mut Box<W>,
    ) -> CommitmentManagerResult<()> {
        let expected_height =
            self.commitment_task_offset.prev().expect("Can't revert before the genesis block.");
        if height != expected_height {
            return Err(CommitmentManagerError::WrongRevertTaskHeight {
                expected: expected_height,
                actual: height,
            });
        }

        let revert_task_input =
            CommitterTaskInput::Revert(RevertBlockRequest { height, reversed_state_diff });
        self.add_task_with_retries(
            revert_task_input,
            first_block_with_partial_block_hash,
            storage_reader,
            storage_writer,
        )
        .await?;
        self.successfully_added_revert_task(height);
        Ok(())
    }

    /// Returns the final commitment output for a given commitment task output.
    /// If `should_finalize_block_hash` is true, finalizes the commitment by calculating the block
    /// hash using the global root, the parent block hash and the partial block hash components.
    /// A block below the configured version returns its stored block hash instead.
    /// Otherwise, returns the final commitment with no block hash.
    // TODO(Rotem): Test this function.
    // TODO(Amos): Test blocks [0,10] in OS flow tests.
    fn finalize_commitment_output<R: BatcherStorageReader + ?Sized>(
        config: &CommitmentManagerConfig,
        storage_reader: Arc<R>,
        CommitmentTaskOutput {
            response: CommitBlockResponse { global_root },
            height,
            state_commitment_infos,
        }: CommitmentTaskOutput,
        should_finalize_block_hash: bool,
    ) -> CommitmentManagerResult<FinalBlockCommitment> {
        let block_hash = match should_finalize_block_hash {
            false => {
                debug!("Finalized commitment for block {height} without calculating block hash.");
                None
            }
            true => {
                let (previous_block_hash, partial_block_hash_components) =
                    storage_reader.get_parent_hash_and_partial_block_hash_components(height)?;
                if partial_block_hash_components.as_ref().is_some_and(|components| {
                    !config.is_block_hash_calculated(components.starknet_version)
                }) {
                    debug!("Block {height} keeps its stored block hash.");
                    let block_hash = storage_reader.get_block_hash(height)?.unwrap_or_else(|| {
                        panic!(
                            "The hash of block {height} is not calculated, so it should have been \
                             stored when sync added the block."
                        )
                    });
                    return Ok(FinalBlockCommitment {
                        height,
                        block_hash: Some(block_hash),
                        global_root,
                        state_commitment_infos,
                    });
                }
                debug!("Finalizing commitment for block {height} with calculating block hash.");
                let previous_block_hash = previous_block_hash.ok_or_else(|| {
                    CommitmentManagerError::MissingBlockHash(height.prev().expect(
                        "For the genesis block, the block hash is constant and should not be \
                         fetched from storage.",
                    ))
                })?;
                let partial_block_hash_components = partial_block_hash_components
                    .ok_or(CommitmentManagerError::MissingPartialBlockHashComponents(height))?;
                debug!(
                    "Calculating block hash for block {height} with partial block hash \
                     components: {partial_block_hash_components:?}"
                );
                debug!(
                    "Global root: {global_root:?}, previous block hash: {previous_block_hash:?}"
                );
                Some(calculate_block_hash(
                    &partial_block_hash_components,
                    global_root,
                    previous_block_hash,
                )?)
            }
        };
        Ok(FinalBlockCommitment { height, block_hash, global_root, state_commitment_infos })
    }

    fn update_task_duration_metric(
        &mut self,
        task_type: CommitterRequestLabelValue,
        height: BlockNumber,
    ) {
        if let Some(task_duration) = self.task_timer.stop_timer(task_type, height) {
            match task_type {
                // Both commit endpoints share the commit metric; per-endpoint latency is
                // observable via the `request_variant`-labeled infra metrics.
                CommitterRequestLabelValue::CommitBlock
                | CommitterRequestLabelValue::ReadPathsAndCommitBlock => {
                    record_commit_block_metric(task_duration, height, task_type)
                }
                CommitterRequestLabelValue::RevertBlock => {
                    debug!(
                        "Revert block latency for block {height}: {task_duration} milliseconds."
                    );
                    COMMITMENT_MANAGER_REVERT_BLOCK_LATENCY.increment(task_duration);
                    COMMITMENT_MANAGER_REVERT_BLOCK_COUNT.increment(1);
                }
                // The time measurement of this request is ignored.
                CommitterRequestLabelValue::GetStateCommitmentInfos => {}
            }
        }
    }
}

/// Records the latency and count metrics for a commit task. Shared by both commit endpoints.
fn record_commit_block_metric(
    task_duration: u64,
    height: BlockNumber,
    task_type: CommitterRequestLabelValue,
) {
    debug!("{task_type:?} latency for block {height}: {task_duration} milliseconds.");
    COMMITMENT_MANAGER_COMMIT_BLOCK_LATENCY.increment(task_duration);
    COMMITMENT_MANAGER_COMMIT_BLOCK_COUNT.increment(1);
}
