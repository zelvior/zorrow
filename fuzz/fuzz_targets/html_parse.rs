// Fuzz target for HTML parsing (html5ever via zorrow-dom)
// Run: cargo fuzz run html_parse

#![no_main]
use libfuzzer_sys::fuzz_target;
use zorrow_dom::Document;

fuzz_target!(|data: &[u8]| {
    if data.len() > 1_000_000 {
        return;
    }
    let _ = Document::parse(data);
});