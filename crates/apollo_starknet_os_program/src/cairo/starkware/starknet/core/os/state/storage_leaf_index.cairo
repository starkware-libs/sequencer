from starkware.cairo.common.alloc import alloc
from starkware.cairo.common.cairo_blake2s.blake2s import blake_with_opcode, encode_felt252s_to_u32s
from starkware.cairo.common.math import assert_le_felt, split_felt, unsigned_div_rem

// A felt below this bound is encoded in 2 words; other felts are encoded in 8 words.
const SMALL_FELT_BOUND = 2 ** 63;
const N_WORDS_OF_BIG_FELT = 8;
const BIG_FELT_MARKER = 2 ** 31;

// Returns the index of the leaf of the given key in a storage trie: the low 251 bits of
// Blake2s(key).
// Guarantees that key < 2**251, and that the hashed encoding of the key is the canonical one.
func storage_key_to_leaf_index{range_check_ptr}(key: felt) -> felt {
    alloc_locals;
    let (local encoded_key: felt*) = alloc();
    tempvar key_ptr: felt* = new (key);
    let encoded_key_len = encode_felt252s_to_u32s(
        packed_values_len=1, packed_values=key_ptr, unpacked_u32s=encoded_key
    );
    local n_words = encoded_key_len;
    if (n_words == N_WORDS_OF_BIG_FELT) {
        // The top word, without the marker, is below 2**27. So the encoded value is below
        // 2**251 < PRIME, which makes it the key itself and not key + k * PRIME.
        assert [range_check_ptr] = encoded_key[0] - BIG_FELT_MARKER + (2 ** 128 - 2 ** 27);
        let range_check_ptr = range_check_ptr + 1;
        // A key below SMALL_FELT_BOUND must be encoded in 2 words.
        assert_le_felt(SMALL_FELT_BOUND, key);
        tempvar range_check_ptr = range_check_ptr;
    } else {
        tempvar range_check_ptr = range_check_ptr;
    }

    let (local blake_output: felt*) = alloc();
    blake_with_opcode(len=n_words, data=encoded_key, out=blake_output);
    let hash = blake_output[7] * 2 ** 224 + blake_output[6] * 2 ** 192 + blake_output[5] * 2 **
        160 + blake_output[4] * 2 ** 128 + blake_output[3] * 2 ** 96 + blake_output[2] * 2 ** 64 +
        blake_output[1] * 2 ** 32 + blake_output[0];

    // Drop bit 251 of the hash (the hash is below PRIME < 2**252).
    let (high, local low) = split_felt(hash);
    let (_, high_low_123_bits) = unsigned_div_rem(value=high, div=2 ** 123);
    return high_low_123_bits * 2 ** 128 + low;
}
