use std::path::PathBuf;
use std::time::Duration;

use apollo_committer_config::config::{
    ApolloCommitterConfig,
    CommitmentInfosPruningConfig,
    CommitterConfig,
    TreeHashFunctionType,
};
use apollo_committer_types::committer_types::{
    CommitBlockRequest,
    RevertBlockRequest,
    RevertBlockResponse,
};
use apollo_committer_types::errors::CommitterError;
use assert_matches::assert_matches;
use indexmap::indexmap;
use metrics_exporter_prometheus::PrometheusBuilder;
use starknet_api::block::BlockNumber;
use starknet_api::block_hash::state_diff_hash::calculate_state_diff_hash;
use starknet_api::core::{ClassHash, CompiledClassHash, GlobalRoot, StateDiffCommitment};
use starknet_api::hash::{PoseidonHash, StarkHash};
use starknet_api::state::ThinStateDiff;
use starknet_committer::db::forest_trait::{
    ForestMetadata,
    ForestMetadataType,
    StorageInitializer,
};
use starknet_committer::db::index_db::db::{IndexDb, IndexLayoutHasher};
use starknet_committer::hash_function::hash::{
    Blake2sTreeHashFunction,
    ForestHashFunction,
    TreeHashFunctionImpl,
};
use starknet_patricia_storage::map_storage::MapStorage;
use tracing_test::traced_test;

use super::Committer;
use crate::committer::{ApolloCommitter, StorageConstructor};
use crate::metrics::{
    register_metrics,
    COMMITTER_BLOCK_COMMIT_LATENCY,
    COMMITTER_COMMITMENT_INFOS_RANGE_LOWER_BOUND,
};

#[path = "request_paths_and_commit_block_tests.rs"]
mod request_paths_and_commit_block_tests;

pub type ApolloTestStorage = MapStorage;
pub type ApolloTestCommitter<H = TreeHashFunctionImpl> =
    Committer<ApolloTestStorage, IndexDb<ApolloTestStorage, H>>;

pub trait TestHashFunction: ForestHashFunction + IndexLayoutHasher {}
impl<H: ForestHashFunction + IndexLayoutHasher> TestHashFunction for H {}

impl StorageConstructor for ApolloTestStorage {
    fn create_storage(_db_path: PathBuf, _storage_config: Self::Config) -> Self {
        MapStorage::default()
    }
}

async fn new_test_committer() -> ApolloTestCommitter {
    new_test_committer_of_hash_function().await
}

async fn new_test_committer_of_hash_function<H: TestHashFunction>() -> ApolloTestCommitter<H> {
    Committer::new(CommitterConfig { verify_state_diff_hash: false, ..Default::default() }).await
}

#[tokio::test]
async fn apollo_committer_uses_the_configured_tree_hash_function() {
    let db_dir = tempfile::tempdir().unwrap();
    let config = ApolloCommitterConfig {
        db_path: db_dir.path().to_path_buf(),
        tree_hash_function: TreeHashFunctionType::Blake2s,
        ..Default::default()
    };
    assert!(matches!(ApolloCommitter::new(config).await, ApolloCommitter::Blake2s(_)));

    let db_dir = tempfile::tempdir().unwrap();
    let config =
        ApolloCommitterConfig { db_path: db_dir.path().to_path_buf(), ..Default::default() };
    assert!(matches!(ApolloCommitter::new(config).await, ApolloCommitter::PedersenPoseidon(_)));
}

async fn open_storage_with_hash_function<H: TestHashFunction>(
    storage: ApolloTestStorage,
) -> ApolloTestStorage {
    let mut forest_storage = IndexDb::<ApolloTestStorage, H>::new(storage);
    ApolloTestCommitter::<H>::verify_or_record_tree_hash_function(&mut forest_storage).await;
    forest_storage.consume_storage()
}

fn tree_hash_function_key() -> starknet_patricia_storage::storage_trait::DbKey {
    IndexDb::<ApolloTestStorage>::metadata_key(ForestMetadataType::TreeHashFunction)
}

#[tokio::test]
async fn new_storage_records_the_tree_hash_function() {
    let storage =
        open_storage_with_hash_function::<TreeHashFunctionImpl>(MapStorage::default()).await;
    assert_eq!(storage.0[&tree_hash_function_key()].0, TreeHashFunctionImpl::NAME.as_bytes());

    let committer =
        ApolloTestCommitter::<Blake2sTreeHashFunction>::new(CommitterConfig::default()).await;
    let storage = committer.forest_storage.consume_storage();
    assert_eq!(storage.0[&tree_hash_function_key()].0, Blake2sTreeHashFunction::NAME.as_bytes());

    // The storage can be opened again with the same hash functions.
    open_storage_with_hash_function::<Blake2sTreeHashFunction>(storage).await;
}

/// A state diff info of zero adds no leaf: its compiled class hash is zero.
async fn storage_with_a_block_and_no_recorded_hash_function(
    state_diff_info: u64,
) -> ApolloTestStorage {
    let mut committer = new_test_committer().await;
    let request = commit_block_request(state_diff_info, Some(state_diff_info), 0);
    committer.commit_block(request).await.unwrap();
    let mut storage = committer.forest_storage.consume_storage();
    storage.0.remove(&tree_hash_function_key()).unwrap();
    storage
}

#[tokio::test]
#[should_panic(
    expected = "storage is blake2s, but the committer is configured with pedersen_poseidon"
)]
async fn blake2s_storage_rejects_a_pedersen_poseidon_committer() {
    let storage =
        open_storage_with_hash_function::<Blake2sTreeHashFunction>(MapStorage::default()).await;
    open_storage_with_hash_function::<TreeHashFunctionImpl>(storage).await;
}

#[tokio::test]
async fn tries_with_no_recorded_hash_function_accept_a_pedersen_poseidon_committer() {
    let storage = storage_with_a_block_and_no_recorded_hash_function(1).await;
    let storage = open_storage_with_hash_function::<TreeHashFunctionImpl>(storage).await;
    assert!(!storage.0.contains_key(&tree_hash_function_key()));
}

#[tokio::test]
#[should_panic(
    expected = "storage is pedersen_poseidon, but the committer is configured with blake2s"
)]
async fn tries_with_no_recorded_hash_function_reject_a_blake2s_committer() {
    let storage = storage_with_a_block_and_no_recorded_hash_function(1).await;
    open_storage_with_hash_function::<Blake2sTreeHashFunction>(storage).await;
}

#[tokio::test]
async fn empty_tries_with_no_recorded_hash_function_accept_a_blake2s_committer() {
    let storage = storage_with_a_block_and_no_recorded_hash_function(0).await;
    let storage = open_storage_with_hash_function::<Blake2sTreeHashFunction>(storage).await;
    assert_eq!(storage.0[&tree_hash_function_key()].0, Blake2sTreeHashFunction::NAME.as_bytes());
}

/// Enables pruning with the default config, for tests that tune it.
fn pruning_config(committer: &mut ApolloTestCommitter) -> &mut CommitmentInfosPruningConfig {
    committer.config.commitment_infos_pruning_config.get_or_insert_default()
}

fn get_state_diff(state_diff_info: u64) -> ThinStateDiff {
    ThinStateDiff {
        class_hash_to_compiled_class_hash: indexmap! {
            ClassHash(state_diff_info.into()) => CompiledClassHash(state_diff_info.into()),
        },
        ..Default::default()
    }
}

fn commit_block_request(
    state_diff_info: u64,
    state_diff_commitment: Option<u64>,
    height: u64,
) -> CommitBlockRequest {
    CommitBlockRequest {
        state_diff: get_state_diff(state_diff_info),
        state_diff_commitment: state_diff_commitment
            .map(|commitment| StateDiffCommitment(PoseidonHash(commitment.into()))),
        height: BlockNumber(height),
    }
}

fn revert_block_request(reversed_state_diff_info: u64, height: u64) -> RevertBlockRequest {
    RevertBlockRequest {
        reversed_state_diff: get_state_diff(reversed_state_diff_info),
        height: BlockNumber(height),
    }
}

#[tokio::test]
async fn commit_height_hole() {
    let mut committer = new_test_committer().await;
    let response = committer.commit_block(commit_block_request(0, Some(1), 1)).await;
    // The input height is greater than the committer's offset.
    assert_matches!(
        response,
        Err(CommitterError::CommitHeightHole {
            input_height: BlockNumber(input_height),
            committer_offset: BlockNumber(committer_offset),
        })
        if input_height == 1 && committer_offset == 0
    );
}

#[tokio::test]
async fn commit_different_state_diff_commitment() {
    let mut committer = new_test_committer().await;
    let block_number = 0;
    let state_diff = 1;
    let state_diff_commitment = 1;
    let another_state_diff_commitment = 2;

    committer
        .commit_block(commit_block_request(state_diff, Some(state_diff_commitment), block_number))
        .await
        .unwrap();

    // Commit with a different state diff commitment.
    let response = committer
        .commit_block(commit_block_request(
            state_diff,
            Some(another_state_diff_commitment),
            block_number,
        ))
        .await;
    // The input state diff commitment does not match the stored one.
    assert_matches!(
        response,
        Err(CommitterError::InvalidStateDiffCommitment {
            input_commitment: StateDiffCommitment(PoseidonHash(
                input_commitment
            )),
            stored_commitment: StateDiffCommitment(PoseidonHash(stored_commitment)),
            height: BlockNumber(error_block_number),
        })
        if (
            input_commitment == another_state_diff_commitment.into()
            && stored_commitment == state_diff_commitment.into()
            && error_block_number == block_number
        )
    );
}

#[tokio::test]
async fn commit_different_state_diff() {
    // Compare by the commitment of the state diff, where the state diff commitment is not given.
    let mut committer = new_test_committer().await;
    let block_number = 0;
    let state_diff = 1;
    let another_state_diff = 2;

    committer.commit_block(commit_block_request(state_diff, None, block_number)).await.unwrap();
    let response =
        committer.commit_block(commit_block_request(another_state_diff, None, block_number)).await;
    assert_matches!(response, Err(CommitterError::InvalidStateDiffCommitment { .. }));
}

#[tokio::test]
/// The committer's offset starts at 0 and is incremented.
async fn committer_offset() {
    let mut committer = new_test_committer().await;
    assert_eq!(committer.offset, BlockNumber(0));

    committer.commit_block(commit_block_request(1, Some(1), 0)).await.unwrap();
    assert_eq!(committer.offset, BlockNumber(1));

    committer.commit_block(commit_block_request(1, Some(1), 0)).await.unwrap();
    assert_eq!(committer.offset, BlockNumber(1));

    committer.commit_block(commit_block_request(2, Some(2), 1)).await.unwrap();
    assert_eq!(committer.offset, BlockNumber(2));

    // The offset is not incremented in case of error.
    committer.commit_block(commit_block_request(3, Some(3), 3)).await.unwrap_err();
    assert_eq!(committer.offset, BlockNumber(2));

    committer.commit_block(commit_block_request(2, Some(4), 1)).await.unwrap_err();
    assert_eq!(committer.offset, BlockNumber(2));

    let offset = ApolloTestCommitter::load_block_number_metadata_or_panic(
        &mut committer.forest_storage,
        ForestMetadataType::CommitmentOffset,
    )
    .await;
    assert_eq!(offset, Some(BlockNumber(2)));
}

/// The expected global root comes from an independent implementation.
#[tokio::test]
async fn commit_block_returns_the_blake2s_global_root() {
    let mut committer = new_test_committer_of_hash_function::<Blake2sTreeHashFunction>().await;
    let response = committer.commit_block(commit_block_request(7, Some(7), 0)).await.unwrap();
    assert_eq!(
        response.global_root,
        GlobalRoot(StarkHash::from_hex_unchecked(
            "0x199e8bd03ca57e062eb91f550a38e3b293a39a97445d2ce38a716bf0296c957"
        ))
    );
}

#[tokio::test]
/// Committing the same block twice returns the same state root.
async fn commit_idempotent_test() {
    let mut committer = new_test_committer().await;
    let state_root_1 = committer.commit_block(commit_block_request(1, Some(1), 0)).await.unwrap();
    let state_root_2 = committer.commit_block(commit_block_request(1, Some(1), 0)).await.unwrap();
    assert_eq!(state_root_1, state_root_2);

    let state_root_3 = committer.commit_block(commit_block_request(2, None, 1)).await.unwrap();
    let state_root_4 = committer.commit_block(commit_block_request(2, None, 1)).await.unwrap();
    assert_eq!(state_root_3, state_root_4);

    assert_ne!(state_root_1, state_root_3);
}

#[tokio::test]
/// Commits blocks 0, 1. Reverts block 1.
async fn revert_happy_flow() {
    let mut committer = new_test_committer().await;
    let height_0 = 0;
    let height_1 = 1;
    let class_hash = 1_u64;
    let state_diff_1 = 1_u64;
    let state_diff_2 = 2_u64;

    // Block 0: ClassHash(1) → CompiledClassHash(1).
    let state_root = committer
        .commit_block(commit_block_request(state_diff_1, Some(state_diff_1), height_0))
        .await
        .unwrap()
        .global_root;

    // Block 1: ClassHash(1) → CompiledClassHash(2) (updates the same key as block 0).
    // Using the same key ensures that reverting block 1 (restoring ClassHash(1) to
    // CompiledClassHash(1)) brings the tree back to the exact state after block 0.
    committer
        .commit_block(CommitBlockRequest {
            state_diff: ThinStateDiff {
                class_hash_to_compiled_class_hash: indexmap! {
                    ClassHash(class_hash.into()) => CompiledClassHash(state_diff_2.into()),
                },
                ..Default::default()
            },
            state_diff_commitment: Some(StateDiffCommitment(PoseidonHash(state_diff_2.into()))),
            height: BlockNumber(height_1),
        })
        .await
        .unwrap();
    assert_eq!(committer.offset, BlockNumber(height_1 + 1));

    // Revert block 1: restore ClassHash(1) to CompiledClassHash(1).
    let response =
        committer.revert_block(revert_block_request(state_diff_1, height_1)).await.unwrap();

    assert_matches!(
        response,
        RevertBlockResponse::RevertedTo(reverted_state_root)
        if reverted_state_root == state_root
    );
    assert_eq!(committer.offset, BlockNumber(height_1));
}

#[tokio::test]
/// Commits blocks 0, 1. Reverts block 1 with a state diff that is not the reversed one.
async fn revert_to_invalid_global_root() {
    let mut committer = new_test_committer().await;
    let height_0 = 0;
    let state_root_0 = committer
        .commit_block(commit_block_request(1, Some(1), height_0))
        .await
        .unwrap()
        .global_root;

    let height_1 = 1;
    committer.commit_block(commit_block_request(2, Some(2), height_1)).await.unwrap();
    let response = committer.revert_block(revert_block_request(3, height_1)).await;

    assert_matches!(response, Err(CommitterError::InvalidRevertedGlobalRoot {
        stored_global_root: state_root,
        height: BlockNumber(height),
        ..
    })
    if height == height_0 && state_root == state_root_0
    );
    assert_eq!(committer.offset, BlockNumber(height_1 + 1));
}

#[tokio::test]
async fn revert_invalid_height() {
    let mut committer = new_test_committer().await;
    let mut height = 0;
    let state_diff_0 = 1;
    let state_diff_1 = 2;

    // Revert before any blocks are committed.
    let response = committer.revert_block(revert_block_request(5, height)).await.unwrap();
    assert_matches!(response, RevertBlockResponse::Uncommitted);

    committer.commit_block(commit_block_request(state_diff_0, Some(1), 0)).await.unwrap();
    height += 1;
    let state_root_1 = committer
        .commit_block(commit_block_request(state_diff_1, Some(2), 1))
        .await
        .unwrap()
        .global_root;
    let offset = height + 1;

    // Revert a future height.
    let response =
        committer.revert_block(revert_block_request(state_diff_0, offset + 1)).await.unwrap();
    assert_matches!(response, RevertBlockResponse::Uncommitted);

    // Revert the next height.
    let response =
        committer.revert_block(revert_block_request(state_diff_0, offset)).await.unwrap();
    assert_matches!(response, RevertBlockResponse::AlreadyReverted(reverted_state_root)
        if reverted_state_root == state_root_1
    );

    // Revert an old height.
    let response =
        committer.revert_block(revert_block_request(state_diff_0, offset - 2)).await.unwrap_err();
    assert_matches!(response, CommitterError::RevertHeightHole {
        input_height: BlockNumber(input_height),
        last_committed_block: BlockNumber(last_committed_block),
    }
    if input_height == offset - 2 && last_committed_block == offset - 1
    );

    assert_eq!(committer.offset, BlockNumber(offset));
}

#[tokio::test]
async fn verify_state_diff_hash_succeeds() {
    let mut committer = new_test_committer().await;
    committer.config.verify_state_diff_hash = true;
    let state_diff = get_state_diff(1);
    let state_diff_commitment = Some(calculate_state_diff_hash(&state_diff));
    let height = BlockNumber(0);
    committer
        .commit_block(CommitBlockRequest { state_diff, state_diff_commitment, height })
        .await
        .unwrap();
    assert_eq!(committer.offset, BlockNumber(height.0 + 1));
}

#[tokio::test]
async fn verify_state_diff_hash_fails() {
    let mut committer = new_test_committer().await;
    committer.config.verify_state_diff_hash = true;
    let state_diff = get_state_diff(1);
    let state_diff_commitment = Some(StateDiffCommitment(PoseidonHash(17.into())));
    let height = BlockNumber(0);
    let result = committer
        .commit_block(CommitBlockRequest { state_diff, state_diff_commitment, height })
        .await;
    assert_matches!(result, Err(CommitterError::StateDiffHashMismatch { .. }));
}

#[tokio::test]
#[traced_test]
async fn warn_when_block_commit_exceeds_duration_threshold() {
    let mut committer = new_test_committer().await;
    committer.config.commit_duration_warn_threshold_millis = Duration::ZERO;
    committer.commit_block(commit_block_request(1, Some(1), 0)).await.unwrap();
    assert!(logs_contain("Block 0 stats"));
    assert!(logs_contain("block commit duration above the"));
}

#[tokio::test]
#[traced_test]
async fn no_warn_when_block_commit_within_duration_threshold() {
    let mut committer = new_test_committer().await;
    committer.config.commit_duration_warn_threshold_millis = Duration::from_secs(3600);
    committer.commit_block(commit_block_request(1, Some(1), 0)).await.unwrap();
    assert!(!logs_contain("block commit duration above the"));
}

#[tokio::test]
async fn block_commit_latency_histogram_records_commit_duration() {
    let recorder = PrometheusBuilder::new().build_recorder();
    let _recorder_guard = metrics::set_default_local_recorder(&recorder);
    register_metrics(BlockNumber(0));

    let mut committer = new_test_committer().await;
    committer.commit_block(commit_block_request(1, Some(1), 0)).await.unwrap();

    let recorded_metrics = recorder.handle().render();
    let histogram_value =
        COMMITTER_BLOCK_COMMIT_LATENCY.parse_histogram_metric(&recorded_metrics).unwrap();
    assert_eq!(histogram_value.count, 1);
    assert!(histogram_value.sum > 0.0);
}

#[tokio::test]
async fn commitment_infos_range_lower_bound_gauge_tracks_range_deletion() {
    let recorder = PrometheusBuilder::new().build_recorder();
    let _recorder_guard = metrics::set_default_local_recorder(&recorder);
    register_metrics(BlockNumber(0));

    let mut committer = new_test_committer().await;
    pruning_config(&mut committer).retention_blocks = 1;
    pruning_config(&mut committer).range_deletion_interval_blocks = 2;
    // Committing height 2 moves the retention window start to 2, a full interval past 0.
    for height in 0..3 {
        committer.commit_block(commit_block_request(1, Some(1), height)).await.unwrap();
    }
    assert_eq!(committer.commitment_infos_range_lower_bound, BlockNumber(2));

    let recorded_metrics = recorder.handle().render();
    assert_eq!(
        COMMITTER_COMMITMENT_INFOS_RANGE_LOWER_BOUND.parse_numeric_metric::<u64>(&recorded_metrics),
        Some(2)
    );
}
