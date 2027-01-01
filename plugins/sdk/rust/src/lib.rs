//! Version 1 guest ABI. Guest memory is discarded after each call.
pub use serde_json::{json, Value};
pub mod integration;

/// Export the required ABI around a function taking and returning JSON.
#[macro_export]
macro_rules! plugin {
    ($dispatch:path) => {
        #[no_mangle]
        pub extern "C" fn alloc(len: u32) -> u32 {
            let buf = Box::leak(vec![0u8; len as usize].into_boxed_slice());
            buf.as_mut_ptr() as u32
        }
        #[no_mangle]
        pub extern "C" fn handle(ptr: u32, len: u32) -> u64 {
            // Host writes exactly len bytes into the allocation from alloc.
            let input = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
            let result: $crate::Value = match $crate::serde_json_from_slice(input) {
                Ok(request) => $dispatch(request),
                Err(_) => $crate::json!({"error":"Invalid input"}),
            };
            let output = Box::leak($crate::serde_json_to_vec(&result).unwrap_or_default().into_boxed_slice());
            ((output.as_ptr() as u64) << 32) | output.len() as u64
        }
    };
}
#[doc(hidden)]
pub use serde_json::{from_slice as serde_json_from_slice, to_vec as serde_json_to_vec};

// Restricted host capability API. No ambient filesystem or OS access.
#[link(wasm_import_module = "llm_wiki")]
extern "C" {
    fn host_call(ptr: u32, len: u32, out: u32, cap: u32) -> i32;
}
pub fn capability(request: &Value, capacity: usize) -> Result<Value, String> {
    let input = serde_json::to_vec(request).map_err(|e| e.to_string())?;
    let mut output = vec![0u8; capacity];
    let size = unsafe {
        host_call(
            input.as_ptr() as u32,
            input.len() as u32,
            output.as_mut_ptr() as u32,
            output.len() as u32,
        )
    };
    if size < 0 || size as usize > output.len() {
        return Err("Host capability response too large or invalid".into());
    }
    let result: Value =
        serde_json::from_slice(&output[..size as usize]).map_err(|e| e.to_string())?;
    if let Some(error) = result["error"].as_str() {
        Err(error.into())
    } else {
        Ok(result)
    }
}

pub fn list(relative_path: &str) -> Result<Value, String> {
    capability(&json!({"op":"list","path":relative_path}), 1024 * 1024)
}
pub fn read(relative_path: &str, max_bytes: usize) -> Result<Value, String> {
    capability(
        &json!({"op":"read","path":relative_path,"maxBytes":max_bytes}),
        3 * 1024 * 1024,
    )
}

/// Read a blob into a host-owned reference, without copying it into WASM memory.
pub fn read_ref(relative_path: &str, max_bytes: usize) -> Result<Value, String> {
    capability(
        &json!({"op":"read","path":relative_path,"maxBytes":max_bytes,"referenceOnly":true}),
        4096,
    )
}
