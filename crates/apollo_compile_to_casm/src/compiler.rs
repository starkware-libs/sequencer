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
use cairo_vm::types::instruction::{ApUpdate, Op1Addr};
use cairo_vm::vm::decoding::decoder::decode_instruction;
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
/// The bytecode is decoded linearly from its start; constant data, which the compiler appends
/// after the code, is decoded the same way.
pub(crate) fn validate_compiled_class(
    casm_class: &CasmContractClass,
) -> Result<(), CompilationUtilError> {
    let bytecode = &casm_class.bytecode;
    let mut word_index = 0;
    while let Some(word) = bytecode.get(word_index) {
        let Some(instruction) =
            u128::try_from(&word.value).ok().and_then(|encoded| decode_instruction(encoded).ok())
        else {
            word_index += 1;
            continue;
        };
        if instruction.ap_update == ApUpdate::Add && instruction.op1_addr == Op1Addr::Imm {
            if let Some(immediate) = bytecode.get(word_index + 1) {
                let is_allowed = u128::try_from(&immediate.value)
                    .is_ok_and(|ap_update| ap_update <= u128::from(MAX_AP_UPDATE));
                if !is_allowed {
                    return Err(CompilationUtilError::CompilationError(
                        "The compiled class exceeds a supported limit.".to_owned(),
                    ));
                }
            }
        }
        word_index += instruction.size();
    }
    Ok(())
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
