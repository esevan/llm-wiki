//! Portable WASM execution. No ambient WASI, OS, environment, network or app
//! IPC. The sole import is a bounded, explicitly granted file capability.
use super::{broker::DirectorySession, Scan, MAX_FRAME};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};
use wasmi::{
    Caller, Config, EnforcedLimits, Engine, Extern, ExternType, Linker, Module, Store, StoreLimits,
    StoreLimitsBuilder, ValType,
};

pub(super) const MAX_MODULE: usize = 1024 * 1024;
const MEMORY_LIMIT: usize = 32 * 1024 * 1024;
const FUEL_LIMIT: u64 = 100_000_000;
const CACHE_SIZE: usize = 8;

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut config = Config::default();
        config
            .consume_fuel(true)
            .wasm_multi_memory(false)
            .enforced_limits(EnforcedLimits::strict());
        Engine::new(&config)
    })
}

fn compile(bytes: &[u8]) -> Result<Module, String> {
    if bytes.len() > MAX_MODULE || !bytes.starts_with(b"\0asm\x01\0\0\0") {
        return Err("invalid_input: expected a WASM v1 module up to 1 MiB".into());
    }
    let m = Module::new(engine(), bytes).map_err(|_| "invalid_input: invalid WASM module")?;
    for import in m.imports() {
        if import.module() != "llm_wiki" || import.name() != "host_call" {
            return Err("invalid_input: undeclared host or WASI import".into());
        }
    }
    if !matches!(m.get_export("memory"), Some(ExternType::Memory(_))) {
        return Err("invalid_input: plugin must export memory".into());
    }
    for (name, params, results) in [
        ("alloc", &[ValType::I32][..], &[ValType::I32][..]),
        (
            "handle",
            &[ValType::I32, ValType::I32][..],
            &[ValType::I64][..],
        ),
    ] {
        match m.get_export(name) {
            Some(ExternType::Func(ty)) if ty.params() == params && ty.results() == results => (),
            _ => return Err(format!("invalid_input: invalid WASM export {name}")),
        }
    }
    Ok(m)
}

pub(super) fn validate(bytes: &[u8]) -> Result<(), String> {
    // Compilation only. Never execute guest initialization during installation.
    compile(bytes).map(|_| ())
}

fn cached_module(hash: &str, bytes: &[u8]) -> Result<Module, String> {
    static CACHE: OnceLock<Mutex<Vec<(String, Module)>>> = OnceLock::new();
    let mut cache = CACHE
        .get_or_init(|| Mutex::new(Vec::new()))
        .lock()
        .map_err(|_| "WASM runtime cache unavailable")?;
    if let Some(i) = cache.iter().position(|(k, _)| k == hash) {
        let item = cache.remove(i);
        let module = item.1.clone();
        cache.push(item);
        return Ok(module);
    }
    let module = compile(bytes)?;
    if cache.len() == CACHE_SIZE {
        cache.remove(0);
    }
    cache.push((hash.to_owned(), module.clone()));
    Ok(module)
}

struct State {
    limits: StoreLimits,
    directory: Option<DirectorySession>,
}
fn host_call(mut caller: Caller<'_, State>, ptr: i32, len: i32, out: i32, cap: i32) -> i32 {
    if ptr < 0 || out < 0 || len < 0 || len > 8192 || cap < 0 || cap as usize > MAX_FRAME {
        return -1;
    }
    let Some(Extern::Memory(memory)) = caller.get_export("memory") else {
        return -1;
    };
    let mut input = vec![0u8; len as usize];
    if memory.read(&caller, ptr as usize, &mut input).is_err() {
        return -1;
    }
    let response = match serde_json::from_slice::<Value>(&input) {
        Ok(value) => caller
            .data_mut()
            .directory
            .as_mut()
            .ok_or("File capability not granted".to_owned())
            .and_then(|d| d.invoke(&value)),
        Err(_) => Err("Invalid capability request".into()),
    };
    let response = match response {
        Ok(value) => value,
        Err(error) => json!({"error":error}),
    };
    let Ok(encoded) = serde_json::to_vec(&response) else {
        return -1;
    };
    if encoded.len() > cap as usize || memory.write(&mut caller, out as usize, &encoded).is_err() {
        return -1;
    }
    encoded.len() as i32
}
#[cfg(test)]
pub(super) fn execute(hash: &str, bytes: &[u8], request: &Value) -> Result<Value, String> {
    execute_scoped(hash, bytes, request, None)
}
pub(super) fn execute_scoped(
    hash: &str,
    bytes: &[u8],
    request: &Value,
    directory: Option<DirectorySession>,
) -> Result<Value, String> {
    let directory_scan = directory.is_some();
    let request = serde_json::to_vec(request).map_err(|_| "Invalid plugin request")?;
    if request.len() > MAX_FRAME {
        return Err("Plugin request exceeds size limit".into());
    }
    let module = cached_module(hash, bytes)?;
    let mut store = Store::new(
        engine(),
        State {
            limits: StoreLimitsBuilder::new()
                .memory_size(MEMORY_LIMIT)
                .table_elements(4096)
                .instances(1)
                .memories(1)
                .tables(1)
                .trap_on_grow_failure(true)
                .build(),
            directory,
        },
    );
    store.limiter(|state| &mut state.limits);
    store
        .set_fuel(FUEL_LIMIT)
        .map_err(|_| "Could not configure WASM execution budget")?;
    // Each call uses a fresh store; no retained guest memory between calls.
    let mut linker = Linker::new(engine());
    linker
        .func_wrap("llm_wiki", "host_call", host_call)
        .map_err(|_| "Host capability unavailable")?;
    let instance = linker
        .instantiate_and_start(&mut store, &module)
        .map_err(|_| "Plugin initialization failed or exceeded execution limits")?;
    let memory = instance
        .get_memory(&store, "memory")
        .ok_or("Missing WASM memory")?;
    let alloc = instance
        .get_typed_func::<i32, i32>(&store, "alloc")
        .map_err(|_| "Invalid alloc export")?;
    let handle = instance
        .get_typed_func::<(i32, i32), i64>(&store, "handle")
        .map_err(|_| "Invalid handle export")?;
    let ptr = alloc
        .call(&mut store, request.len() as i32)
        .map_err(|_| "Plugin allocation failed or exceeded execution limits")?;
    if ptr < 0 {
        return Err("Invalid plugin request pointer".into());
    }
    memory
        .write(&mut store, ptr as usize, &request)
        .map_err(|_| "Invalid plugin request memory range")?;
    let packed = handle
        .call(&mut store, (ptr, request.len() as i32))
        .map_err(|_| "Plugin execution failed or exceeded fuel/memory limits")?
        as u64;
    let ptr = (packed >> 32) as usize;
    let len = (packed & 0xffff_ffff) as usize;
    if len == 0 || len > MAX_FRAME {
        return Err("Plugin response exceeds size limit or is empty".into());
    }
    let mut result = vec![0; len];
    memory
        .read(&store, ptr, &mut result)
        .map_err(|_| "Invalid plugin response memory range")?;
    let mut output: Value =
        serde_json::from_slice(&result).map_err(|_| "Invalid JSON plugin result")?;
    if directory_scan {
        let mut scan: Scan =
            serde_json::from_value(output).map_err(|_| "Invalid filesystem plugin scan")?;
        let directory = store
            .data()
            .directory
            .as_ref()
            .ok_or("File capability unavailable")?;
        let mut seen = std::collections::BTreeSet::new();
        for item in &mut scan.items {
            let canonical = directory
                .receipts
                .get(&item.external_id)
                .ok_or("Unknown filesystem receipt")?;
            if !seen.insert(item.external_id.clone()) {
                return Err("Duplicate filesystem candidate".into());
            }
            // A binary reference avoids serializing megabytes into guest
            // memory. The host can materialize only the exact bytes read
            // by this capability session, never an arbitrary file path.
            if let Some(image) = &mut item.image {
                if let Some(source_id) = image["sourceId"].as_str() {
                    if source_id != item.external_id {
                        return Err("Attachment source ID does not match receipt".into());
                    }
                    let data = directory
                        .assets
                        .get(source_id)
                        .ok_or("Unknown attachment reference")?;
                    let obj = image
                        .as_object_mut()
                        .ok_or("Invalid attachment reference")?;
                    obj.remove("sourceId");
                    obj.insert("data".into(), json!(STANDARD.encode(data)));
                }
            }
            item.receipt = canonical.clone();
            item.label = canonical["relativePath"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
        }
        output = serde_json::to_value(scan).map_err(|_| "Invalid filesystem scan")?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    fn run(wat: &str) -> Result<Value, String> {
        let bytes = wat::parse_str(wat).unwrap();
        execute(
            &format!("{:x}", Sha256::digest(&bytes)),
            &bytes,
            &json!({"method":"scan"}),
        )
    }
    #[test]
    fn valid_guest_and_memory_bounds() {
        let result = run(r#"(module (memory (export "memory") 1)
            (data (i32.const 4096) "{\22items\22:[],\22errors\22:[]}")
            (func (export "alloc") (param i32) (result i32) i32.const 0)
            (func (export "handle") (param i32 i32) (result i64) i64.const 17592186044440))"#)
        .unwrap();
        assert_eq!(result, json!({"items":[],"errors":[]}));
        assert!(run(r#"(module (memory (export "memory") 1)
            (func (export "alloc") (param i32) (result i32) i32.const 65535)
            (func (export "handle") (param i32 i32) (result i64) i64.const 0))"#)
        .is_err());
    }
    #[test]
    fn no_ambient_authority_and_finite_execution() {
        assert!(run(
            r#"(module (import "wasi_snapshot_preview1" "fd_read" (func))
            (memory (export "memory") 1)
            (func (export "alloc") (param i32) (result i32) i32.const 0)
            (func (export "handle") (param i32 i32) (result i64) i64.const 0))"#
        )
        .is_err());
        assert!(run(r#"(module (memory (export "memory") 1)
            (func (export "alloc") (param i32) (result i32) i32.const 0)
            (func (export "handle") (param i32 i32) (result i64) (loop br 0) i64.const 0))"#)
        .is_err());
        assert!(run(r#"(module (memory (export "memory") 513)
            (func (export "alloc") (param i32) (result i32) i32.const 0)
            (func (export "handle") (param i32 i32) (result i64) i64.const 0))"#)
        .is_err());
    }
}
