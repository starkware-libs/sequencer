use std::collections::HashMap;
use std::sync::LazyLock;

use blockifier::state::accessed_keys::AccessedKeys;
use expect_test::{expect, Expect};
use rand::rngs::SmallRng;
use rand::SeedableRng;
use rstest::rstest;
use rstest_reuse::{apply, template};
use starknet_api::core::{ClassHash, ContractAddress};
use starknet_api::hash::{HashOutput, StateRoots};
use starknet_patricia::patricia_merkle_tree::filled_tree::tree::FilledTree;
use starknet_patricia::patricia_merkle_tree::node_data::inner_node::Preimage;
use starknet_patricia::patricia_merkle_tree::storage_proof_verification::verify_patricia_proof;
use starknet_patricia_storage::map_storage::MapStorage;
use starknet_types_core::felt::{Felt, NonZeroFelt};
use starknet_types_core::hash::{Blake2Felt252, StarkHash};

use crate::block_committer::commit::commit_block;
use crate::block_committer::in_memory_commit::commit_state_diff_with_witnesses;
use crate::block_committer::input::{
    Input,
    ReaderConfig,
    StarknetStorageKey,
    StarknetStorageValue,
    StateDiff,
};
use crate::block_committer::measurements_util::NoMeasurements;
use crate::block_committer::state_diff_generator::generate_random_state_diff;
use crate::db::facts_db::types::FactsDbInitialRead;
use crate::db::facts_db::FactsDb;
use crate::db::forest_trait::{
    EmptyInitialReadContext,
    ForestHasher,
    ForestReader,
    ForestWriter,
    StorageInitializer,
};
use crate::db::index_db::{IndexDb, IndexDbReadContext};
use crate::forest::filled_forest::FilledForest;
use crate::hash_function::hash::{
    Blake2sTreeHashFunction,
    ForestHashFunction,
    CONTRACT_CLASS_LEAF_V0,
};
use crate::patricia_merkle_tree::types::CompiledClassHash;

static FIRST_CONTRACT_ADDRESS: LazyLock<ContractAddress> =
    LazyLock::new(|| ContractAddress::from(1_u128));
static SECOND_CONTRACT_ADDRESS: LazyLock<ContractAddress> =
    LazyLock::new(|| ContractAddress::from(1_u128 << 100));

const EXPECTED_ROOTS_SIMPLE_CASE: Expect = expect![[r#"
    StateRoots {
        contracts_trie_root_hash: HashOutput(
            0x6a70cc05bcb982d269d9c7a66f92a5e9265c451871bc25487ca61c40e0f1829,
        ),
        classes_trie_root_hash: HashOutput(
            0x7ae8007b033a1c032c6a791331f56a652833b0b25633587318276f4462c8c1c,
        ),
    }
"#]];

const EXPECTED_ROOTS_RANDOM_CASE: Expect = expect![[r#"
    StateRoots {
        contracts_trie_root_hash: HashOutput(
            0x10e1ce578ade4251dcb0fe04de3a3e17b73998cee1a814a5e59ba8e0bd872a6,
        ),
        classes_trie_root_hash: HashOutput(
            0x0,
        ),
    }
"#]];

const EXPECTED_BLAKE2S_ROOTS_SIMPLE_CASE: Expect = expect![[r#"
    StateRoots {
        contracts_trie_root_hash: HashOutput(
            0x6db941fa93e9d2e1e0447f76eadeaef95baa974ca8361857b23a633ea53c151,
        ),
        classes_trie_root_hash: HashOutput(
            0x574400c1a83a274dae8fdabce2c8b0524649acf81d09731e5ff36b6c95766a5,
        ),
    }
"#]];

const EXPECTED_BLAKE2S_ROOTS_RANDOM_CASE: Expect = expect![[r#"
    StateRoots {
        contracts_trie_root_hash: HashOutput(
            0x1c21a703db83a267786a2fd812d40b17bb629c7079fcdb5314759c548fcdea,
        ),
        classes_trie_root_hash: HashOutput(
            0x0,
        ),
    }
"#]];

const N_RANDOM_STATE_UPDATES: usize = 200;

impl From<StateRoots> for FactsDbInitialRead {
    fn from(roots: StateRoots) -> Self {
        Self(roots)
    }
}

impl From<StateRoots> for IndexDbReadContext {
    fn from(_roots: StateRoots) -> Self {
        Self
    }
}

#[template]
#[rstest]
#[case([get_first_state_diff(), get_second_state_diff()], &EXPECTED_ROOTS_SIMPLE_CASE)]
#[case(get_random_state_diffs(), &EXPECTED_ROOTS_RANDOM_CASE)]
fn state_diff_cases(#[case] state_diffs: [StateDiff; 2], #[case] expected_roots: &Expect) {}

#[apply(state_diff_cases)]
#[tokio::test]
#[rstest]
async fn test_commit_two_consecutive_blocks_facts_layout(
    #[case] state_diffs: [StateDiff; 2],
    #[case] expected_roots: &Expect,
) {
    test_commit_two_consecutive_blocks::<FactsDb<MapStorage>>(
        FactsDb::new,
        FactsDbInitialRead(StateRoots::EMPTY),
        state_diffs,
        expected_roots,
    )
    .await;
}

#[apply(state_diff_cases)]
#[tokio::test]
#[rstest]
async fn test_commit_two_consecutive_blocks_index_layout(
    #[case] state_diffs: [StateDiff; 2],
    #[case] expected_roots: &Expect,
) {
    test_commit_two_consecutive_blocks::<IndexDb<MapStorage>>(
        IndexDb::new,
        IndexDbReadContext::create_empty(),
        state_diffs,
        expected_roots,
    )
    .await;
}

#[rstest]
#[case([get_first_state_diff(), get_second_state_diff()], &EXPECTED_BLAKE2S_ROOTS_SIMPLE_CASE)]
#[case(get_random_state_diffs(), &EXPECTED_BLAKE2S_ROOTS_RANDOM_CASE)]
#[tokio::test]
async fn test_commit_two_consecutive_blocks_index_layout_blake2s(
    #[case] state_diffs: [StateDiff; 2],
    #[case] expected_roots: &Expect,
) {
    test_commit_two_consecutive_blocks::<IndexDb<MapStorage, Blake2sTreeHashFunction>>(
        IndexDb::new,
        IndexDbReadContext::create_empty(),
        state_diffs,
        expected_roots,
    )
    .await;
}

async fn commit_blake2s_block(state_diff: StateDiff) -> FilledForest {
    let mut db = IndexDb::<MapStorage, Blake2sTreeHashFunction>::new(MapStorage::default());
    let input = Input {
        state_diff,
        initial_read_context: IndexDbReadContext::create_empty(),
        config: ReaderConfig::default(),
    };
    commit_block(input, &mut db, &mut NoMeasurements).await.unwrap().0
}

/// A trie with one leaf is an edge node from the root to the leaf.
#[tokio::test]
async fn test_commit_block_uses_the_hash_function_of_the_storage() {
    let (class_hash, compiled_class_hash) = (Felt::from(7_u8), Felt::from(9_u8));
    let filled_forest = commit_blake2s_block(StateDiff {
        class_hash_to_compiled_class_hash: HashMap::from([(
            ClassHash(class_hash),
            CompiledClassHash(compiled_class_hash),
        )]),
        ..Default::default()
    })
    .await;

    let leaf_hash = Blake2Felt252::hash(&CONTRACT_CLASS_LEAF_V0, &compiled_class_hash);
    let expected_root = Blake2Felt252::hash(&leaf_hash, &class_hash) + Felt::from(251_u8);
    assert_eq!(filled_forest.get_compiled_class_root_hash(), HashOutput(expected_root));
}

/// A storage trie with one leaf is an edge node from the root to the hash of the key.
#[tokio::test]
async fn test_blake2s_storage_trie_root() {
    let (key, value) = (Felt::from(7_u8), Felt::from(9_u8));
    let filled_forest = commit_blake2s_block(StateDiff {
        storage_updates: HashMap::from([(
            *FIRST_CONTRACT_ADDRESS,
            HashMap::from([(key.try_into().unwrap(), StarknetStorageValue(value))]),
        )]),
        ..Default::default()
    })
    .await;

    let leaf_index_bound = NonZeroFelt::try_from(Felt::TWO.pow(251_u8)).unwrap();
    let path_to_leaf = Blake2Felt252::hash_single(&key).mod_floor(&leaf_index_bound);
    assert_ne!(path_to_leaf, key);
    let expected_root = Blake2Felt252::hash(&value, &path_to_leaf) + Felt::from(251_u8);
    assert_eq!(
        filled_forest.storage_tries[&*FIRST_CONTRACT_ADDRESS].get_root_hash(),
        HashOutput(expected_root)
    );
}

/// A storage value of zero removes the leaf from the place of the hash of its key.
#[tokio::test]
async fn test_blake2s_storage_leaf_deletion() {
    let storage_update = |value: u8| StateDiff {
        storage_updates: HashMap::from([(
            *FIRST_CONTRACT_ADDRESS,
            HashMap::from([(StarknetStorageKey::from(7_u128), StarknetStorageValue(value.into()))]),
        )]),
        ..Default::default()
    };
    let roots = commit_two_consecutive_blocks::<IndexDb<MapStorage, Blake2sTreeHashFunction>>(
        IndexDb::new,
        IndexDbReadContext::create_empty(),
        [storage_update(9), storage_update(0)],
    )
    .await;
    assert_eq!(roots, StateRoots::EMPTY);
}

/// A commit on top of a stored forest gives the roots of one commit of both state diffs.
#[tokio::test]
async fn test_blake2s_commit_on_top_of_a_stored_forest() {
    let [first_state_diff, second_state_diff] = [get_first_state_diff(), get_second_state_diff()];
    let mut both_state_diffs = first_state_diff.clone();
    both_state_diffs.extend(second_state_diff.clone());

    let roots_of_two_commits =
        commit_two_consecutive_blocks::<IndexDb<MapStorage, Blake2sTreeHashFunction>>(
            IndexDb::new,
            IndexDbReadContext::create_empty(),
            [first_state_diff, second_state_diff],
        )
        .await;
    let roots_of_one_commit =
        commit_two_consecutive_blocks::<IndexDb<MapStorage, Blake2sTreeHashFunction>>(
            IndexDb::new,
            IndexDbReadContext::create_empty(),
            [both_state_diffs, StateDiff::default()],
        )
        .await;
    assert_eq!(roots_of_two_commits, roots_of_one_commit);
}

async fn test_commit_two_consecutive_blocks<Db: ForestReader + ForestWriter + ForestHasher>(
    db_generator: impl FnOnce(MapStorage) -> Db,
    initial_read_context: Db::InitialReadContext,
    state_diffs: [StateDiff; 2],
    expected_roots: &Expect,
) where
    Db::InitialReadContext: From<StateRoots>,
{
    let roots =
        commit_two_consecutive_blocks(db_generator, initial_read_context, state_diffs).await;
    expected_roots.assert_debug_eq(&roots);
}

async fn commit_two_consecutive_blocks<Db: ForestReader + ForestWriter + ForestHasher>(
    db_generator: impl FnOnce(MapStorage) -> Db,
    initial_read_context: Db::InitialReadContext,
    [first_state_diff, second_state_diff]: [StateDiff; 2],
) -> StateRoots
where
    Db::InitialReadContext: From<StateRoots>,
{
    let storage = MapStorage::default();
    let mut db = db_generator(storage);

    let mut input = Input {
        state_diff: first_state_diff,
        initial_read_context,
        config: ReaderConfig::default(),
    };
    let (filled_forest, _deleted_nodes) =
        commit_block(input, &mut db, &mut NoMeasurements).await.unwrap();
    db.write(&filled_forest).await.unwrap();

    input = Input {
        state_diff: second_state_diff,
        initial_read_context: filled_forest.state_roots().into(),
        config: ReaderConfig::default(),
    };

    let (filled_forest, _deleted_nodes) =
        commit_block(input, &mut db, &mut NoMeasurements).await.unwrap();
    db.write(&filled_forest).await.unwrap();

    filled_forest.state_roots()
}

fn get_first_state_diff() -> StateDiff {
    let mut contract_class_changes = HashMap::new();
    contract_class_changes.insert(*FIRST_CONTRACT_ADDRESS, ClassHash(Felt::ONE));
    contract_class_changes.insert(*SECOND_CONTRACT_ADDRESS, ClassHash(Felt::TWO));

    let mut individual_storage_changes = HashMap::new();
    individual_storage_changes
        .insert(StarknetStorageKey::from(1_u128), StarknetStorageValue(Felt::from(1_u128)));
    individual_storage_changes
        .insert(StarknetStorageKey::from(2_u128), StarknetStorageValue(Felt::from(2_u128)));

    let mut storage_updates = HashMap::new();
    storage_updates.insert(*FIRST_CONTRACT_ADDRESS, individual_storage_changes.clone());
    storage_updates.insert(*SECOND_CONTRACT_ADDRESS, individual_storage_changes);

    StateDiff {
        address_to_class_hash: contract_class_changes,
        address_to_nonce: HashMap::new(),
        class_hash_to_compiled_class_hash: HashMap::new(),
        storage_updates,
    }
}

fn get_second_state_diff() -> StateDiff {
    let mut contract_class_changes = HashMap::new();
    contract_class_changes.insert(*FIRST_CONTRACT_ADDRESS, ClassHash(Felt::TWO));

    let mut individual_storage_changes = HashMap::new();
    individual_storage_changes
        .insert(StarknetStorageKey::from(1_u128), StarknetStorageValue(Felt::from(2_u128)));
    individual_storage_changes
        .insert(StarknetStorageKey::from(2_u128), StarknetStorageValue(Felt::from(4_u128)));

    let mut storage_updates = HashMap::new();
    storage_updates.insert(*SECOND_CONTRACT_ADDRESS, individual_storage_changes);

    let mut declarations = HashMap::new();
    declarations.insert(ClassHash(Felt::THREE), CompiledClassHash(Felt::THREE));

    StateDiff {
        address_to_class_hash: contract_class_changes,
        address_to_nonce: HashMap::new(),
        class_hash_to_compiled_class_hash: declarations,
        storage_updates,
    }
}

fn get_random_state_diffs() -> [StateDiff; 2] {
    // Use a constant seed for reproducibility.
    let mut seed = 42_u64;
    let mut rng = SmallRng::seed_from_u64(seed);
    let first_state_diff = generate_random_state_diff(&mut rng, N_RANDOM_STATE_UPDATES, None);
    seed += 1;
    rng = SmallRng::seed_from_u64(seed);
    let second_state_diff = generate_random_state_diff(&mut rng, N_RANDOM_STATE_UPDATES, None);
    [first_state_diff, second_state_diff]
}

#[tokio::test]
async fn test_blake2s_witnesses_lead_to_the_leaf_of_the_storage_key() {
    let mut index_db = IndexDb::<MapStorage, Blake2sTreeHashFunction>::new(MapStorage::default());
    let storage_updates = (1_u8..=3)
        .map(|i| (StarknetStorageKey(i.into()), StarknetStorageValue(Felt::from(i))))
        .collect();
    let state_diff = StateDiff {
        storage_updates: HashMap::from([(*FIRST_CONTRACT_ADDRESS, storage_updates)]),
        ..Default::default()
    };
    let accessed_keys = AccessedKeys {
        storage_keys: [(*FIRST_CONTRACT_ADDRESS, 2_u8.into())].into(),
        accessed_contracts: [*FIRST_CONTRACT_ADDRESS].into(),
        ..Default::default()
    };
    let (_, infos) =
        commit_state_diff_with_witnesses(&mut index_db, state_diff, &accessed_keys).await.unwrap();
    let info = &infos.storage_tries_commitment_infos[&*FIRST_CONTRACT_ADDRESS];
    let preimages = info
        .commitment_facts
        .iter()
        .map(|(hash, raw_preimage)| (*hash, Preimage::try_from(raw_preimage).unwrap()))
        .collect();
    let leaf_index = Blake2sTreeHashFunction::storage_leaf_index(&StarknetStorageKey(2_u8.into()));
    verify_patricia_proof::<StarknetStorageValue, Blake2sTreeHashFunction>(
        info.updated_root,
        &preimages,
        &HashMap::from([(leaf_index, HashOutput(Felt::TWO))]),
    )
    .unwrap();
}
