//! Pure-Rust fuel-metered WebAssembly sandbox (`wasmi`, zero C deps, zero host/WASI imports).

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::time::Instant;
use warkam_core::{
    ImplementationStatus, Result, SandboxOutcome, SandboxRequest, SandboxRunner, WarkamError,
};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder, Val, ValType};

pub const MAX_WASM_BYTES: usize = 1024 * 1024;
pub const DEFAULT_WASM_FUEL: u64 = 100_000;
pub const MAX_WASM_FUEL: u64 = 5_000_000;
pub const MAX_WASM_MEMORY_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WasmExecutionResult {
    pub module_sha256: String,
    pub export: String,
    pub results: Vec<Value>,
    pub fuel_limit: u64,
    pub fuel_consumed: u64,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct WasmSandboxRunner;

impl WasmSandboxRunner {
    pub fn new() -> Self {
        Self
    }

    fn compile(module_bytes: &[u8]) -> Result<(Engine, Module)> {
        if module_bytes.is_empty() {
            return Err(WarkamError::Validation("WASM module is empty.".into()));
        }
        if module_bytes.len() > MAX_WASM_BYTES {
            return Err(WarkamError::Validation(format!(
                "WASM module exceeds {MAX_WASM_BYTES} byte sandbox limit."
            )));
        }
        let mut config = Config::default();
        config.consume_fuel(true);
        config.allow_start_fn(false);
        let engine = Engine::new(&config);

        let module = Module::new(&engine, module_bytes)
            .map_err(|e| WarkamError::Validation(format!("Invalid WASM/WAT module: {e}")))?;

        if module.imports().next().is_some() {
            return Err(WarkamError::PolicyViolation(
                "Sandbox modules cannot import host functions, memory, or WASI.".into(),
            ));
        }
        Ok((engine, module))
    }

    /// Read the compiled function signatures without instantiating or executing the module.
    pub fn inspect_module(module_bytes: &[u8]) -> Result<Vec<Value>> {
        let (_, module) = Self::compile(module_bytes)?;
        let mut signatures = Vec::new();
        for export in module.exports() {
            let wasmi::ExternType::Func(ty) = export.ty() else {
                continue;
            };
            if signatures.len() >= 64 || ty.params().len() > 64 || ty.results().len() > 64 {
                return Err(WarkamError::Validation(
                    "Preview supports up to 64 functions, parameters and results.".into(),
                ));
            }
            if export.name().is_empty() || export.name().len() > 128 {
                continue;
            }
            let label = |v: &ValType| format!("{v:?}").to_ascii_lowercase();
            signatures.push(json!({
                "name": export.name(),
                "params": ty.params().iter().map(label).collect::<Vec<_>>(),
                "results": ty.results().iter().map(label).collect::<Vec<_>>(),
            }));
        }
        if signatures.is_empty() {
            return Err(WarkamError::Validation(
                "No runnable function export found.".into(),
            ));
        }
        Ok(signatures)
    }

    /// Executes a `.wasm` binary or `.wat` text module inside an air-gapped, fuel-metered `wasmi` store.
    /// Zero host imports, zero filesystem, zero network, zero WASI syscalls.
    pub fn execute_module(
        &self,
        module_bytes: &[u8],
        export_name: &str,
        args: &[Value],
        fuel_limit: u64,
    ) -> Result<WasmExecutionResult> {
        let export = export_name.trim();
        if export.is_empty() || export.len() > 128 {
            return Err(WarkamError::Validation(
                "Export function name must be 1–128 characters.".into(),
            ));
        }
        let bounded_fuel = if fuel_limit == 0 {
            DEFAULT_WASM_FUEL
        } else {
            fuel_limit.min(MAX_WASM_FUEL)
        };

        let mut hasher = Sha256::new();
        hasher.update(module_bytes);
        let module_sha256 = hex::encode(hasher.finalize());

        let start = Instant::now();
        let (engine, module) = Self::compile(module_bytes)?;

        // Refuse modules requiring host imports; this sandbox exposes zero host/WASI authority.
        let limits = StoreLimitsBuilder::new()
            .memory_size(MAX_WASM_MEMORY_BYTES)
            .instances(1)
            .tables(2)
            .table_elements(1024)
            .build();
        let mut store = Store::new(&engine, limits);
        store.limiter(|state| state);
        store
            .set_fuel(bounded_fuel)
            .map_err(|e| WarkamError::CapabilityFailed(format!("failed to set WASM fuel: {e}")))?;

        let linker = Linker::new(&engine);
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|e| {
                WarkamError::PolicyViolation(format!(
                    "WASM instantiation rejected (no host/WASI imports or start section permitted): {e}"
                ))
            })?;

        let func = instance.get_func(&store, export).ok_or_else(|| {
            WarkamError::Validation(format!("Exported function '{export}' not found."))
        })?;
        let ty = func.ty(&store);
        if ty.params().len() != args.len() {
            return Err(WarkamError::Validation(format!(
                "Export '{export}' expects {} argument(s), got {}.",
                ty.params().len(),
                args.len()
            )));
        }

        let mut wasm_args = Vec::with_capacity(args.len());
        for (val, param_ty) in args.iter().zip(ty.params().iter()) {
            let converted = match param_ty {
                ValType::I32 => {
                    let n = val.as_i64().ok_or_else(|| {
                        WarkamError::Validation("Expected i32 integer argument.".into())
                    })?;
                    let v = i32::try_from(n).map_err(|_| {
                        WarkamError::Validation("Integer argument out of i32 range.".into())
                    })?;
                    Val::I32(v)
                }
                ValType::I64 => {
                    let n = val.as_i64().ok_or_else(|| {
                        WarkamError::Validation("Expected i64 integer argument.".into())
                    })?;
                    Val::I64(n)
                }
                ValType::F32 => {
                    let n = val.as_f64().ok_or_else(|| {
                        WarkamError::Validation("Expected f32 numeric argument.".into())
                    })?;
                    Val::F32((n as f32).into())
                }
                ValType::F64 => {
                    let n = val.as_f64().ok_or_else(|| {
                        WarkamError::Validation("Expected f64 numeric argument.".into())
                    })?;
                    Val::F64(n.into())
                }
                other => {
                    return Err(WarkamError::Validation(format!(
                        "Unsupported WASM parameter type: {other:?}"
                    )));
                }
            };
            wasm_args.push(converted);
        }

        let mut wasm_results = vec![Val::I32(0); ty.results().len()];
        func.call(&mut store, &wasm_args, &mut wasm_results)
            .map_err(|e| {
                WarkamError::CapabilityFailed(format!(
                    "WASM execution trapped or exhausted fuel: {e}"
                ))
            })?;

        let remaining = store.get_fuel().unwrap_or(0);
        let fuel_consumed = bounded_fuel.saturating_sub(remaining);

        let results: Vec<Value> = wasm_results
            .into_iter()
            .map(|v| match v {
                Val::I32(x) => json!(x),
                Val::I64(x) => json!(x),
                Val::F32(x) => json!(f32::from(x)),
                Val::F64(x) => json!(f64::from(x)),
                _ => Value::Null,
            })
            .collect();

        Ok(WasmExecutionResult {
            module_sha256,
            export: export.to_string(),
            results,
            fuel_limit: bounded_fuel,
            fuel_consumed,
            duration_ms: start.elapsed().as_millis() as u64,
        })
    }

    pub fn execute_base64(
        &self,
        module_b64: &str,
        export_name: &str,
        args: &[Value],
        fuel_limit: u64,
    ) -> Result<WasmExecutionResult> {
        let bytes = STANDARD
            .decode(module_b64.trim())
            .map_err(|_| WarkamError::Validation("Invalid base64 WASM module.".into()))?;
        self.execute_module(&bytes, export_name, args, fuel_limit)
    }
}

impl SandboxRunner for WasmSandboxRunner {
    fn runner_id(&self) -> &str {
        "warkam-wasmi-sandbox"
    }

    fn status(&self) -> ImplementationStatus {
        ImplementationStatus::Tested
    }

    fn execute_sandboxed(&self, req: &SandboxRequest) -> Result<SandboxOutcome> {
        let export = req
            .args
            .get("export")
            .and_then(Value::as_str)
            .unwrap_or("main");
        let args = req
            .args
            .get("args")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let fuel_limit = req
            .args
            .get("fuel_limit")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_WASM_FUEL);

        let result = if let Some(b64) = req.args.get("module_base64").and_then(Value::as_str) {
            self.execute_base64(b64, export, &args, fuel_limit)?
        } else if let Some(wat) = req.args.get("wat").and_then(Value::as_str) {
            self.execute_module(wat.as_bytes(), export, &args, fuel_limit)?
        } else {
            return Err(WarkamError::Validation(
                "SandboxRequest args must include 'module_base64' or 'wat'.".into(),
            ));
        };

        Ok(SandboxOutcome {
            runner_id: self.runner_id().to_string(),
            succeeded: true,
            duration_ms: result.duration_ms,
            output: serde_json::to_value(result)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspection_resolves_exports_without_running_them() {
        let wat = br#"(module
            (func $helper (param i32))
            (func $add (param i32 i32) (result i32) local.get 0 local.get 1 i32.add)
            (export "add" (func $add))
            (func (export "trap") unreachable))"#;
        let exports = WasmSandboxRunner::inspect_module(wat).unwrap();
        assert_eq!(exports.len(), 2);
        let add = exports.iter().find(|f| f["name"] == "add").unwrap();
        assert_eq!(add["params"], json!(["i32", "i32"]));
        assert_eq!(add["results"], json!(["i32"]));
        let imported = br#"(module (import "env" "func" (func)))"#;
        assert!(WasmSandboxRunner::inspect_module(imported).is_err());
    }

    #[test]
    fn wasm_runs_add_blocks_imports_and_meters_fuel() {
        let runner = WasmSandboxRunner::new();
        let add_wat = r#"(module (func (export "add") (param i32 i32) (result i32) local.get 0 local.get 1 i32.add))"#;
        let ok = runner
            .execute_module(add_wat.as_bytes(), "add", &[json!(19), json!(23)], 10_000)
            .expect("wasm add");
        assert_eq!(ok.results, vec![json!(42)]);
        assert!(ok.fuel_consumed > 0 && ok.fuel_consumed <= 10_000);

        // Infinite loop MUST trap on fuel exhaustion.
        let loop_wat = r#"(module (func (export "spin") (loop br 0)))"#;
        assert!(runner
            .execute_module(loop_wat.as_bytes(), "spin", &[], 2_000)
            .is_err());

        // Host imports MUST be rejected unconditionally (zero WASI/fs/net).
        let import_wat = r#"(module (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32))))"#;
        assert!(runner
            .execute_module(import_wat.as_bytes(), "main", &[], 10_000)
            .is_err());

        // Start sections MUST be rejected unconditionally (no side effects on load).
        let start_wat = r#"(module (func $init) (start $init) (func (export "main") (result i32) i32.const 1))"#;
        assert!(runner
            .execute_module(start_wat.as_bytes(), "main", &[], 10_000)
            .is_err());
    }
}
