use apollo_compilation_utils::errors::CompilationUtilError;
use apollo_sierra_compilation_config::config::AllowedLibfuncsList;
use assert_matches::assert_matches;
use cairo_lang_casm::instructions::Instruction;
use cairo_lang_casm::{casm, cell_ref};
use cairo_lang_starknet_classes::allowed_libfuncs::{
    BUILTIN_ALL_LIBFUNCS_LIST,
    BUILTIN_AUDITED_LIBFUNCS_LIST,
};
use cairo_lang_starknet_classes::casm_contract_class::{
    CasmContractClass,
    CasmContractEntryPoint,
    CasmContractEntryPoints,
};
use cairo_lang_utils::bigint::BigUintAsHex;
use num_bigint::BigUint;

use super::{libfunc_list_arg, validate_compiled_class, MAX_AP_UPDATE};
use crate::constants::BUNDLED_ALLOWED_LIBFUNCS_PATH;

#[test]
fn built_in_libfunc_lists_are_selected_by_name() {
    assert_eq!(
        libfunc_list_arg(AllowedLibfuncsList::Audited),
        ("--allowed-libfuncs-list-name", BUILTIN_AUDITED_LIBFUNCS_LIST.to_owned())
    );
    assert_eq!(
        libfunc_list_arg(AllowedLibfuncsList::All),
        ("--allowed-libfuncs-list-name", BUILTIN_ALL_LIBFUNCS_LIST.to_owned())
    );
}

#[test]
fn bundled_libfunc_list_is_selected_by_the_shipped_file() {
    let (flag, path) = libfunc_list_arg(AllowedLibfuncsList::Bundled);

    assert_eq!(flag, "--allowed-libfuncs-list-file");
    assert!(
        path.ends_with(BUNDLED_ALLOWED_LIBFUNCS_PATH),
        "expected a path ending in {BUNDLED_ALLOWED_LIBFUNCS_PATH}, got {path}"
    );
}

/// A class with a single entry point, at offset 0, whose bytecode is the given instructions
/// followed by the given data words.
fn casm_class_from_bytecode(instructions: &[Instruction], data: &[BigUint]) -> CasmContractClass {
    let bytecode = instructions
        .iter()
        .flat_map(|instruction| instruction.assemble().encode())
        .map(|word| word.to_biguint().unwrap())
        .chain(data.iter().cloned())
        .map(|value| BigUintAsHex { value })
        .collect();
    let entry_point =
        CasmContractEntryPoint { selector: BigUint::default(), offset: 0, builtins: vec![] };
    CasmContractClass {
        prime: BigUint::default(),
        compiler_version: String::default(),
        bytecode,
        bytecode_segment_lengths: None,
        hints: vec![],
        pythonic_hints: None,
        entry_points_by_type: CasmContractEntryPoints {
            external: vec![entry_point],
            ..Default::default()
        },
    }
}

fn casm_class_from_instructions(instructions: &[Instruction]) -> CasmContractClass {
    casm_class_from_bytecode(instructions, &[])
}

fn encode_single_instruction(instructions: &[Instruction]) -> BigUint {
    instructions[0].assemble().encode()[0].to_biguint().unwrap()
}

#[test]
fn compiled_class_within_limits_is_accepted() {
    let max_ap_update = u64::from(MAX_AP_UPDATE);
    let casm_class =
        casm_class_from_instructions(&casm! { ap += 1; ap += max_ap_update; ret; }.instructions);

    validate_compiled_class(&casm_class).unwrap();
}

#[test]
fn compiled_class_above_limits_is_rejected() {
    for ap_update in [u64::from(MAX_AP_UPDATE) + 1, u64::MAX] {
        let casm_class =
            casm_class_from_instructions(&casm! { ap += 1; ap += ap_update; ret; }.instructions);

        assert_matches!(
            validate_compiled_class(&casm_class),
            Err(CompilationUtilError::CompilationError(_))
        );
    }
}

#[test]
fn immediate_is_not_decoded_as_an_instruction() {
    // An immediate that encodes an instruction is skipped rather than decoded.
    let instruction_encoding = casm! { ap += 0; }.instructions[0].assemble().encode()[0].clone();
    let casm_class = casm_class_from_instructions(
        &casm! { [ap + 0] = instruction_encoding, ap++; ret; }.instructions,
    );
    let ret_encoding = &casm_class.bytecode[2].value;
    assert!(*ret_encoding > BigUint::from(MAX_AP_UPDATE));

    validate_compiled_class(&casm_class).unwrap();
}

#[test]
fn constant_data_is_not_decoded() {
    // Constant data, laid out after the code as the compiler does (a `ret` and then the values),
    // that encodes an instruction above the limits.
    let ap_update = u64::from(MAX_AP_UPDATE) + 1;
    let constant_data = [
        encode_single_instruction(&casm! { ret; }.instructions),
        encode_single_instruction(&casm! { ap += 0; }.instructions),
        BigUint::from(ap_update),
    ];
    let casm_class = casm_class_from_bytecode(&casm! { ret; }.instructions, &constant_data);

    validate_compiled_class(&casm_class).unwrap();
}

#[test]
fn code_reached_by_a_call_is_checked() {
    let ap_update = u64::from(MAX_AP_UPDATE) + 1;
    // The call at offset 0 leads to the instruction at offset 3, which follows the `ret`.
    let casm_class = casm_class_from_instructions(
        &casm! { call rel 3; ret; ap += ap_update; ret; }.instructions,
    );

    assert_matches!(
        validate_compiled_class(&casm_class),
        Err(CompilationUtilError::CompilationError(_))
    );
}

#[test]
fn code_after_a_jump_table_is_checked() {
    let ap_update = u64::from(MAX_AP_UPDATE) + 1;
    let jump_offset = cell_ref!([ap - 1]);
    // A jump by a computed offset (offset 0), a jump table whose entries lead to the final `ret`
    // (offsets 1 and 3), and code reached only by jumping past the table (offset 5).
    let casm_class = casm_class_from_instructions(
        &casm! {
            jmp rel jump_offset;
            jmp rel 6;
            jmp rel 4;
            ap += ap_update;
            ret;
        }
        .instructions,
    );

    assert_matches!(
        validate_compiled_class(&casm_class),
        Err(CompilationUtilError::CompilationError(_))
    );
}

#[test]
fn absolute_jump_is_rejected() {
    let casm_class = casm_class_from_instructions(&casm! { jmp abs 2; ret; }.instructions);

    assert_matches!(
        validate_compiled_class(&casm_class),
        Err(CompilationUtilError::CompilationError(_))
    );
}

#[test]
fn call_to_the_end_of_the_program_is_accepted() {
    // The runtime places a `ret` at the end of the program (offset 3), followed by data.
    let casm_class = casm_class_from_instructions(&casm! { call rel 3; ret; }.instructions);

    validate_compiled_class(&casm_class).unwrap();
}
