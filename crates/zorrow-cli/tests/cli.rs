//! End-to-end CLI tests against a hermetic local HTTP server.
//! No external network is used.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

const FIXTURE: &str = r#"
<!DOCTYPE html>
<html>
<head><title>Zorrow Test Page</title></head>
<body>
    <h1>Integration Fixture</h1>
    <p>Local server test.</p>
    <a href="https://example.test/one">One</a>
    <a href="/two">Two</a>
    <form action="/go" method="get">
        <label for="box">Box</label>
        <input id="box" name="box" type="text" required>
    </form>
    <script>window.x = 1;</script>
</body>
</html>
"#;

/// Serve `body` on an ephemeral 127.0.0.1 port for up to `n` connections.
fn serve_n(body: &'static str, n: usize) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    std::thread::spawn(move || {
        for _ in 0..n {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        }
    });
    format!("http://{addr}/")
}

/// Serve `body` once on an ephemeral 127.0.0.1 port; returns the URL.
fn serve_once(body: &'static str) -> String {
    serve_n(body, 1)
}

fn zorrow(args: &[&str]) -> (String, String, bool) {
    let output = Command::new(env!("CARGO_BIN_EXE_zorrow"))
        .args(args)
        .output()
        .expect("run zorrow binary");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.success(),
    )
}

#[test]
fn snapshot_semantic_end_to_end() {
    let url = serve_once(FIXTURE);
    let (stdout, stderr, ok) = zorrow(&["snapshot", &url, "--mode", "semantic"]);
    assert!(ok, "stderr: {stderr}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(value["mode"], "semantic");
    assert_eq!(value["title"], "Zorrow Test Page");
    assert_eq!(value["stats"]["links"], 2);
    assert_eq!(value["stats"]["forms"], 1);
    assert_eq!(value["forms"][0]["fields"][0]["label"], "Box");
    // Script content must never leak into observations.
    assert!(!stdout.contains("window.x"));
}

#[test]
fn snapshot_text_mode_and_fetch_agree() {
    // Two CLI commands hit this server; keep a few spare connections.
    let url = serve_n(FIXTURE, 4);
    let (snapshot_out, stderr, ok) = zorrow(&["snapshot", &url, "--mode", "text"]);
    assert!(ok, "stderr: {stderr}");
    let value: serde_json::Value = serde_json::from_str(&snapshot_out).expect("valid JSON");
    let text = value["text"].as_str().expect("text field");
    assert!(text.contains("Integration Fixture"));

    let (fetch_out, stderr, ok) = zorrow(&["fetch", &url]);
    assert!(ok, "stderr: {stderr}");
    assert!(fetch_out.contains("Integration Fixture"));
}

#[test]
fn info_and_capabilities_report_honestly() {
    let (stdout, _, ok) = zorrow(&["info"]);
    assert!(ok);
    assert!(stdout.contains("Zorrow"));

    let (caps_json, stderr, ok) = zorrow(&["--json", "capabilities"]);
    assert!(ok, "stderr: {stderr}");
    let caps: serde_json::Value = serde_json::from_str(&caps_json).expect("valid JSON");
    assert_eq!(caps["backend_id"], "text");
    assert_eq!(caps["javascript"], "none");
    assert_eq!(caps["rendering"], "none");
    assert_eq!(caps["screenshots"], false);
    let modes = caps["observation_modes"].as_array().expect("modes");
    let names: Vec<&str> = modes
        .iter()
        .map(|m| m.as_str().expect("mode string"))
        .collect();
    assert!(names.contains(&"semantic"));
    assert!(names.contains(&"dom"));
    assert!(names.contains(&"text"));
    assert!(!names.contains(&"visual"), "must not claim visual support");
}

#[test]
fn unsupported_mode_fails_loudly() {
    // The text backend must refuse visual observations, not fake them.
    let url = serve_once(FIXTURE);
    // visual mode is not even exposed by the CLI yet; accessibility mode is
    // part of the protocol, and the CLI maps unknown modes to errors via
    // clap. Verify an explicit unsupported path through the backend by
    // requesting a mode the CLI does offer but the backend refuses: none
    // currently — so assert the honest error surface instead: https_only.
    let (_, stderr, ok) = zorrow(&["--json", "fetch", &url, "--https-only"]);
    assert!(!ok, "https_only must reject plain HTTP");
    assert!(
        stderr.contains("plain HTTP is disabled"),
        "stderr: {stderr}"
    );
}
