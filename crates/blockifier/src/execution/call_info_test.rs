use std::collections::HashSet;

use starknet_api::block::BlockNumber;
use starknet_api::core::BLOCK_HASH_TABLE_ADDRESS;
use starknet_api::state::StorageKey;
use starknet_api::{contract_address, storage_key};

use super::{CallInfo, StorageAccessTracker};
use crate::execution::entry_point::CallEntryPoint;

#[test]
fn test_visited_storage_entries_include_block_hash_reads() {
    let storage_address = contract_address!(0x100_u16);
    let call_info = CallInfo {
        call: CallEntryPoint { storage_address, ..Default::default() },
        storage_access_tracker: StorageAccessTracker {
            accessed_storage_keys: HashSet::from([storage_key!(7_u8)]),
            accessed_blocks: HashSet::from([BlockNumber(10), BlockNumber(11)]),
            ..Default::default()
        },
        ..Default::default()
    };

    let visited_storage_entries: HashSet<_> = call_info.get_visited_storage_entries().collect();
    assert_eq!(
        visited_storage_entries,
        HashSet::from([
            (storage_address, storage_key!(7_u8)),
            (BLOCK_HASH_TABLE_ADDRESS, StorageKey::from(10_u64)),
            (BLOCK_HASH_TABLE_ADDRESS, StorageKey::from(11_u64)),
        ])
    );
}
