from starkware.cairo.common.cairo_blake2s.blake2s import encode_felt252_data_and_calc_blake_hash
from starkware.cairo.common.cairo_builtins import HashBuiltin

// Returns Blake2s(x, y) as a felt.
func blake_hash2{range_check_ptr}(x: felt, y: felt) -> (result: felt) {
    tempvar data: felt* = new (x, y);
    let (hash) = encode_felt252_data_and_calc_blake_hash(data_len=2, data=data);
    return (result=hash);
}

// Asserts that result = Blake2s(x, y) in every entry of [entry, end).
func verify_blake_hash_entries{range_check_ptr}(entry: HashBuiltin*, end: HashBuiltin*) {
    if (entry == end) {
        return ();
    }
    let (hash) = encode_felt252_data_and_calc_blake_hash(data_len=2, data=cast(entry, felt*));
    assert entry.result = hash;
    return verify_blake_hash_entries(entry=&entry[1], end=end);
}
