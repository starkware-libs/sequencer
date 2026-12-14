use cairo_lang_runner::casm_run::format_next_item;
use starknet_types_core::felt::Felt;

#[cfg(test)]
#[path = "execution_utils_test.rs"]
mod execution_utils_test;

pub fn format_panic_data(felts: &[Felt]) -> String {
    format_panic_data_with_char_limit(felts, usize::MAX)
}

/// Like [`format_panic_data`], but stops once the text is longer than `char_limit`.
pub fn format_panic_data_with_char_limit(panic_data: &[Felt], char_limit: usize) -> String {
    let mut remaining_felts = panic_data.iter().copied();
    let mut formatted_items = Vec::new();
    let mut formatted_len = 0;
    while formatted_len <= char_limit {
        let Some(item) = format_next_item(&mut remaining_felts) else { break };
        let formatted_item = item.quote_if_string();
        formatted_len += formatted_item.len() + ", ".len();
        formatted_items.push(formatted_item);
    }
    match &formatted_items[..] {
        [formatted_item] if remaining_felts.len() == 0 => formatted_item.clone(),
        _ => format!("({})", formatted_items.join(", ")),
    }
}
