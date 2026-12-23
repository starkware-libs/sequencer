from starkware.cairo.common.cairo_builtins import HashBuiltin
from starkware.starknet.core.os.state.blake_as_hash import blake_hash2, verify_blake_hash_entries

func blake_hash2_test{range_check_ptr}(x: felt, y: felt) -> (result: felt) {
    return blake_hash2(x=x, y=y);
}

func verify_blake_hash_entries_test{range_check_ptr}(n_entries: felt, entries: HashBuiltin*) {
    verify_blake_hash_entries(entry=entries, end=&entries[n_entries]);
    return ();
}
