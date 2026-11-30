// Fuzz target for semantic snapshot building (observe.rs builders)
// Run: cargo fuzz run semantic_snapshot

#![no_main]
use libfuzzer_sys::fuzz_target;
use zorrow_backend_text::observe::build_semantic_snapshot;
use zorrow_dom::Document;

fuzz_target!(|data: &[u8]| {
    if data.len() > 1_000_000 {
        return;
    }
    if let Ok(doc) = Document::parse(data) {
        let _ = build_semantic_snapshot(&doc, Default::default());
    }
});