use cairo_lang_utils::byte_array::BYTE_ARRAY_MAGIC;
use rstest::rstest;
use starknet_types_core::felt::Felt;

use crate::execution_utils::{format_panic_data, format_panic_data_with_char_limit};
use crate::felt;

/// The panic data of a Cairo `ByteArray` of `n_words` full words.
fn byte_array_panic_data(n_words: usize) -> Vec<Felt> {
    let word = Felt::from_bytes_be_slice(&[b'x'; 31]);
    [vec![felt!(BYTE_ARRAY_MAGIC), Felt::from(n_words)], vec![word; n_words], vec![Felt::ZERO; 2]]
        .concat()
}

#[rstest]
fn format_panic_data_with_char_limit_keeps_prefix(
    #[values(
        vec![],
        vec![Felt::ONE],
        vec![Felt::ONE; 100],
        byte_array_panic_data(10),
        [byte_array_panic_data(10), vec![Felt::ONE]].concat(),
        [felt!(BYTE_ARRAY_MAGIC), Felt::from(u32::MAX)].repeat(10)
    )]
    panic_data: Vec<Felt>,
    #[values(0, 1, 10, 100, 1000)] char_limit: usize,
) {
    let full_formatted_panic_data = format_panic_data(&panic_data);
    let limited_formatted_panic_data = format_panic_data_with_char_limit(&panic_data, char_limit);
    if full_formatted_panic_data.len() <= char_limit {
        assert_eq!(limited_formatted_panic_data, full_formatted_panic_data);
    } else {
        assert!(limited_formatted_panic_data.len() > char_limit);
        assert_eq!(
            limited_formatted_panic_data[..char_limit],
            full_formatted_panic_data[..char_limit]
        );
    }
}
