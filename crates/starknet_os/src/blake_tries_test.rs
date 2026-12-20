use std::collections::HashMap;

use apollo_starknet_os_program::test_programs::BLAKE_TRIES_TEST_BYTES;
use cairo_vm::types::builtin_name::BuiltinName;
use cairo_vm::types::layout_name::LayoutName;
use cairo_vm::types::relocatable::MaybeRelocatable;
use rstest::rstest;
use starknet_committer::block_committer::input::StarknetStorageKey;
use starknet_committer::hash_function::hash::Blake2sTreeHashFunction;
use starknet_patricia::patricia_merkle_tree::types::NodeIndex;
use starknet_types_core::felt::Felt;
use starknet_types_core::hash::{Blake2Felt252, StarkHash};

use crate::test_utils::cairo_runner::{
    initialize_and_run_cairo_0_entry_point,
    Cairo0EntryPointRunnerResult,
    EndpointArg,
    EntryPointRunnerConfig,
    ImplicitArg,
    PointerArg,
    ValueArg,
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

fn cairo_storage_key_to_leaf_index(key: Felt) -> Felt {
    let return_values =
        run_blake_tries_test_function("storage_key_to_leaf_index_test", &[key.into()], &[0.into()]);
    let [EndpointArg::Value(ValueArg::Single(MaybeRelocatable::Int(leaf_index)))] =
        return_values.unwrap()[..]
    else {
        panic!("Expected a single felt.");
    };
    leaf_index
}

#[rstest]
#[case::small_key(Felt::from(7_u8))]
#[case::largest_small_key(Felt::from((1_u64 << 63) - 1))]
#[case::smallest_big_key(Felt::from(1_u64 << 63))]
#[case::big_key(Felt::TWO.pow(200_u8) + Felt::from(7_u8))]
#[case::largest_key(Felt::TWO.pow(251_u8) - Felt::from(257_u16))]
fn test_storage_key_to_leaf_index(#[case] key: Felt) {
    assert_eq!(
        NodeIndex::from_leaf_felt(&cairo_storage_key_to_leaf_index(key)),
        Blake2sTreeHashFunction::storage_leaf_index(&StarknetStorageKey::try_from(key).unwrap())
    );
}

#[rstest]
fn test_storage_key_to_leaf_index_rejects_a_key_of_252_bits(
    #[values(Felt::TWO.pow(251_u8), Felt::MAX)] key: Felt,
) {
    run_blake_tries_test_function("storage_key_to_leaf_index_test", &[key.into()], &[0.into()])
        .unwrap_err();
}

#[rstest]
#[case::no_updates(vec![])]
#[case::updates(vec![7_u8, 1, 200, 3])]
fn test_storage_updates_sorted_by_leaf_index(#[case] keys: Vec<u8>) {
    // The updates are given sorted by key, with values that identify the key.
    let updates: Vec<[Felt; 3]> =
        keys.iter().map(|key| [(*key).into(), (*key + 1).into(), (*key + 2).into()]).collect();
    let mut expected: Vec<(NodeIndex, [Felt; 3])> = updates
        .iter()
        .map(|[key, prev_value, new_value]| {
            let leaf_index = cairo_storage_key_to_leaf_index(*key);
            (NodeIndex::from_leaf_felt(&leaf_index), [leaf_index, *prev_value, *new_value])
        })
        .collect();
    expected.sort();
    let expected: Vec<MaybeRelocatable> =
        expected.into_iter().flat_map(|(_, update)| update).map(Into::into).collect();

    let updates = updates.into_iter().flatten().map(Into::into).collect();
    let args = [keys.len().into(), EndpointArg::Pointer(PointerArg::Array(updates))];
    let expected = [EndpointArg::Pointer(PointerArg::Array(expected))];
    let return_values = run_blake_tries_test_function(
        "storage_updates_sorted_by_leaf_index_test",
        &args,
        &expected,
    );
    assert_eq!(return_values.unwrap(), expected);
}
