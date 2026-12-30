use std::collections::HashMap;

use apollo_starknet_os_program::test_programs::BLAKE_TRIES_TEST_BYTES;
use cairo_vm::types::builtin_name::BuiltinName;
use cairo_vm::types::layout_name::LayoutName;
use rstest::rstest;
use starknet_types_core::felt::Felt;
use starknet_types_core::hash::{Blake2Felt252, StarkHash};

use crate::test_utils::cairo_runner::{
    initialize_and_run_cairo_0_entry_point,
    Cairo0EntryPointRunnerResult,
    EndpointArg,
    EntryPointRunnerConfig,
    ImplicitArg,
    PointerArg,
};

fn run_blake_tries_test_function(
    function_name: &str,
    explicit_args: &[EndpointArg],
    expected_return_values: &[EndpointArg],
) -> Cairo0EntryPointRunnerResult<Vec<EndpointArg>> {
    let (_, return_values, _) = initialize_and_run_cairo_0_entry_point(
        &EntryPointRunnerConfig { layout: LayoutName::all_cairo, ..Default::default() },
        BLAKE_TRIES_TEST_BYTES,
        function_name,
        explicit_args,
        &[ImplicitArg::Builtin(BuiltinName::range_check)],
        expected_return_values,
        HashMap::new(),
        None,
    )?;
    Ok(return_values)
}

#[rstest]
#[case::small_felts(Felt::from(1_u8), Felt::from(2_u8))]
#[case::a_small_felt_and_a_big_felt(Felt::from((1_u64 << 63) - 1), Felt::from(1_u64 << 63))]
#[case::big_felts(Felt::MAX, Felt::TWO.pow(250_u8))]
fn test_blake_hash2(#[case] x: Felt, #[case] y: Felt) {
    let args = [x.into(), y.into()];
    let return_values = run_blake_tries_test_function("blake_hash2_test", &args, &[0.into()]);
    assert_eq!(return_values.unwrap(), vec![EndpointArg::from(Blake2Felt252::hash(&x, &y))]);
}

#[rstest]
#[case::right_results(Felt::ZERO, true)]
#[case::a_wrong_result(Felt::ONE, false)]
fn test_verify_blake_hash_entries(#[case] error_of_last_result: Felt, #[case] is_valid: bool) {
    let inputs = [(Felt::from(1_u8), Felt::from(2_u8)), (Felt::MAX, Felt::from(1_u64 << 63))];
    let mut entries: Vec<Felt> =
        inputs.iter().flat_map(|(x, y)| [*x, *y, Blake2Felt252::hash(x, y)]).collect();
    *entries.last_mut().unwrap() += error_of_last_result;
    let entries = PointerArg::Array(entries.into_iter().map(Into::into).collect());
    let args = [inputs.len().into(), EndpointArg::Pointer(entries)];
    let result = run_blake_tries_test_function("verify_blake_hash_entries_test", &args, &[]);
    assert_eq!(result.is_ok(), is_valid);
}
