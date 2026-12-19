use hex;
use rstest::rstest;
use starknet_api::core::{ClassHash, GlobalRoot, Nonce, GLOBAL_STATE_VERSION};
use starknet_api::hash::{HashOutput, StateRoots};
use starknet_patricia::patricia_merkle_tree::node_data::inner_node::{
    BinaryData,
    EdgeData,
    EdgePathLength,
    NodeData,
    PathToBottom,
};
use starknet_patricia::patricia_merkle_tree::types::NodeIndex;
use starknet_patricia::patricia_merkle_tree::updated_skeleton_tree::hash_function::TreeHashFunction;
use starknet_types_core::felt::Felt;
use starknet_types_core::hash::{Blake2Felt252, Pedersen};

use crate::block_committer::input::{StarknetStorageKey, StarknetStorageValue};
use crate::db::index_db::leaves::{
    IndexLayoutCompiledClassHash,
    IndexLayoutContractState,
    IndexLayoutStarknetStorageValue,
};
use crate::hash_function::hash::{
    low_251_bits,
    Blake2sTreeHashFunction,
    ForestHashFunction,
    TreeHashFunctionImpl,
    CONTRACT_CLASS_LEAF_V0,
    CONTRACT_STATE_HASH_VERSION,
};
use crate::patricia_merkle_tree::leaf::leaf_impl::ContractState;
use crate::patricia_merkle_tree::types::CompiledClassHash;

#[rstest]
// Random StateTreeTuples and the expected hash results were generated and computed elsewhere.
#[case(
    NodeData::Leaf(
        ContractState {
            class_hash: ClassHash(Felt::from_hex("0x150917f3bba17e3c0be685981d6cf8874098a857f354d374688e76eb69f44ab").unwrap()),
            storage_root_hash: HashOutput(Felt::from_hex("0x5d6b3a46ac855f3cea9af60e13cc6c81bf237b901f49f73981a521d4cb6c50c").unwrap()),
            nonce: Nonce(Felt::from_hex("0x38").unwrap())

        }
    ),
    Felt::from_hex("0x3f27688d56740e5e238acde5b408154563c4f6e05514b8029e86ad51c388f8b").unwrap()
)]
#[case(
    NodeData::Leaf(
        ContractState{
            class_hash: ClassHash(Felt::from_hex("0x2c9982b9bd36f16e409c98616e43dbc9e4b47db8a8e8edc3b915bc4dab3c61c").unwrap()),
            storage_root_hash: HashOutput(Felt::from_hex("0x63d7c2a04df01e361238cf4bf07b7cee2e3c5ee58b4ec37cf279aed9ac8d013").unwrap()),
            nonce: Nonce(Felt::from_hex("0x1b").unwrap())
        }
    ),
    Felt::from_hex("0x26e95377fcfa70a9882dc08653b7dc77165befe23971aa2fa5b926ff81af6cc").unwrap()
)]
#[case(
    NodeData::Leaf(
        ContractState{
            class_hash: ClassHash(Felt::from_hex("0x314bd50b446c4e8c3a82b0eb9326e532432fbd925ab7afea236f7f8618848a2").unwrap()),
            storage_root_hash: HashOutput(Felt::from_hex("0x1118159298289b372808e6b008b6bc9d68f5ebc060962ea1331fdc70cf3d047").unwrap()),
            nonce: Nonce(Felt::from_hex("0x47").unwrap())
        }
    ),
    Felt::from_hex("0x1b20bbb35009bf03f86fb092b56a9c44deedbcca6addf8f7640f54a48ba5bbc").unwrap()
)]
fn test_tree_hash_function_contract_state_leaf(
    #[case] node_data: NodeData<ContractState, HashOutput>,
    #[case] expected_hash: Felt,
) {
    let hash_output = TreeHashFunctionImpl::compute_node_hash(&node_data);
    assert_eq!(hash_output, HashOutput(expected_hash));
}

#[rstest]
#[case(
    NodeData::Leaf(CompiledClassHash(Felt::from_hex("0xACDC").unwrap())),
    Felt::from_hex("0x49ed9a06987e7e55770d6c4d7d16b819ad984bf4aed552042847380cc31210d").unwrap()
)]
fn test_tree_hash_function_compiled_class_hash_leaf(
    #[case] node_data: NodeData<CompiledClassHash, HashOutput>,
    #[case] expected_hash: Felt,
) {
    let hash_output = TreeHashFunctionImpl::compute_node_hash(&node_data);
    assert_eq!(hash_output, HashOutput(expected_hash));
}

#[rstest]
// Expected hash value was computed independently.
#[case(NodeData::Leaf(StarknetStorageValue(Felt::from_hex("0xDEAFBEEF").unwrap())), Felt::from_hex("0xDEAFBEEF").unwrap())]
fn test_tree_hash_function_storage_leaf(
    #[case] node_data: NodeData<StarknetStorageValue, HashOutput>,
    #[case] expected_hash: Felt,
) {
    let hash_output = TreeHashFunctionImpl::compute_node_hash(&node_data);
    assert_eq!(hash_output, HashOutput(expected_hash));
}

#[rstest]
#[case(Felt::ONE, Felt::TWO, Felt::from_hex("0x5bb9440e27889a364bcb678b1f679ecd1347acdedcbf36e83494f857cc58026").unwrap())]
#[case(Felt::from(0xBE_u128), Felt::from(0xA0BEE_u128), Felt::from_hex("0x4e8f149d7d5adb77a8c85b631a3acb6fb9aa5ecb06ea4ec105753629243e380").unwrap())]
#[case(Felt::from(0x1234_u128), Felt::from(0xABCD_u128), Felt::from_hex("0x615bb8d47888d2987ad0c63fc06e9e771930986a4dd8adc55617febfcf3639e").unwrap())]
fn test_tree_hash_function_impl_binary_node(
    #[case] left_hash: Felt,
    #[case] right_hash: Felt,
    #[case] expected_hash: Felt,
) {
    use starknet_types_core::hash::StarkHash;

    let hash_output = TreeHashFunctionImpl::compute_node_hash(&NodeData::<
        StarknetStorageValue,
        HashOutput,
    >::Binary(BinaryData {
        left_data: HashOutput(left_hash),
        right_data: HashOutput(right_hash),
    }));
    assert_eq!(hash_output, HashOutput(Pedersen::hash(&left_hash, &right_hash)));
    assert_eq!(hash_output, HashOutput(expected_hash));
}

#[rstest]
#[case(Felt::ONE, 2_u128, 3,  Felt::from_hex("0x5bb9440e27889a364bcb678b1f679ecd1347acdedcbf36e83494f857cc58029").unwrap())]
#[case(Felt::from(0xBE_u128), 0xA0BEE_u128, 0xBB,  Felt::from_hex("0x4e8f149d7d5adb77a8c85b631a3acb6fb9aa5ecb06ea4ec105753629243e43b").unwrap())]
#[case(Felt::from(0x1234ABCD_u128),42_u128,6, Felt::from_hex("0x1d937094c09b5f8e26a662d21911871e3cbc6858d55cc49af9848ea6fed4e9").unwrap())]
fn test_tree_hash_function_impl_edge_node(
    #[case] bottom_hash: Felt,
    #[case] edge_path: u128,
    #[case] length: u8,
    #[case] expected_hash: Felt,
) {
    use starknet_types_core::hash::StarkHash;

    let hash_output = TreeHashFunctionImpl::compute_node_hash(&NodeData::<
        StarknetStorageValue,
        HashOutput,
    >::Edge(EdgeData {
        bottom_data: HashOutput(bottom_hash),
        path_to_bottom: PathToBottom::new(edge_path.into(), EdgePathLength::new(length).unwrap())
            .unwrap(),
    }));
    let direct_hash_computation =
        HashOutput(Pedersen::hash(&bottom_hash, &edge_path.into()) + Felt::from(length));
    assert_eq!(hash_output, HashOutput(expected_hash));
    assert_eq!(hash_output, direct_hash_computation);
}

#[rstest]
fn test_constant_contract_class_leaf_v0() {
    assert_eq!(
        hex::decode(CONTRACT_CLASS_LEAF_V0.to_hex_string().trim_start_matches("0x")).unwrap(),
        b"CONTRACT_CLASS_LEAF_V0".as_slice()
    );
}

fn blake(left: Felt, right: Felt) -> Felt {
    use starknet_types_core::hash::StarkHash;

    Blake2Felt252::hash(&left, &right)
}

#[test]
fn test_blake2s_tree_hash_function_leaves() {
    let (class_hash, storage_root, nonce) = (Felt::from(0x11_u8), Felt::from(0x22_u8), Felt::THREE);
    let contract_state = ContractState {
        class_hash: ClassHash(class_hash),
        storage_root_hash: HashOutput(storage_root),
        nonce: Nonce(nonce),
    };
    assert_eq!(
        Blake2sTreeHashFunction::compute_leaf_hash(&contract_state).0,
        blake(blake(blake(class_hash, storage_root), nonce), CONTRACT_STATE_HASH_VERSION)
    );

    let compiled_class_hash = Felt::from(0x33_u8);
    assert_eq!(
        Blake2sTreeHashFunction::compute_leaf_hash(&CompiledClassHash(compiled_class_hash)).0,
        blake(CONTRACT_CLASS_LEAF_V0, compiled_class_hash)
    );

    let storage_value = Felt::from(0xDEAFBEEF_u32);
    assert_eq!(
        Blake2sTreeHashFunction::compute_leaf_hash(&StarknetStorageValue(storage_value)).0,
        storage_value
    );
}

/// A leaf has the same hash in both storage layouts.
#[test]
fn test_blake2s_index_layout_leaves() {
    let contract_state = ContractState {
        class_hash: ClassHash(Felt::from(0x11_u8)),
        storage_root_hash: HashOutput(Felt::from(0x22_u8)),
        nonce: Nonce(Felt::THREE),
    };
    assert_eq!(
        Blake2sTreeHashFunction::compute_leaf_hash(&IndexLayoutContractState(
            contract_state.clone()
        )),
        Blake2sTreeHashFunction::compute_leaf_hash(&contract_state)
    );

    let compiled_class_hash = CompiledClassHash(Felt::from(0x33_u8));
    assert_eq!(
        Blake2sTreeHashFunction::compute_leaf_hash(&IndexLayoutCompiledClassHash(
            compiled_class_hash
        )),
        Blake2sTreeHashFunction::compute_leaf_hash(&compiled_class_hash)
    );

    let storage_value = StarknetStorageValue(Felt::from(0xDEAFBEEF_u32));
    assert_eq!(
        Blake2sTreeHashFunction::compute_leaf_hash(&IndexLayoutStarknetStorageValue(storage_value)),
        Blake2sTreeHashFunction::compute_leaf_hash(&storage_value)
    );
}

/// The inner nodes of every trie are hashed with Blake2s.
#[test]
fn test_blake2s_tree_hash_function_inner_nodes() {
    let (left, right) = (Felt::from(0x1234_u16), Felt::from(0xABCD_u16));
    let binary_data = BinaryData { left_data: HashOutput(left), right_data: HashOutput(right) };
    assert_eq!(
        <Blake2sTreeHashFunction as TreeHashFunction<ContractState>>::compute_node_hash(
            &NodeData::Binary(binary_data.clone())
        ),
        HashOutput(blake(left, right))
    );
    assert_eq!(
        <Blake2sTreeHashFunction as TreeHashFunction<CompiledClassHash>>::compute_node_hash(
            &NodeData::Binary(binary_data)
        ),
        HashOutput(blake(left, right))
    );

    let (bottom, path, length) = (Felt::from(0xBE_u8), 0xA0BEE_u128, 0xBB_u8);
    let path_to_bottom =
        PathToBottom::new(path.into(), EdgePathLength::new(length).unwrap()).unwrap();
    let edge_hash =
        <Blake2sTreeHashFunction as TreeHashFunction<StarknetStorageValue>>::compute_node_hash(
            &NodeData::Edge(EdgeData { bottom_data: HashOutput(bottom), path_to_bottom }),
        );
    assert_eq!(edge_hash.0, blake(bottom, Felt::from(path)) + Felt::from(length));
}

#[test]
fn test_global_root_per_hash_function() {
    use starknet_types_core::hash::StarkHash;

    let state_roots = StateRoots {
        contracts_trie_root_hash: HashOutput(Felt::from(0x77_u8)),
        classes_trie_root_hash: HashOutput(Felt::from(0x99_u8)),
    };
    assert_eq!(TreeHashFunctionImpl::global_root(&state_roots), state_roots.global_root());
    assert_eq!(
        Blake2sTreeHashFunction::global_root(&state_roots).0,
        Blake2Felt252::hash_array(&[
            GLOBAL_STATE_VERSION,
            state_roots.contracts_trie_root_hash.0,
            state_roots.classes_trie_root_hash.0,
        ])
    );
    // The expected root comes from an independent implementation.
    assert_eq!(
        Blake2sTreeHashFunction::global_root(&state_roots).0,
        Felt::from_hex_unchecked(
            "0x5b9ac74ee76c5047a871c6eca9873ef4464b19fae0be9f8ebc54c7bffec24c8"
        )
    );
    assert_eq!(
        Blake2sTreeHashFunction::global_root(&StateRoots::EMPTY),
        GlobalRoot::ROOT_OF_EMPTY_STATE
    );
}

#[test]
fn test_low_251_bits() {
    let leaf_index_bound = Felt::TWO.pow(251_u8);
    assert_eq!(low_251_bits(leaf_index_bound - Felt::ONE), leaf_index_bound - Felt::ONE);
    assert_eq!(low_251_bits(leaf_index_bound + Felt::THREE), Felt::THREE);
    assert_eq!(low_251_bits(Felt::MAX), Felt::MAX - leaf_index_bound);
}

#[rstest]
// The expected Blake2s leaf indices come from an independent implementation.
#[case::key_below_2_pow_63(
    Felt::from(7_u8),
    "0x4b2400956127ec82b8b4f6aca24db39d6e63aa569c8a4dddcaac8d88c14e848"
)]
#[case::key_above_2_pow_63(
    Felt::TWO.pow(200_u8) + Felt::from(7_u8),
    "0x705e203d611f7d0ce542b207460d9ef60bf5e8d25f410d7bcb08b14fc705e94"
)]
fn test_storage_leaf_index_per_hash_function(#[case] key: Felt, #[case] blake2s_leaf_index: &str) {
    let storage_key = StarknetStorageKey::try_from(key).unwrap();
    assert_eq!(
        TreeHashFunctionImpl::storage_leaf_index(&storage_key),
        NodeIndex::from_leaf_felt(&key)
    );
    assert_eq!(
        Blake2sTreeHashFunction::storage_leaf_index(&storage_key),
        NodeIndex::from_leaf_felt(&Felt::from_hex_unchecked(blake2s_leaf_index))
    );
}
