#![forbid(unsafe_code)]
//! Strict pre-instantiation import validator enforcing the two-channel sandbox wall:
//! only the 46 `wasi_snapshot_preview1` functions and the single host door function are permitted.

use crate::error::CoreError;
use wasiverse_wasi_p1::ALL_WASI_P1_FUNCTIONS;
use wasmtime::{ExternType, Module, ValType};

/// Canonical host door module and function names.
pub const HOST_DOOR_MODULE: &str = "wasiverse_host";
pub const LEGACY_HOST_DOOR_MODULE: &str = "host";
pub const HOST_DOOR_FUNC: &str = "call";

/// Validate every import declared by `module` before linking or instantiating.
///
/// Rejects every non-function import (memories, tables, globals, tags) and every function import
/// outside the 46 WASI preview1 functions and the single host door (`wasiverse_host::call` or
/// legacy alias `host::call` with signature `(i32, i32, i32, i32) -> i32`).
pub fn validate_imports(module: &Module, allow_host_door: bool) -> Result<(), CoreError> {
    for import in module.imports() {
        let mod_name = import.module();
        let name = import.name();
        let ty = import.ty();

        let func_ty = match ty {
            ExternType::Func(f) => f,
            ExternType::Global(_) => {
                return Err(CoreError::DisallowedImport {
                    module: mod_name.to_string(),
                    name: name.to_string(),
                    reason: "global imports are forbidden".to_string(),
                });
            }
            ExternType::Table(_) => {
                return Err(CoreError::DisallowedImport {
                    module: mod_name.to_string(),
                    name: name.to_string(),
                    reason: "table imports are forbidden".to_string(),
                });
            }
            ExternType::Memory(_) => {
                return Err(CoreError::DisallowedImport {
                    module: mod_name.to_string(),
                    name: name.to_string(),
                    reason: "memory imports are forbidden".to_string(),
                });
            }
            ExternType::Tag(_) => {
                return Err(CoreError::DisallowedImport {
                    module: mod_name.to_string(),
                    name: name.to_string(),
                    reason: "exception tag imports are forbidden".to_string(),
                });
            }
        };

        if mod_name == "wasi_snapshot_preview1" {
            if !ALL_WASI_P1_FUNCTIONS.contains(&name) {
                return Err(CoreError::DisallowedImport {
                    module: mod_name.to_string(),
                    name: name.to_string(),
                    reason: "not a recognized WASI preview1 function".to_string(),
                });
            }
            continue;
        }

        if (mod_name == HOST_DOOR_MODULE || mod_name == LEGACY_HOST_DOOR_MODULE)
            && name == HOST_DOOR_FUNC
        {
            if !allow_host_door {
                return Err(CoreError::DisallowedImport {
                    module: mod_name.to_string(),
                    name: name.to_string(),
                    reason: "host door import is not enabled for this run".to_string(),
                });
            }
            let params_ok =
                func_ty.params().len() == 4 && func_ty.params().all(|p| matches!(p, ValType::I32));
            let results_ok = func_ty.results().len() == 1
                && func_ty.results().all(|r| matches!(r, ValType::I32));
            if !params_ok || !results_ok {
                return Err(CoreError::DisallowedImport {
                    module: mod_name.to_string(),
                    name: name.to_string(),
                    reason: "host door signature must be (i32, i32, i32, i32) -> i32".to_string(),
                });
            }
            continue;
        }

        return Err(CoreError::DisallowedImport {
            module: mod_name.to_string(),
            name: name.to_string(),
            reason: "only wasi_snapshot_preview1 and the host door may be imported".to_string(),
        });
    }
    Ok(())
}
