use std::convert::AsRef;

use starknet_api::hash::HashOutput;
use starknet_patricia::patricia_merkle_tree::node_data::inner_node::NodeData;
use starknet_patricia::patricia_merkle_tree::types::NodeIndex;
use starknet_patricia::patricia_merkle_tree::updated_skeleton_tree::hash_function::{
    HashFunction,
    TreeHashFunction,
};
use starknet_types_core::felt::Felt;
use starknet_types_core::hash::{Blake2Felt252, Pedersen, Poseidon, StarkHash};

use crate::block_committer::input::{StarknetStorageKey, StarknetStorageValue};
use crate::db::index_db::leaves::{
    IndexLayoutCompiledClassHash,
    IndexLayoutContractState,
    IndexLayoutStarknetStorageValue,
};
use crate::patricia_merkle_tree::leaf::leaf_impl::ContractState;
use crate::patricia_merkle_tree::types::CompiledClassHash;

pub const CONTRACT_STATE_HASH_VERSION: Felt = Felt::ZERO;

// The hex string corresponding to b'CONTRACT_CLASS_LEAF_V0' in big-endian.
pub const CONTRACT_CLASS_LEAF_V0: Felt =
    Felt::from_hex_unchecked("0x434f4e54524143545f434c4153535f4c4541465f5630");

/// Implementation of HashFunction for Pedersen hash function.
pub struct PedersenHashFunction;
impl HashFunction for PedersenHashFunction {
    fn hash(left: &Felt, right: &Felt) -> HashOutput {
        HashOutput(Pedersen::hash(left, right))
    }
}

/// Implementation of HashFunction for Poseidon hash function.
pub struct PoseidonHashFunction;
impl HashFunction for PoseidonHashFunction {
    fn hash(left: &Felt, right: &Felt) -> HashOutput {
        HashOutput(Poseidon::hash(left, right))
    }
}

pub struct Blake2sHashFunction;
impl HashFunction for Blake2sHashFunction {
    fn hash(left: &Felt, right: &Felt) -> HashOutput {
        HashOutput(Blake2Felt252::hash(left, right))
    }
}

/// The hash function of the tries of the state.
pub type TreeHashFunctionImpl = PedersenPoseidonTreeHashFunction;

/// Pedersen in the contracts trie and the storage tries, Poseidon in the classes trie.
#[derive(Debug, PartialEq)]
pub struct PedersenPoseidonTreeHashFunction;

/// Implementation of TreeHashFunction for contracts trie.
/// The implementation is based on the following reference:
/// <https://docs.starknet.io/learn/protocol/state#trie-construction>
impl TreeHashFunction<ContractState> for PedersenPoseidonTreeHashFunction {
    fn compute_leaf_hash(contract_state: &ContractState) -> HashOutput {
        compute_contract_state_leaf_hash::<PedersenHashFunction, _>(contract_state)
    }
    fn compute_node_hash(node_data: &NodeData<ContractState, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<PedersenHashFunction>(node_data)
    }
}

impl TreeHashFunction<IndexLayoutContractState> for PedersenPoseidonTreeHashFunction {
    fn compute_leaf_hash(contract_state: &IndexLayoutContractState) -> HashOutput {
        compute_contract_state_leaf_hash::<PedersenHashFunction, _>(contract_state)
    }
    fn compute_node_hash(node_data: &NodeData<IndexLayoutContractState, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<PedersenHashFunction>(node_data)
    }
}

fn compute_contract_state_leaf_hash<H: HashFunction, L: AsRef<ContractState>>(
    contract_state_leaf: &L,
) -> HashOutput {
    let contract_state: &ContractState = contract_state_leaf.as_ref();
    let class_hash_and_storage_root =
        H::hash(&contract_state.class_hash.0, &contract_state.storage_root_hash.0);
    let with_nonce = H::hash(&class_hash_and_storage_root.0, &contract_state.nonce.0);
    H::hash(&with_nonce.0, &CONTRACT_STATE_HASH_VERSION)
}

/// Implementation of TreeHashFunction for the classes trie.
/// The implementation is based on the following reference:
/// <https://docs.starknet.io/learn/protocol/state#trie-construction>
impl TreeHashFunction<CompiledClassHash> for PedersenPoseidonTreeHashFunction {
    fn compute_leaf_hash(compiled_class_hash: &CompiledClassHash) -> HashOutput {
        compute_compiled_class_leaf_hash::<PoseidonHashFunction, _>(compiled_class_hash)
    }
    fn compute_node_hash(node_data: &NodeData<CompiledClassHash, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<PoseidonHashFunction>(node_data)
    }
}

impl TreeHashFunction<IndexLayoutCompiledClassHash> for PedersenPoseidonTreeHashFunction {
    fn compute_leaf_hash(compiled_class_hash: &IndexLayoutCompiledClassHash) -> HashOutput {
        compute_compiled_class_leaf_hash::<PoseidonHashFunction, _>(compiled_class_hash)
    }
    fn compute_node_hash(
        node_data: &NodeData<IndexLayoutCompiledClassHash, HashOutput>,
    ) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<PoseidonHashFunction>(node_data)
    }
}

fn compute_compiled_class_leaf_hash<H: HashFunction, L: AsRef<CompiledClassHash>>(
    compiled_class_hash_leaf: &L,
) -> HashOutput {
    let compiled_class_hash: &CompiledClassHash = compiled_class_hash_leaf.as_ref();
    H::hash(&CONTRACT_CLASS_LEAF_V0, &compiled_class_hash.0)
}

/// Implementation of TreeHashFunction for the storage trie.
/// The implementation is based on the following reference:
/// <https://docs.starknet.io/learn/protocol/state#trie-construction>
impl TreeHashFunction<StarknetStorageValue> for PedersenPoseidonTreeHashFunction {
    fn compute_leaf_hash(storage_value: &StarknetStorageValue) -> HashOutput {
        HashOutput(storage_value.0)
    }
    fn compute_node_hash(node_data: &NodeData<StarknetStorageValue, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<PedersenHashFunction>(node_data)
    }
}

impl TreeHashFunction<IndexLayoutStarknetStorageValue> for PedersenPoseidonTreeHashFunction {
    fn compute_leaf_hash(storage_value: &IndexLayoutStarknetStorageValue) -> HashOutput {
        HashOutput(storage_value.0.0)
    }
    fn compute_node_hash(
        node_data: &NodeData<IndexLayoutStarknetStorageValue, HashOutput>,
    ) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<PedersenHashFunction>(node_data)
    }
}

/// Blake2s as the hash of every node, of the contract state leaf and of the class leaf.
#[derive(Debug, PartialEq)]
pub struct Blake2sTreeHashFunction;

impl TreeHashFunction<ContractState> for Blake2sTreeHashFunction {
    fn compute_leaf_hash(contract_state: &ContractState) -> HashOutput {
        compute_contract_state_leaf_hash::<Blake2sHashFunction, _>(contract_state)
    }
    fn compute_node_hash(node_data: &NodeData<ContractState, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<Blake2sHashFunction>(node_data)
    }
}

impl TreeHashFunction<IndexLayoutContractState> for Blake2sTreeHashFunction {
    fn compute_leaf_hash(contract_state: &IndexLayoutContractState) -> HashOutput {
        compute_contract_state_leaf_hash::<Blake2sHashFunction, _>(contract_state)
    }
    fn compute_node_hash(node_data: &NodeData<IndexLayoutContractState, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<Blake2sHashFunction>(node_data)
    }
}

impl TreeHashFunction<CompiledClassHash> for Blake2sTreeHashFunction {
    fn compute_leaf_hash(compiled_class_hash: &CompiledClassHash) -> HashOutput {
        compute_compiled_class_leaf_hash::<Blake2sHashFunction, _>(compiled_class_hash)
    }
    fn compute_node_hash(node_data: &NodeData<CompiledClassHash, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<Blake2sHashFunction>(node_data)
    }
}

impl TreeHashFunction<IndexLayoutCompiledClassHash> for Blake2sTreeHashFunction {
    fn compute_leaf_hash(compiled_class_hash: &IndexLayoutCompiledClassHash) -> HashOutput {
        compute_compiled_class_leaf_hash::<Blake2sHashFunction, _>(compiled_class_hash)
    }
    fn compute_node_hash(
        node_data: &NodeData<IndexLayoutCompiledClassHash, HashOutput>,
    ) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<Blake2sHashFunction>(node_data)
    }
}

impl TreeHashFunction<StarknetStorageValue> for Blake2sTreeHashFunction {
    fn compute_leaf_hash(storage_value: &StarknetStorageValue) -> HashOutput {
        HashOutput(storage_value.0)
    }
    fn compute_node_hash(node_data: &NodeData<StarknetStorageValue, HashOutput>) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<Blake2sHashFunction>(node_data)
    }
}

impl TreeHashFunction<IndexLayoutStarknetStorageValue> for Blake2sTreeHashFunction {
    fn compute_leaf_hash(storage_value: &IndexLayoutStarknetStorageValue) -> HashOutput {
        HashOutput(storage_value.0.0)
    }
    fn compute_node_hash(
        node_data: &NodeData<IndexLayoutStarknetStorageValue, HashOutput>,
    ) -> HashOutput {
        Self::compute_node_hash_with_inner_hash_function::<Blake2sHashFunction>(node_data)
    }
}

/// A leaf of a trie of height 251 is identified by 251 bits.
pub(crate) fn low_251_bits(felt: Felt) -> Felt {
    let mut bytes = felt.to_bytes_be();
    bytes[0] &= 0b111;
    Felt::from_bytes_be(&bytes)
}

impl Blake2sTreeHashFunction {
    pub fn storage_leaf_index(key: &StarknetStorageKey) -> NodeIndex {
        NodeIndex::from_leaf_felt(&low_251_bits(Blake2Felt252::hash_single(&key.0)))
    }
}

/// Combined trait for all specific implementations.
pub(crate) trait ForestHashFunction:
    TreeHashFunction<ContractState>
    + TreeHashFunction<CompiledClassHash>
    + TreeHashFunction<StarknetStorageValue>
{
}
impl<T> ForestHashFunction for T where
    T: TreeHashFunction<ContractState>
        + TreeHashFunction<CompiledClassHash>
        + TreeHashFunction<StarknetStorageValue>
{
}
