from starkware.cairo.common.cairo_builtins import HashBuiltin
from starkware.cairo.common.dict_access import DictAccess
from starkware.starknet.core.os.state.blake_as_hash import blake_hash2, verify_blake_hash_entries
from starkware.starknet.core.os.state.storage_leaf_index import (
    storage_key_to_leaf_index,
    storage_updates_sorted_by_leaf_index,
)

func blake_hash2_test{range_check_ptr}(x: felt, y: felt) -> (result: felt) {
    return blake_hash2(x=x, y=y);
}

func verify_blake_hash_entries_test{range_check_ptr}(n_entries: felt, entries: HashBuiltin*) {
    verify_blake_hash_entries(entry=entries, end=&entries[n_entries]);
    return ();
}

func storage_key_to_leaf_index_test{range_check_ptr}(key: felt) -> (leaf_index: felt) {
    let leaf_index = storage_key_to_leaf_index(key=key);
    return (leaf_index=leaf_index);
}

func storage_updates_sorted_by_leaf_index_test{range_check_ptr}(
    n_updates: felt, updates: DictAccess*
) -> (sorted_updates: DictAccess*) {
    let sorted_updates = storage_updates_sorted_by_leaf_index(n_updates=n_updates, updates=updates);
    return (sorted_updates=sorted_updates);
}
