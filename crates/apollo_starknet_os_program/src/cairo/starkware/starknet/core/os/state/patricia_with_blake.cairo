from starkware.cairo.common.alloc import alloc
from starkware.cairo.common.cairo_builtins import HashBuiltin
from starkware.cairo.common.dict_access import DictAccess
from starkware.cairo.common.patricia_utils import PatriciaUpdateConstants
from starkware.starknet.core.os.state.blake_as_hash import verify_blake_hash_entries
from starkware.starknet.core.os.state.patricia_with_hash_entries import (
    patricia_update_read_optimized as patricia_update_read_optimized_with_hash_entries,
)
from starkware.starknet.core.os.state.patricia_with_hash_entries import (
    patricia_update_using_update_constants as patricia_update_using_update_constants_with_hash_entries,
)

// Same as patricia_update_using_update_constants() of patricia.cairo, with Blake2s as the hash.
func patricia_update_using_update_constants{range_check_ptr}(
    patricia_update_constants: PatriciaUpdateConstants*,
    update_ptr: DictAccess*,
    n_updates: felt,
    height: felt,
    prev_root: felt,
    new_root: felt,
) {
    alloc_locals;
    let (local hash_entries: HashBuiltin*) = alloc();
    let hash_ptr = hash_entries;
    with hash_ptr {
        patricia_update_using_update_constants_with_hash_entries(
            patricia_update_constants=patricia_update_constants,
            update_ptr=update_ptr,
            n_updates=n_updates,
            height=height,
            prev_root=prev_root,
            new_root=new_root,
        );
    }
    verify_blake_hash_entries(entry=hash_entries, end=hash_ptr);
    return ();
}

// Same as patricia_update_read_optimized() of patricia.cairo, with Blake2s as the hash.
func patricia_update_read_optimized{range_check_ptr}(
    patricia_update_constants: PatriciaUpdateConstants*,
    update_ptr: DictAccess*,
    n_updates: felt,
    height: felt,
    prev_root: felt,
    new_root: felt,
) {
    alloc_locals;
    let (local hash_entries: HashBuiltin*) = alloc();
    let hash_ptr = hash_entries;
    with hash_ptr {
        patricia_update_read_optimized_with_hash_entries(
            patricia_update_constants=patricia_update_constants,
            update_ptr=update_ptr,
            n_updates=n_updates,
            height=height,
            prev_root=prev_root,
            new_root=new_root,
        );
    }
    verify_blake_hash_entries(entry=hash_entries, end=hash_ptr);
    return ();
}
