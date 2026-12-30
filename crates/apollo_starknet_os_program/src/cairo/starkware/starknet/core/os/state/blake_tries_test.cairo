from starkware.cairo.common.cairo_builtins import HashBuiltin
from starkware.cairo.common.dict_access import DictAccess
from starkware.cairo.common.patricia import patricia_update_constants_new
from starkware.starknet.core.os.state.blake_as_hash import blake_hash2, verify_blake_hash_entries
from starkware.starknet.core.os.state.patricia_with_blake import (
    patricia_update_read_optimized,
    patricia_update_using_update_constants,
)
from starkware.starknet.core.os.state.storage_leaf_index import (
    assert_canonical_key_encoding,
    low_251_bits,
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

func assert_canonical_key_encoding_test{range_check_ptr}(
    key: felt, n_words: felt, encoded_key: felt*
) {
    assert_canonical_key_encoding(key=key, n_words=n_words, encoded_key=encoded_key);
    return ();
}

func low_251_bits_test{range_check_ptr}(value: felt) -> (result: felt) {
    let result = low_251_bits(value=value);
    return (result=result);
}

func storage_updates_sorted_by_leaf_index_test{range_check_ptr}(
    n_updates: felt, updates: DictAccess*
) -> (sorted_updates: DictAccess*) {
    let sorted_updates = storage_updates_sorted_by_leaf_index(n_updates=n_updates, updates=updates);
    return (sorted_updates=sorted_updates);
}

func patricia_update_test{range_check_ptr}(
    is_read_optimized: felt,
    n_updates: felt,
    update_ptr: DictAccess*,
    height: felt,
    prev_root: felt,
    new_root: felt,
) {
    let (patricia_update_constants) = patricia_update_constants_new();
    if (is_read_optimized != 0) {
        return patricia_update_read_optimized(
            patricia_update_constants=patricia_update_constants,
            update_ptr=update_ptr,
            n_updates=n_updates,
            height=height,
            prev_root=prev_root,
            new_root=new_root,
        );
    }
    return patricia_update_using_update_constants(
        patricia_update_constants=patricia_update_constants,
        update_ptr=update_ptr,
        n_updates=n_updates,
        height=height,
        prev_root=prev_root,
        new_root=new_root,
    );
}
