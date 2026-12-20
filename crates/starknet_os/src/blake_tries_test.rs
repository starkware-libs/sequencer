use std::collections::HashMap;

use apollo_starknet_os_program::test_programs::BLAKE_TRIES_TEST_BYTES;
use cairo_vm::types::builtin_name::BuiltinName;
use cairo_vm::types::layout_name::LayoutName;
use cairo_vm::types::relocatable::MaybeRelocatable;
use rstest::rstest;
use starknet_api::hash::HashOutput;
use starknet_committer::block_committer::input::StarknetStorageKey;
use starknet_committer::hash_function::hash::Blake2sTreeHashFunction;
use starknet_patricia::patricia_merkle_tree::types::NodeIndex;
use starknet_types_core::felt::Felt;
use starknet_types_core::hash::{Blake2Felt252, Pedersen, StarkHash};

use crate::commitment_infos::CommitmentInfo;
use crate::hint_processor::snos_hint_processor::SnosHintProcessor;
use crate::io::os_input::OsBlockInput;
use crate::test_utils::cairo_runner::{
    initialize_and_run_cairo_0_entry_point,
    initialize_cairo_runner,
    run_cairo_0_entrypoint_with_hint_processor,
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
fn test_verify_blake_hash_entries(#[values(None, Some(0), Some(1))] wrong_entry: Option<usize>) {
    let inputs = [(Felt::from(1_u8), Felt::from(2_u8)), (Felt::MAX, Felt::from(1_u64 << 63))];
    let mut entries: Vec<Felt> =
        inputs.iter().flat_map(|(x, y)| [*x, *y, Blake2Felt252::hash(x, y)]).collect();
    if let Some(wrong_entry) = wrong_entry {
        entries[3 * wrong_entry + 2] += Felt::ONE;
    }
    let entries = PointerArg::Array(entries.into_iter().map(Into::into).collect());
    let args = [inputs.len().into(), EndpointArg::Pointer(entries)];
    let result = run_blake_tries_test_function("verify_blake_hash_entries_test", &args, &[]);
    assert_eq!(result.is_ok(), wrong_entry.is_none());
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
#[case::canonical(Felt::from(1_u64 << 63), [1 << 31, 0, 0, 0, 0, 0, 1 << 31, 0], true)]
#[case::small_key_in_8_words(Felt::from(7_u8), [1 << 31, 0, 0, 0, 0, 0, 0, 7], false)]
#[case::key_of_252_bits(Felt::TWO.pow(251_u8), [(1 << 31) + (1 << 27), 0, 0, 0, 0, 0, 0, 0], false)]
fn test_assert_canonical_key_encoding(
    #[case] key: Felt,
    #[case] words: [u64; 8],
    #[case] is_valid: bool,
) {
    let words = words.map(|word| Felt::from(word).into()).to_vec();
    let args = [key.into(), 8.into(), EndpointArg::Pointer(PointerArg::Array(words))];
    let result = run_blake_tries_test_function("assert_canonical_key_encoding_test", &args, &[]);
    assert_eq!(result.is_ok(), is_valid);
}

#[rstest]
#[case::bit_251_is_not_set(Felt::TWO.pow(251_u8) - Felt::ONE, Felt::TWO.pow(251_u8) - Felt::ONE)]
#[case::only_bit_251(Felt::TWO.pow(251_u8), Felt::ZERO)]
#[case::largest_felt(Felt::MAX, Felt::MAX - Felt::TWO.pow(251_u8))]
fn test_low_251_bits(#[case] value: Felt, #[case] expected: Felt) {
    let return_values =
        run_blake_tries_test_function("low_251_bits_test", &[value.into()], &[0.into()]);
    assert_eq!(return_values.unwrap(), vec![EndpointArg::from(expected)]);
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
    // The values of an update identify its key.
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

#[test]
fn test_storage_updates_sorted_by_leaf_index_rejects_two_updates_of_one_leaf() {
    let updates = [7_u8, 1, 2, 7, 2, 3].map(|felt| Felt::from(felt).into()).to_vec();
    let args = [2.into(), EndpointArg::Pointer(PointerArg::Array(updates))];
    run_blake_tries_test_function("storage_updates_sorted_by_leaf_index_test", &args, &[0.into()])
        .unwrap_err();
}

type HashFunction = fn(&Felt, &Felt) -> Felt;
/// The height, the root before, the root after, the preimages of the nodes, and the update.
type PatriciaUpdateCase = (usize, Felt, Felt, HashMap<HashOutput, Vec<Felt>>, [Felt; 3]);

/// A trie of height 2 that holds one leaf, at index 0. The update adds a leaf at index 3.
fn update_that_splits_an_edge(hash: HashFunction) -> PatriciaUpdateCase {
    let (leaf_0, leaf_3) = (Felt::from(11_u8), Felt::from(33_u8));
    // An edge node is the hash of its bottom node and its path, plus its length.
    let prev_root = hash(&leaf_0, &Felt::ZERO) + Felt::TWO;
    let left = hash(&leaf_0, &Felt::ZERO) + Felt::ONE;
    let right = hash(&leaf_3, &Felt::ONE) + Felt::ONE;
    let new_root = hash(&left, &right);
    let commitment_facts = HashMap::from([
        (HashOutput(prev_root), vec![Felt::TWO, Felt::ZERO, leaf_0]),
        (HashOutput(left), vec![Felt::ONE, Felt::ZERO, leaf_0]),
        (HashOutput(right), vec![Felt::ONE, Felt::ONE, leaf_3]),
        (HashOutput(new_root), vec![left, right]),
    ]);
    (2, prev_root, new_root, commitment_facts, [Felt::THREE, Felt::ZERO, leaf_3])
}

/// A trie of height 1 that holds two leaves. The update changes the leaf at index 0.
fn update_under_a_binary_root(hash: HashFunction) -> PatriciaUpdateCase {
    let (leaf_0, leaf_1, new_leaf_0) = (Felt::from(11_u8), Felt::from(22_u8), Felt::from(33_u8));
    let (prev_root, new_root) = (hash(&leaf_0, &leaf_1), hash(&new_leaf_0, &leaf_1));
    let commitment_facts = HashMap::from([
        (HashOutput(prev_root), vec![leaf_0, leaf_1]),
        (HashOutput(new_root), vec![new_leaf_0, leaf_1]),
    ]);
    (1, prev_root, new_root, commitment_facts, [Felt::ZERO, leaf_0, new_leaf_0])
}

#[rstest]
#[case::blake2s(Blake2Felt252::hash, true)]
#[case::another_hash(Pedersen::hash, false)]
fn test_patricia_update(
    #[case] hash: HashFunction,
    #[case] is_valid: bool,
    #[values(update_that_splits_an_edge, update_under_a_binary_root)]
    update_case: fn(HashFunction) -> PatriciaUpdateCase,
    #[values(false, true)] is_read_optimized: bool,
) {
    let (height, prev_root, new_root, commitment_facts, update) = update_case(hash);
    let os_block_input = OsBlockInput {
        contract_state_commitment_info: CommitmentInfo { commitment_facts, ..Default::default() },
        ..Default::default()
    };

    let runner_config =
        EntryPointRunnerConfig { layout: LayoutName::all_cairo, ..Default::default() };
    let implicit_args = [ImplicitArg::Builtin(BuiltinName::range_check)];
    let (mut cairo_runner, program, entrypoint) = initialize_cairo_runner(
        &runner_config,
        BLAKE_TRIES_TEST_BYTES,
        "patricia_update_test",
        &implicit_args,
        HashMap::new(),
    )
    .unwrap();
    let update = update.map(Into::into).to_vec();
    let result = run_cairo_0_entrypoint_with_hint_processor(
        entrypoint,
        &[
            Felt::from(is_read_optimized).into(),
            1.into(),
            EndpointArg::Pointer(PointerArg::Array(update)),
            height.into(),
            prev_root.into(),
            new_root.into(),
        ],
        &implicit_args,
        &mut cairo_runner,
        &program,
        &runner_config,
        &[],
        &mut SnosHintProcessor::new_for_testing(None, &program, None, &os_block_input).unwrap(),
    );
    assert_eq!(result.is_ok(), is_valid);
}
