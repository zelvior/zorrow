//! Offline semantic snapshot of an embedded HTML document — no network.
//!
//! Run with: `cargo run -p zorrow-backend-text --example offline_snapshot`

use zorrow_backend_text::observe::build_semantic_snapshot;
use zorrow_dom::parse_html_document;

const HTML: &str = r#"
<!DOCTYPE html>
<html>
<head><title>Zorrow offline example</title></head>
<body>
    <h1>Take less. Enable more.</h1>
    <p>Zorrow observes pages as compact, structured, budgeted facts.</p>
    <a href="/roadmap">Roadmap</a>
    <form action="/join" method="post">
        <label for="email">Email</label>
        <input id="email" name="email" type="email" required>
        <button>Join</button>
    </form>
</body>
</html>
"#;

fn main() {
    let doc = parse_html_document(HTML.as_bytes()).expect("parse HTML");
    let snapshot = build_semantic_snapshot("https://example.test/", &doc, 1, 64 * 1024);
    println!(
        "{}",
        serde_json::to_string_pretty(&snapshot).expect("serialize snapshot")
    );
}
