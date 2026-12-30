use std::panic;
use std::sync::Arc;

use apollo_batcher_config::config::{
    BatcherConfig,
    BatcherStaticConfig,
    CommitmentManagerConfig,
    FirstBlockWithPartialBlockHash,
};
use apollo_committer_types::committer_types::{
    CommitBlockResponse,
    ReadPathsAndCommitBlockResponse,
    RevertBlockResponse,
};
use apollo_committer_types::communication::MockCommitterClient;
use apollo_storage::accessed_keys::AccessedKeys;
use apollo_storage::StorageResult;
use assert_matches::assert_matches;
use mockall::predicate::eq;
use rstest::{fixture, rstest};
use starknet_api::block::{BlockHash, BlockNumber, StarknetVersion};
use starknet_api::block_hash::block_hash_calculator::{
    calculate_block_hash,
    PartialBlockHashComponents,
};
use starknet_api::core::{GlobalRoot, StateDiffCommitment};
use tokio::sync::mpsc::{Receiver, Sender};

use crate::batcher::{MockBatcherStorageReader, MockBatcherStorageWriter};
use crate::commitment_manager::commitment_manager_impl::{
    ApolloCommitmentManager,
    CommitmentManager,
};
use crate::commitment_manager::errors::CommitmentManagerError;
use crate::commitment_manager::types::CommitmentTaskOutput;
use crate::test_utils::{
    get_number_of_items_in_channel_from_receiver,
    get_number_of_items_in_channel_from_sender,
    test_state_commitment_infos,
    test_state_diff,
    wait_for_condition,
    wait_for_n_items,
    DUMMY_BLOCK_HASH,
    INITIAL_HEIGHT,
    LATEST_BLOCK_IN_STORAGE,
};

struct MockDependencies {
    pub(crate) storage_reader: MockBatcherStorageReader,
    pub(crate) storage_writer: Box<MockBatcherStorageWriter>,
    pub(crate) batcher_config: BatcherConfig,
    pub(crate) committer_client: MockCommitterClient,
}

#[fixture]
fn mock_dependencies() -> MockDependencies {
    let commitment_manager_config = CommitmentManagerConfig {
        tasks_channel_size: 1,
        results_channel_size: 1,
        panic_if_task_channel_full: true,
        first_version_with_calculated_block_hash: None,
    };
    let batcher_config = BatcherConfig {
        static_config: BatcherStaticConfig { commitment_manager_config, ..Default::default() },
        ..Default::default()
    };
    let mut committer_client = MockCommitterClient::new();
    committer_client
        .expect_commit_block()
        .returning(|_| Box::pin(async { Ok(CommitBlockResponse::default()) }));
    committer_client.expect_revert_block().returning(|_| {
        Box::pin(async { Ok(RevertBlockResponse::RevertedTo(GlobalRoot::default())) })
    });
    committer_client.expect_read_paths_and_commit_block().returning(|request| {
        Box::pin(async move {
            Ok(ReadPathsAndCommitBlockResponse {
                global_root: GlobalRoot::default(),
                state_commitment_infos: test_state_commitment_infos(request.commit.height),
            })
        })
    });
    let storage_reader = {
        let mut storage_reader = MockBatcherStorageReader::new();
        storage_reader.expect_get_accessed_keys().returning(|_| Ok(Some(AccessedKeys::default())));
        storage_reader
    };
    MockDependencies {
        storage_reader,
        storage_writer: Box::new(MockBatcherStorageWriter::new()),
        batcher_config,
        committer_client,
    }
}

fn add_initial_heights(mock_dependencies: &mut MockDependencies) {
    mock_dependencies.storage_reader.expect_state_diff_height().returning(|| Ok(INITIAL_HEIGHT));
    mock_dependencies.storage_reader.expect_global_root_height().returning(|| Ok(INITIAL_HEIGHT));
}

fn get_dummy_parent_hash_and_partial_block_hash_components(
    height: &BlockNumber,
) -> StorageResult<(Option<BlockHash>, Option<PartialBlockHashComponents>)> {
    let partial_block_hash_components =
        PartialBlockHashComponents { block_number: *height, ..Default::default() };
    Ok((Some(BlockHash::default()), Some(partial_block_hash_components)))
}

async fn create_commitment_manager(
    mock_dependencies: MockDependencies,
) -> (ApolloCommitmentManager, Arc<MockBatcherStorageReader>, Box<MockBatcherStorageWriter>) {
    let storage_reader = Arc::new(mock_dependencies.storage_reader);
    let commitment_manager = CommitmentManager::create_commitment_manager(
        &mock_dependencies.batcher_config.static_config.commitment_manager_config,
        storage_reader.clone(),
        Arc::new(mock_dependencies.committer_client),
    )
    .await;
    (commitment_manager, storage_reader, mock_dependencies.storage_writer)
}

async fn wait_for_empty_channel<T>(sender: &mut Sender<T>) {
    wait_for_condition(
        || get_number_of_items_in_channel_from_sender(sender) == 0,
        "Timed out waiting for channel to be empty.",
    )
    .await;
}

async fn await_items<T>(receiver: &mut Receiver<T>, expected_n_results: usize) -> Vec<T> {
    wait_for_n_items(receiver, expected_n_results).await;
    let mut results = Vec::new();
    while let Ok(result) = receiver.try_recv() {
        results.push(result);
    }
    assert_eq!(
        results.len(),
        expected_n_results,
        "Number of received results should be equal to expected number of results."
    );
    results
}

/// Fills the tasks & results channels by adding three tasks:
/// The first task will be in results channel, the second task will be waiting to be sent to results
/// channel, and the third task will remain in tasks channel. Returns the next block height.
/// Assumes the tasks channel and results channel are of size 1.
async fn fill_channels(
    commitment_manager: &mut ApolloCommitmentManager,
    first_block_with_partial_block_hash: &Option<FirstBlockWithPartialBlockHash>,
    storage_reader: Arc<MockBatcherStorageReader>,
    storage_writer: &mut Box<MockBatcherStorageWriter>,
) -> BlockNumber {
    assert_eq!(commitment_manager.config.tasks_channel_size, 1,);
    assert_eq!(commitment_manager.config.results_channel_size, 1,);
    let first_batch = INITIAL_HEIGHT;
    let second_batch = first_batch.next().unwrap();
    let third_batch = second_batch.next().unwrap();
    let state_diff = test_state_diff();
    let state_diff_commitment = Some(StateDiffCommitment::default());

    commitment_manager
        .add_commitment_task(
            first_batch,
            state_diff.clone(),
            state_diff_commitment,
            first_block_with_partial_block_hash,
            storage_reader.clone(),
            storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .unwrap_or_else(|_| panic!("Failed to add commitment task with correct height."));
    wait_for_n_items(&mut commitment_manager.results_receiver, 1).await;
    assert_eq!(
        get_number_of_items_in_channel_from_receiver(&commitment_manager.results_receiver),
        1,
    );
    assert_eq!(get_number_of_items_in_channel_from_sender(&commitment_manager.tasks_sender), 0,);

    commitment_manager
        .add_commitment_task(
            second_batch,
            state_diff.clone(),
            state_diff_commitment,
            first_block_with_partial_block_hash,
            storage_reader.clone(),
            storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .unwrap_or_else(|_| panic!("Failed to add commitment task with correct height."));
    wait_for_empty_channel(&mut commitment_manager.tasks_sender).await;
    commitment_manager
        .add_commitment_task(
            third_batch,
            state_diff.clone(),
            state_diff_commitment,
            first_block_with_partial_block_hash,
            storage_reader.clone(),
            storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .unwrap_or_else(|_| panic!("Failed to add commitment task with correct height."));
    assert_eq!(
        get_number_of_items_in_channel_from_receiver(&commitment_manager.results_receiver),
        1,
    );
    assert_eq!(get_number_of_items_in_channel_from_sender(&commitment_manager.tasks_sender), 1,);

    third_batch.next().unwrap()
}

#[rstest]
#[tokio::test]
async fn test_create_commitment_manager(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);
    let (commitment_manager, _storage_reader, _storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    assert_eq!(
        commitment_manager.get_commitment_task_offset(),
        INITIAL_HEIGHT,
        "Commitment task offset should be equal to initial height."
    );
    assert_eq!(get_number_of_items_in_channel_from_sender(&commitment_manager.tasks_sender), 0);
    assert_eq!(
        get_number_of_items_in_channel_from_receiver(&commitment_manager.results_receiver),
        0,
    );
}

#[rstest]
#[tokio::test]
async fn test_add_missing_commitment_tasks(mut mock_dependencies: MockDependencies) {
    let global_root_height = INITIAL_HEIGHT.prev().unwrap();
    mock_dependencies
        .storage_reader
        .expect_global_root_height()
        .returning(move || Ok(global_root_height));
    mock_dependencies
        .storage_reader
        .expect_get_parent_hash_and_partial_block_hash_components()
        .with(eq(global_root_height))
        .returning(|height| get_dummy_parent_hash_and_partial_block_hash_components(&height));
    mock_dependencies
        .storage_reader
        .expect_get_state_diff()
        .with(eq(global_root_height))
        .returning(|_| Ok(Some(test_state_diff())));

    let batcher_config = mock_dependencies.batcher_config.clone();
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    commitment_manager
        .add_missing_commitment_tasks(
            INITIAL_HEIGHT,
            &batcher_config,
            storage_reader,
            &mut storage_writer,
        )
        .await;

    assert_eq!(commitment_manager.get_commitment_task_offset(), INITIAL_HEIGHT);
    let results = await_items(&mut commitment_manager.results_receiver, 1).await;
    let result = (results.first().unwrap()).clone().expect_commitment();
    assert_eq!(result.height, global_root_height);
}

/// When no accessed keys are stored for a height, the catch-up flow must fall back to `CommitBlock`
/// (not `ReadPathsAndCommitBlock`), and the resulting commitment carries no Patricia witnesses.
#[rstest]
#[tokio::test]
async fn test_add_missing_commitment_tasks_without_accessed_keys(
    mut mock_dependencies: MockDependencies,
) {
    let global_root_height = INITIAL_HEIGHT.prev().unwrap();
    // Discard the fixture's catch-all expectations; mockall matches expectations in FIFO order,
    // so they would shadow the diverging expectations this test sets below.
    mock_dependencies.storage_reader.checkpoint();
    mock_dependencies.committer_client.checkpoint();
    mock_dependencies
        .committer_client
        .expect_commit_block()
        .returning(|_| Box::pin(async { Ok(CommitBlockResponse::default()) }));
    // The block has no stored accessed keys, so the witness-fetching endpoint must not be called.
    mock_dependencies.committer_client.expect_read_paths_and_commit_block().never();

    mock_dependencies
        .storage_reader
        .expect_global_root_height()
        .returning(move || Ok(global_root_height));
    mock_dependencies
        .storage_reader
        .expect_get_parent_hash_and_partial_block_hash_components()
        .with(eq(global_root_height))
        .returning(|height| get_dummy_parent_hash_and_partial_block_hash_components(&height));
    mock_dependencies
        .storage_reader
        .expect_get_state_diff()
        .with(eq(global_root_height))
        .returning(|_| Ok(Some(test_state_diff())));
    mock_dependencies
        .storage_reader
        .expect_get_accessed_keys()
        .with(eq(global_root_height))
        .returning(|_| Ok(None));

    let batcher_config = mock_dependencies.batcher_config.clone();
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    commitment_manager
        .add_missing_commitment_tasks(
            INITIAL_HEIGHT,
            &batcher_config,
            storage_reader,
            &mut storage_writer,
        )
        .await;

    let results = await_items(&mut commitment_manager.results_receiver, 1).await;
    let result = results.first().unwrap().clone().expect_commitment();
    assert_eq!(result.height, global_root_height);
    assert!(
        result.state_commitment_infos.is_none(),
        "The CommitBlock fallback should not produce commitment infos."
    );
}

#[rstest]
#[tokio::test]
async fn test_add_commitment_task(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);
    let state_diff = test_state_diff();
    let state_diff_commitment = Some(StateDiffCommitment::default());

    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    // Verify incorrect height results in error.
    let incorrect_height = INITIAL_HEIGHT.next().unwrap();
    let result = commitment_manager
        .add_commitment_task(
            incorrect_height,
            state_diff.clone(),
            state_diff_commitment,
            &None,
            storage_reader.clone(),
            &mut storage_writer,
            Some(AccessedKeys::default()),
        )
        .await;
    assert_matches!(
        result,
        Err(CommitmentManagerError::WrongCommitmentTaskHeight { expected, actual, .. })
        if expected == INITIAL_HEIGHT && actual == incorrect_height
    );

    assert_eq!(
        commitment_manager.config.tasks_channel_size, 1,
        "Tasks channel size should be 1 for this test."
    );

    // Verify correct height adds the task successfully.
    commitment_manager
        .add_commitment_task(
            INITIAL_HEIGHT,
            state_diff.clone(),
            state_diff_commitment,
            &None,
            storage_reader.clone(),
            &mut storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .unwrap_or_else(|_| panic!("Failed to add commitment task with correct height."));
    wait_for_n_items(&mut commitment_manager.results_receiver, 1).await;
}

#[rstest]
#[tokio::test]
async fn test_add_task_wait_for_full_channel(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);

    // These should be called when the channel is full, and the commitment manager attempts to
    // read results from the channel and write them to storage.
    for height in [INITIAL_HEIGHT, INITIAL_HEIGHT.next().unwrap()] {
        // the second block may not be written to storage - it depends on a race between the
        // commitment manager and the task performer thread.
        let expected_n_calls = if height == INITIAL_HEIGHT { 1..=1 } else { 0..=1 };
        mock_dependencies
            .storage_reader
            .expect_get_parent_hash_and_partial_block_hash_components()
            .times(expected_n_calls.clone())
            .with(eq(height))
            .returning(|height| get_dummy_parent_hash_and_partial_block_hash_components(&height));
        let set_global_root_expectation =
            mock_dependencies.storage_writer.expect_set_global_root_and_block_hash();
        set_global_root_expectation.times(expected_n_calls);
        set_global_root_expectation.withf(move |h, _, _| *h == height).returning(|_, _, _| Ok(()));
    }

    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;
    commitment_manager.config.panic_if_task_channel_full = false;

    let next_height =
        fill_channels(&mut commitment_manager, &None, storage_reader.clone(), &mut storage_writer)
            .await;

    // Add task to tasks channel when channel is full.
    commitment_manager
        .add_commitment_task(
            next_height,
            test_state_diff(),
            Some(StateDiffCommitment::default()),
            &None,
            storage_reader.clone(),
            &mut storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .unwrap();
    assert_eq!(get_number_of_items_in_channel_from_sender(&commitment_manager.tasks_sender), 1,);
    assert_eq!(
        get_number_of_items_in_channel_from_receiver(&commitment_manager.results_receiver),
        1,
    );
}

#[rstest]
#[tokio::test]
async fn test_add_revert_task_wrong_height(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);

    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    // Verify adding a revert task at the wrong height results in an error.
    let err = commitment_manager
        .add_revert_task(
            INITIAL_HEIGHT,
            test_state_diff(),
            &None,
            storage_reader,
            &mut storage_writer,
        )
        .await
        .unwrap_err();
    assert_matches!(err, CommitmentManagerError::WrongRevertTaskHeight { expected, actual, .. }
        if expected == LATEST_BLOCK_IN_STORAGE && actual == INITIAL_HEIGHT);
}

#[rstest]
#[tokio::test]
#[should_panic(expected = "The commitment manager tasks channel is full. channel size: 1.")]
async fn test_add_task_panic_on_full_channel(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;
    assert!(
        commitment_manager.config.panic_if_task_channel_full,
        "Panic on full channel should be true for this test."
    );

    let next_height =
        fill_channels(&mut commitment_manager, &None, storage_reader.clone(), &mut storage_writer)
            .await;

    // Add task to tasks channel when channel is full.
    commitment_manager
        .add_commitment_task(
            next_height,
            test_state_diff(),
            Some(StateDiffCommitment::default()),
            &None,
            storage_reader.clone(),
            &mut storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .expect("This call should panic.")
}

#[rstest]
#[tokio::test]
async fn test_get_commitment_results(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);
    let state_diff = test_state_diff();
    let state_diff_commitment = Some(StateDiffCommitment::default());

    mock_dependencies.batcher_config.static_config.commitment_manager_config =
        CommitmentManagerConfig {
            tasks_channel_size: 2,
            results_channel_size: 2,
            panic_if_task_channel_full: true,
            first_version_with_calculated_block_hash: None,
        };
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    // Verify the commitment manager doesn't wait if there are no results.
    let results = commitment_manager.get_commitment_results();
    assert!(results.is_empty(), "There should be no commitment results initially.");

    // Add two tasks and simulate their completion by the mock state committer.
    commitment_manager
        .add_commitment_task(
            INITIAL_HEIGHT,
            state_diff.clone(),
            state_diff_commitment,
            &None,
            storage_reader.clone(),
            &mut storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .unwrap();
    commitment_manager
        .add_commitment_task(
            INITIAL_HEIGHT.next().unwrap(),
            state_diff.clone(),
            state_diff_commitment,
            &None,
            storage_reader,
            &mut storage_writer,
            Some(AccessedKeys::default()),
        )
        .await
        .unwrap();

    let results = await_items(&mut commitment_manager.results_receiver, 2).await;
    let first_result = results.first().unwrap().clone().expect_commitment();
    let second_result = results.get(1).unwrap().clone().expect_commitment();
    assert_eq!(first_result.height, INITIAL_HEIGHT,);
    assert_eq!(second_result.height, INITIAL_HEIGHT.next().unwrap(),);
}

/// Adds two commitments and a revert task to the last commit and inserts the results into the
/// channel. Returns the resulted height.
async fn add_commitments_and_revert_tasks(
    commitment_manager: &mut ApolloCommitmentManager,
    storage_reader: Arc<MockBatcherStorageReader>,
    storage_writer: &mut Box<MockBatcherStorageWriter>,
    mut height: BlockNumber,
) -> BlockNumber {
    for _ in 0..2 {
        commitment_manager
            .add_commitment_task(
                height,
                test_state_diff(),
                Some(StateDiffCommitment::default()),
                &None,
                storage_reader.clone(),
                storage_writer,
                Some(AccessedKeys::default()),
            )
            .await
            .unwrap();
        height = height.next().unwrap();
    }
    height = height.prev().unwrap();
    commitment_manager
        .add_revert_task(height, test_state_diff(), &None, storage_reader, storage_writer)
        .await
        .unwrap();

    height
}

#[rstest]
#[tokio::test]
async fn test_wait_for_revert(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);
    mock_dependencies.batcher_config.static_config.commitment_manager_config =
        CommitmentManagerConfig {
            tasks_channel_size: 5,
            results_channel_size: 5,
            panic_if_task_channel_full: true,
            first_version_with_calculated_block_hash: None,
        };
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    let height = add_commitments_and_revert_tasks(
        &mut commitment_manager,
        storage_reader,
        &mut storage_writer,
        INITIAL_HEIGHT,
    )
    .await;
    let (commitment_results, revert_result) = commitment_manager.wait_for_revert_result().await;
    assert_eq!(commitment_results.len(), 2);
    assert_eq!(revert_result.height, height);
}

#[rstest]
#[tokio::test]
#[should_panic(expected = "Got revert output")]
async fn test_revert_result_at_getting_commitments(mut mock_dependencies: MockDependencies) {
    add_initial_heights(&mut mock_dependencies);
    mock_dependencies.batcher_config.static_config.commitment_manager_config =
        CommitmentManagerConfig {
            tasks_channel_size: 5,
            results_channel_size: 5,
            panic_if_task_channel_full: true,
            first_version_with_calculated_block_hash: None,
        };
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    add_commitments_and_revert_tasks(
        &mut commitment_manager,
        storage_reader,
        &mut storage_writer,
        INITIAL_HEIGHT,
    )
    .await;
    wait_for_n_items(&mut commitment_manager.results_receiver, 3).await;
    commitment_manager.get_commitment_results();
}

async fn write_first_block_with_partial_block_hash(
    mut mock_dependencies: MockDependencies,
    configured_block_hash: Option<BlockHash>,
) {
    add_initial_heights(&mut mock_dependencies);
    mock_dependencies
        .storage_reader
        .expect_get_parent_hash_and_partial_block_hash_components()
        .returning(|height| get_dummy_parent_hash_and_partial_block_hash_components(&height));
    mock_dependencies
        .storage_writer
        .expect_set_global_root_and_block_hash()
        .times(usize::from(configured_block_hash.is_none()))
        .withf(|_, _, block_hash| block_hash.is_some())
        .returning(|_, _, _| Ok(()));
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    commitment_manager
        .write_commitment_results_to_storage(
            vec![CommitmentTaskOutput {
                response: CommitBlockResponse::default(),
                height: INITIAL_HEIGHT,
                state_commitment_infos: None,
            }],
            &Some(FirstBlockWithPartialBlockHash {
                block_number: INITIAL_HEIGHT,
                block_hash: configured_block_hash,
                ..Default::default()
            }),
            storage_reader,
            &mut storage_writer,
        )
        .unwrap();
}

#[rstest]
#[tokio::test]
#[should_panic(expected = "does not match the configured block hash")]
async fn test_first_block_with_partial_block_hash_mismatch(mock_dependencies: MockDependencies) {
    write_first_block_with_partial_block_hash(mock_dependencies, Some(BlockHash::default())).await;
}

#[rstest]
#[tokio::test]
async fn test_first_block_with_partial_block_hash_without_configured_hash(
    mock_dependencies: MockDependencies,
) {
    write_first_block_with_partial_block_hash(mock_dependencies, None).await;
}

#[rstest]
#[case::below_the_configured_version(StarknetVersion::V0_14_4, Some(DUMMY_BLOCK_HASH))]
#[case::the_configured_version(StarknetVersion::V0_14_5, None)]
#[should_panic(expected = "should have been stored when sync added the block")]
#[case::below_the_configured_version_without_a_stored_hash(StarknetVersion::V0_14_4, None)]
#[tokio::test]
async fn test_block_below_the_configured_version_keeps_its_stored_block_hash(
    mut mock_dependencies: MockDependencies,
    #[case] starknet_version: StarknetVersion,
    #[case] stored_block_hash: Option<BlockHash>,
) {
    let is_calculated = starknet_version == StarknetVersion::V0_14_5;
    let components = PartialBlockHashComponents {
        block_number: INITIAL_HEIGHT,
        starknet_version,
        ..Default::default()
    };
    let parent_hash = BlockHash::default();
    let expected_block_hash = match stored_block_hash {
        Some(stored_block_hash) => stored_block_hash,
        None => calculate_block_hash(&components, GlobalRoot::default(), parent_hash).unwrap(),
    };
    add_initial_heights(&mut mock_dependencies);
    mock_dependencies
        .batcher_config
        .static_config
        .commitment_manager_config
        .first_version_with_calculated_block_hash = Some(StarknetVersion::V0_14_5);
    mock_dependencies
        .storage_reader
        .expect_get_parent_hash_and_partial_block_hash_components()
        .returning(move |_| Ok((Some(parent_hash), Some(components.clone()))));
    mock_dependencies
        .storage_reader
        .expect_get_block_hash()
        .times(usize::from(!is_calculated))
        .with(eq(INITIAL_HEIGHT))
        .returning(move |_| Ok(stored_block_hash));
    mock_dependencies
        .storage_writer
        .expect_set_global_root_and_block_hash()
        .with(eq(INITIAL_HEIGHT), eq(GlobalRoot::default()), eq(Some(expected_block_hash)))
        .returning(|_, _, _| Ok(()));
    let (mut commitment_manager, storage_reader, mut storage_writer) =
        create_commitment_manager(mock_dependencies).await;

    commitment_manager
        .write_commitment_results_to_storage(
            vec![CommitmentTaskOutput {
                response: CommitBlockResponse::default(),
                height: INITIAL_HEIGHT,
                state_commitment_infos: None,
            }],
            &None,
            storage_reader,
            &mut storage_writer,
        )
        .unwrap();
}
