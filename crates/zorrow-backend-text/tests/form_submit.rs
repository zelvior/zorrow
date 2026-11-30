//! Hermetic tests for the text backend's form submit + diff, against a local
//! HTTP server on an ephemeral 127.0.0.1 port. No external network.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use zorrow_backend_text::TextBackend;
use zorrow_core::RuntimeConfig;
use zorrow_engine_api::{EngineAdapter, SnapshotRequest};
use zorrow_protocol::{Action, Observation, ObservationMode};

const FORM_HTML: &str = r#"<!DOCTYPE html>
<html><head><title>F</title></head>
<body>
<h1>Form page</h1>
<form id="getf" action="/go" method="get">
  <input name="box" type="text">
</form>
<form id="postf" action="/api" method="post">
  <input name="user" type="text">
</form>
</body></html>"#;

#[derive(Clone, Debug)]
struct Recorded {
    method: String,
    path: String,
    body: String,
}

/// Serve `body` for up to `n` connections, recording each request.
fn serve(body: &'static str, n: usize, log: Arc<Mutex<Vec<Recorded>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let addr = listener.local_addr().expect("addr");
    thread::spawn(move || {
        for _ in 0..n {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));

            // Read headers until the blank line.
            let mut head: Vec<u8> = Vec::new();
            loop {
                let mut one = [0u8; 1];
                match stream.read(&mut one) {
                    Ok(1) => {
                        head.push(one[0]);
                        if head.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            let head = String::from_utf8_lossy(&head);
            let content_length = head
                .lines()
                .find_map(|l| {
                    let l = l.to_ascii_lowercase();
                    l.strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse().ok())
                })
                .unwrap_or(0);
            let mut body_buf = vec![0u8; content_length];
            if content_length > 0 {
                let _ = stream.read_exact(&mut body_buf);
            }
            let first = head.lines().next().unwrap_or_default();
            let mut parts = first.split_whitespace();
            let method = parts.next().unwrap_or_default().to_string();
            let path = parts.next().unwrap_or_default().to_string();
            log.lock().unwrap().push(Recorded {
                method,
                path,
                body: String::from_utf8_lossy(&body_buf).to_string(),
            });

            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
    });
    format!("http://{addr}/")
}

fn backend() -> TextBackend {
    TextBackend::new(RuntimeConfig::default()).expect("backend")
}

#[test]
fn get_submit_appends_query_params() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let base = serve(FORM_HTML, 4, Arc::clone(&log));

    let mut be = backend();
    let page = be.open_page(&base).expect("open");
    let req = SnapshotRequest {
        mode: ObservationMode::Semantic,
        ..Default::default()
    };
    be.observe(page, &req).expect("observe");

    // Fill the GET form's box field, then submit the GET form (f1).
    let r = be
        .execute(
            page,
            &Action::Fill {
                ref_id: "f1n1".into(),
                text: "value1".into(),
            },
        )
        .expect("fill");
    assert!(r.ok, "fill: {}", r.detail.unwrap_or_default());
    let r = be
        .execute(
            page,
            &Action::Submit {
                ref_id: "f1".into(),
            },
        )
        .expect("submit");
    assert!(r.ok, "submit: {}", r.detail.unwrap_or_default());
    assert!(
        r.detail.as_deref().unwrap_or_default().contains("GET"),
        "{}",
        r.detail.unwrap_or_default()
    );

    let reqs = log.lock().unwrap().clone();
    assert!(
        reqs.iter()
            .any(|q| q.method == "GET" && q.path == "/go?box=value1"),
        "expected GET /go?box=value1 in {reqs:?}"
    );
}

#[test]
fn post_submit_sends_urlencoded_body() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let base = serve(FORM_HTML, 6, Arc::clone(&log));

    let mut be = backend();
    let page = be.open_page(&base).expect("open");
    let req = SnapshotRequest {
        mode: ObservationMode::Semantic,
        ..Default::default()
    };
    be.observe(page, &req).expect("observe");

    // Fill the POST form's user field, then submit the POST form (f2).
    let r = be
        .execute(
            page,
            &Action::Fill {
                ref_id: "f2n1".into(),
                text: "bob".into(),
            },
        )
        .expect("fill");
    assert!(r.ok, "fill: {}", r.detail.unwrap_or_default());
    let r = be
        .execute(
            page,
            &Action::Submit {
                ref_id: "f2".into(),
            },
        )
        .expect("submit");
    assert!(r.ok, "submit: {}", r.detail.unwrap_or_default());
    assert!(
        r.detail.as_deref().unwrap_or_default().contains("POST"),
        "{}",
        r.detail.unwrap_or_default()
    );

    let reqs = log.lock().unwrap().clone();
    assert!(
        reqs.iter()
            .any(|q| q.method == "POST" && q.path == "/api" && q.body == "user=bob"),
        "expected POST /api user=bob in {reqs:?}"
    );
}

#[test]
fn clear_empties_and_select_stores_value() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let base = serve(FORM_HTML, 6, Arc::clone(&log));

    let mut be = backend();
    let page = be.open_page(&base).expect("open");
    let req = SnapshotRequest {
        mode: ObservationMode::Semantic,
        ..Default::default()
    };
    be.observe(page, &req).expect("observe");

    // Fill then clear the GET form's box -> submitted value should be empty.
    let _ = be
        .execute(
            page,
            &Action::Fill {
                ref_id: "f1n1".into(),
                text: "x".into(),
            },
        )
        .expect("fill");
    let r = be
        .execute(
            page,
            &Action::Clear {
                ref_id: "f1n1".into(),
            },
        )
        .expect("clear");
    assert!(r.ok, "clear: {}", r.detail.unwrap_or_default());
    let _ = be
        .execute(
            page,
            &Action::Submit {
                ref_id: "f1".into(),
            },
        )
        .expect("submit get");

    // Select on the POST form's user field -> submitted body carries the value.
    let r = be
        .execute(
            page,
            &Action::Select {
                ref_id: "f2n1".into(),
                value: "alice".into(),
            },
        )
        .expect("select");
    assert!(r.ok, "select: {}", r.detail.unwrap_or_default());
    let _ = be
        .execute(
            page,
            &Action::Submit {
                ref_id: "f2".into(),
            },
        )
        .expect("submit post");

    let reqs = log.lock().unwrap().clone();
    assert!(
        reqs.iter()
            .any(|q| q.method == "GET" && q.path == "/go?box="),
        "expected cleared GET /go?box= in {reqs:?}"
    );
    assert!(
        reqs.iter()
            .any(|q| q.method == "POST" && q.body == "user=alice"),
        "expected POST user=alice in {reqs:?}"
    );
}

#[test]
fn diff_without_prior_snapshot_uses_empty_baseline() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let base = serve(FORM_HTML, 2, Arc::clone(&log));

    let mut be = backend();
    let page = be.open_page(&base).expect("open");
    // No semantic observe first — diff should fall back to an empty baseline.
    let req = SnapshotRequest {
        mode: ObservationMode::Diff,
        ..Default::default()
    };
    let obs = be.observe(page, &req).expect("diff without prior snapshot");
    if let Observation::Diff(d) = obs {
        assert!(d.added > 0, "expected added items, got {d:?}");
    } else {
        panic!("expected Diff observation");
    }
}
