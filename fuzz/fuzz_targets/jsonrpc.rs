// Fuzz target for JSON-RPC request parsing
// Run: cargo fuzz run jsonrpc

#![no_main]
use libfuzzer_sys::fuzz_target;
use zorrow_protocol::JsonRpcRequest;

fuzz_target!(|data: &[u8]| {
    if data.len() > 10_000 {
        return;
    }
    let _ = serde_json::from_slice::<JsonRpcRequest>(data);
});