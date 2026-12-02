use std::collections::HashSet;
use std::path::PathBuf;

use apollo_compilation_utils::build_utils::verify_compiler_binary;
use apollo_compilation_utils::compiler_utils::compile_with_args;
use apollo_compilation_utils::errors::CompilationUtilError;
use apollo_compilation_utils::paths::binary_path;
use apollo_compilation_utils::resource_limits::ResourceLimits;
use apollo_infra_utils::cairo_compiler_version::CAIRO1_COMPILER_VERSION;
use apollo_infra_utils::path::resolve_project_relative_path;
use apollo_sierra_compilation_config::config::{AllowedLibfuncsList, SierraCompilationConfig};
use cairo_lang_starknet_classes::allowed_libfuncs::{
    BUILTIN_ALL_LIBFUNCS_LIST,
    BUILTIN_AUDITED_LIBFUNCS_LIST,
};
use cairo_lang_starknet_classes::casm_contract_class::CasmContractClass;
use cairo_lang_starknet_classes::contract_class::ContractClass;
use cairo_vm::types::instruction::{ApUpdate, Op1Addr, Opcode, PcUpdate};
use cairo_vm::vm::decoding::decoder::decode_instruction;
use num_bigint::BigUint;
use starknet_types_core::felt::Felt;
use tracing::info;

use crate::constants::{BUNDLED_ALLOWED_LIBFUNCS_PATH, CAIRO_LANG_BINARY_NAME};

#[cfg(test)]
#[path = "compiler_test.rs"]
mod compiler_test;

/// The largest `ap` update allowed in the code of a compiled class.
pub(crate) const MAX_AP_UPDATE: u32 = 1 << 27;

#[derive(Clone)]
pub struct SierraToCasmCompiler {
    pub config: SierraCompilationConfig,
    path_to_binary: PathBuf,
    /// The libfunc list flag and value, resolved once so that a missing bundled list fails at
    /// startup rather than on every compilation.
    libfunc_list_arg: (&'static str, String),
}

impl SierraToCasmCompiler {
    pub fn new(config: SierraCompilationConfig) -> Self {
        let path_to_binary = binary_path(CAIRO_LANG_BINARY_NAME, CAIRO1_COMPILER_VERSION);
        verify_compiler_binary(&path_to_binary, CAIRO1_COMPILER_VERSION);
        info!("Using Sierra compiler binary at: {:?}", path_to_binary);
        let libfunc_list_arg = libfunc_list_arg(config.allowed_libfuncs_list);
        Self { config, path_to_binary, libfunc_list_arg }
    }

    pub fn compile(
        &self,
        contract_class: ContractClass,
    ) -> Result<CasmContractClass, CompilationUtilError> {
        let compiler_binary_path = &self.path_to_binary;
        let (libfunc_flag, libfunc_value) = &self.libfunc_list_arg;
        let additional_args = &[
            "--add-pythonic-hints",
            "--max-bytecode-size",
            &self.config.max_bytecode_size.to_string(),
            libfunc_flag,
            libfunc_value,
        ];
        let resource_limits = ResourceLimits::new(
            Some(self.config.max_cpu_time),
            None,
            Some(self.config.max_memory_usage),
        );

        let stdout = compile_with_args(
            compiler_binary_path,
            contract_class,
            additional_args,
            resource_limits,
        )?;
        let casm_class = serde_json::from_slice::<CasmContractClass>(&stdout)?;
        // TODO(Yoni): revisit this check after the next compiler upgrade.
        validate_compiled_class(&casm_class)?;
        Ok(casm_class)
    }
}

/// Sanity-checks the code of a compiled class.
///
/// Only the code reachable from the entry points is decoded, following its control flow. The
/// compiler appends constant data after the code, which the code reaches only as data (through a
/// `call` to the `ret` that precedes it), so constant data is never decoded as code; the same
/// holds for the data the runtime places after the program.
pub(crate) fn validate_compiled_class(
    casm_class: &CasmContractClass,
) -> Result<(), CompilationUtilError> {
    let bytecode = &casm_class.bytecode;
    let entry_points = &casm_class.entry_points_by_type;
    let mut pending_locations: Vec<CodeLocation> = entry_points
        .external
        .iter()
        .chain(&entry_points.l1_handler)
        .chain(&entry_points.constructor)
        .map(|entry_point| CodeLocation { offset: entry_point.offset, may_be_jump_table: false })
        .collect();
    let mut visited_locations = HashSet::new();

    while let Some(location) = pending_locations.pop() {
        if !visited_locations.insert(location) {
            continue;
        }
        let offset = location.offset;
        // The end of the program, where the runtime places a `ret` followed by data (e.g., the
        // builtin costs), reached through a `call`.
        if offset == bytecode.len() {
            continue;
        }
        let instruction = bytecode
            .get(offset)
            .and_then(|word| u128::try_from(&word.value).ok())
            .and_then(|encoded| decode_instruction(encoded).ok())
            .ok_or_else(sanity_check_error)?;
        let immediate = match instruction.op1_addr {
            Op1Addr::Imm => Some(&bytecode.get(offset + 1).ok_or_else(sanity_check_error)?.value),
            _ => None,
        };

        if instruction.ap_update == ApUpdate::Add {
            let is_allowed = immediate
                .and_then(|ap_update| u128::try_from(ap_update).ok())
                .is_some_and(|ap_update| ap_update <= u128::from(MAX_AP_UPDATE));
            if !is_allowed {
                return Err(sanity_check_error());
            }
        }

        if instruction.opcode == Opcode::Ret {
            continue;
        }
        let next_location =
            CodeLocation { offset: offset + instruction.size(), may_be_jump_table: false };
        match instruction.pc_update {
            PcUpdate::Regular => pending_locations.push(next_location),
            PcUpdate::Jnz => {
                pending_locations.push(next_location);
                pending_locations.push(jump_target(offset, immediate)?);
            }
            PcUpdate::JumpRel if immediate.is_some() => {
                pending_locations.push(jump_target(offset, immediate)?);
                if instruction.opcode == Opcode::Call {
                    pending_locations.push(next_location);
                } else if location.may_be_jump_table {
                    // The next jump table entry, or the code right after the jump table.
                    pending_locations
                        .push(CodeLocation { may_be_jump_table: true, ..next_location });
                }
            }
            // A jump by a computed offset into the jump table that follows it (e.g., an enum
            // match).
            PcUpdate::JumpRel if instruction.opcode == Opcode::NOp => {
                pending_locations.push(CodeLocation { may_be_jump_table: true, ..next_location });
            }
            // The compiler emits no other control flow.
            PcUpdate::JumpRel | PcUpdate::Jump => return Err(sanity_check_error()),
        }
    }
    Ok(())
}

/// A location in the code of a compiled class, to decode.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct CodeLocation {
    /// The offset of the instruction in the bytecode.
    offset: usize,
    /// Whether the instruction may be a jump table entry, which follows a jump by a computed
    /// offset; the next instruction then may be the next entry, or the code after the table.
    may_be_jump_table: bool,
}

/// The location a relative jump at `offset` by `jump_offset` (a field element) leads to.
fn jump_target(
    offset: usize,
    jump_offset: Option<&BigUint>,
) -> Result<CodeLocation, CompilationUtilError> {
    let jump_offset = jump_offset.ok_or_else(sanity_check_error)?;
    let target_offset = usize::try_from(Felt::from(offset) + Felt::from(jump_offset))
        .map_err(|_| sanity_check_error())?;
    Ok(CodeLocation { offset: target_offset, may_be_jump_table: false })
}

fn sanity_check_error() -> CompilationUtilError {
    CompilationUtilError::CompilationError("The compiled class failed a sanity check.".to_owned())
}

/// The compiler flag and value selecting the configured libfunc list.
///
/// Panics if the bundled list is missing, so an image that failed to ship it fails at startup.
pub(crate) fn libfunc_list_arg(
    allowed_libfuncs_list: AllowedLibfuncsList,
) -> (&'static str, String) {
    match allowed_libfuncs_list {
        AllowedLibfuncsList::Audited => {
            ("--allowed-libfuncs-list-name", BUILTIN_AUDITED_LIBFUNCS_LIST.to_owned())
        }
        AllowedLibfuncsList::All => {
            ("--allowed-libfuncs-list-name", BUILTIN_ALL_LIBFUNCS_LIST.to_owned())
        }
        AllowedLibfuncsList::Bundled => (
            "--allowed-libfuncs-list-file",
            resolve_project_relative_path(BUNDLED_ALLOWED_LIBFUNCS_PATH)
                .unwrap_or_else(|error| {
                    panic!("Failed to resolve {BUNDLED_ALLOWED_LIBFUNCS_PATH}: {error}")
                })
                .to_string_lossy()
                .into_owned(),
        ),
    }
}
