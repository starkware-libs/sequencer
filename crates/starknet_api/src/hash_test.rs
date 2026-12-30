use starknet_types_core::felt::Felt;
use starknet_types_core::hash::{Blake2Felt252, Poseidon, StarkHash};

use crate::core::{GlobalRoot, GlobalStateVersion};
use crate::hash::{HashOutput, StateRoots};

#[test]
fn test_global_root_of_version() {
    let (contracts_root, classes_root) = (Felt::from(0x77_u8), Felt::from(0x99_u8));
    let state_roots = StateRoots {
        contracts_trie_root_hash: HashOutput(contracts_root),
        classes_trie_root_hash: HashOutput(classes_root),
    };
    assert_eq!(
        state_roots.global_root_of_version(GlobalStateVersion::V0).0,
        Poseidon::hash_array(&[
            Felt::from_bytes_be_slice(b"STARKNET_STATE_V0"),
            contracts_root,
            classes_root
        ])
    );
    let global_root_v1 = state_roots.global_root_of_version(GlobalStateVersion::V1).0;
    assert_eq!(
        global_root_v1,
        Blake2Felt252::hash_array(&[
            Felt::from_bytes_be_slice(b"STARKNET_STATE_V1"),
            contracts_root,
            classes_root
        ])
    );
    // The expected root comes from an independent implementation.
    assert_eq!(
        global_root_v1,
        Felt::from_hex_unchecked(
            "0x76a71caf0a22ac05cb2b24cf08f5aad39ab7b526b101bf387afe2c8ce23f712"
        )
    );
    assert_eq!(
        StateRoots::EMPTY.global_root_of_version(GlobalStateVersion::V1),
        GlobalRoot::ROOT_OF_EMPTY_STATE
    );
}
