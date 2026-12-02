use apollo_compilation_utils::errors::CompilationUtilError;
use apollo_sierra_compilation_config::config::AllowedLibfuncsList;
use assert_matches::assert_matches;
use cairo_lang_casm::casm;
use cairo_lang_casm::instructions::Instruction;
use cairo_lang_starknet_classes::allowed_libfuncs::{
    BUILTIN_ALL_LIBFUNCS_LIST,
    BUILTIN_AUDITED_LIBFUNCS_LIST,
};
use cairo_lang_starknet_classes::casm_contract_class::{
    CasmContractClass,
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

fn casm_class_from_instructions(instructions: &[Instruction]) -> CasmContractClass {
    let bytecode = instructions
        .iter()
        .flat_map(|instruction| instruction.assemble().encode())
        .map(|word| BigUintAsHex { value: word.to_biguint().unwrap() })
        .collect();
    CasmContractClass {
        prime: BigUint::default(),
        compiler_version: String::default(),
        bytecode,
        bytecode_segment_lengths: None,
        hints: vec![],
        pythonic_hints: None,
        entry_points_by_type: CasmContractEntryPoints::default(),
    }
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
