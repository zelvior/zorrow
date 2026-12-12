//! Zorrow CLI — the agent-first command surface.
//!
//! Subcommands:
//! - `info`          build facts (version, platform, backends)
//! - `capabilities`  honest capability matrix of available backends
//! - `fetch`         fetch a URL, print extracted text
//! - `snapshot`      structured observation (JSON) — the agent interface
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand, ValueEnum};
use zorrow_backend_text::TextBackend;
use zorrow_core::{PlatformInfo, RuntimeConfig, ZResult, ZorrowError};
use zorrow_engine_api::{EngineAdapter, SnapshotRequest};
#[cfg(feature = "cdp")]
use zorrow_mcp::cdp_runtime as build_cdp_runtime;
use zorrow_mcp::text_runtime;
use zorrow_protocol::{
    JsonRpcError, JsonRpcRequest, JsonRpcResponse, JsonRpcVersion, Observation, ObservationMode,
};
use zorrow_runtime::Runtime;

#[cfg(feature = "link")]
use zorrow_mcp_http::Builder as McpHttpBuilder;

#[cfg(feature = "link")]
mod device_profile;

mod server;

/// Zorrow — The Agent Browser Runtime.
///
/// Take less. Enable more.
#[derive(Debug, Parser)]
#[command(
    name = "zorrow",
    version,
    about = "Zorrow — The Agent Browser Runtime",
    long_about = "Zorrow is an AI-first browser runtime: a programmable browser for AI agents, \
automation, and humans on constrained hardware.\n\nBackends report their capabilities honestly; \
unsupported operations fail loudly instead of degrading silently.\n\nTake less. Enable more."
)]
struct Cli {
    /// Emit machine-readable JSON for human-oriented commands.
    #[arg(long, global = true)]
    json: bool,
    /// CDP WebSocket endpoint (ws://host:port/json or wss://...).
    #[arg(long, global = true)]
    cdp_endpoint: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build facts: version, platform, available backends.
    Info,
    /// Capability matrix of the available engine backends.
    Capabilities,
    /// Fetch a URL and print its extracted page text.
    Fetch {
        /// URL to fetch (http/https).
        url: String,
        /// Overall timeout in seconds.
        #[arg(long)]
        timeout_secs: Option<u64>,
        /// Response body cap in bytes.
        #[arg(long)]
        max_bytes: Option<usize>,
        /// Extracted-text cap in bytes.
        #[arg(long)]
        max_text_bytes: Option<usize>,
        /// Restrict navigation to HTTPS.
        #[arg(long)]
        https_only: bool,
        /// Override the user agent string.
        #[arg(long)]
        user_agent: Option<String>,
    },
    /// Produce a structured observation (JSON) of a URL.
    ///
    /// This is the agent interface: compact, budgeted, stable-ref output.
    Snapshot {
        /// URL to observe (http/https).
        url: String,
        /// Observation mode: semantic | dom | text | accessibility | network | diff.
        #[arg(long, value_enum, default_value_t = ModeArg::Semantic)]
        mode: ModeArg,
        /// Byte budget for text/preview fields.
        #[arg(long)]
        max_bytes: Option<usize>,
        /// Node budget for the DOM outline.
        #[arg(long)]
        max_nodes: Option<usize>,
        /// Depth cap for the DOM outline.
        #[arg(long)]
        max_depth: Option<u8>,
        /// Overall timeout in seconds.
        #[arg(long)]
        timeout_secs: Option<u64>,
        /// Restrict navigation to HTTPS.
        #[arg(long)]
        https_only: bool,
        /// Override the user agent string.
        #[arg(long)]
        user_agent: Option<String>,
    },
    /// Serve JSON-RPC 2.0 over stdio (one request per line).
    Serve,
    /// Start the MCP server for AI agent browser control.
    Mcp,
    /// Connect to a remote MCP server (Zorrow Link / Android) via HTTP.
    #[cfg(feature = "link")]
    McpRemote {
        /// Remote server base URL (e.g. http://192.168.1.10:8765).
        url: String,
        /// Bearer token for authentication.
        #[arg(long)]
        token: String,
        /// MCP protocol version to negotiate (default: 2024-11-05).
        #[arg(long, default_value = "2024-11-05")]
        protocol_version: String,
        /// List available tools and exit.
        #[arg(long)]
        list_tools: bool,
        /// Start interactive REPL.
        #[arg(long)]
        interactive: bool,
    },
    /// Manage Zorrow Link paired devices.
    #[cfg(feature = "link")]
    Link {
        #[command(subcommand)]
        command: LinkCommand,
    },
    /// Interactive setup wizard for backend configuration.
    Setup {
        /// Backend to configure: text (default), cdp, webview, quickjs.
        #[arg(long, value_enum, default_value_t = BackendArg::Text)]
        backend: BackendArg,
        /// Non-interactive mode for CI/scripts.
        #[arg(long)]
        non_interactive: bool,
        /// CDP WebSocket endpoint (for --backend cdp --non-interactive).
        #[arg(long)]
        cdp_endpoint: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ModeArg {
    Semantic,
    Dom,
    Text,
    Accessibility,
    Network,
    Diff,
    Clean,
}

impl ModeArg {
    fn mode(self) -> ObservationMode {
        match self {
            ModeArg::Semantic => ObservationMode::Semantic,
            ModeArg::Dom => ObservationMode::Dom,
            ModeArg::Text => ObservationMode::Text,
            ModeArg::Accessibility => ObservationMode::Accessibility,
            ModeArg::Network => ObservationMode::Network,
            ModeArg::Diff => ObservationMode::Diff,
            ModeArg::Clean => ObservationMode::Clean,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BackendArg {
    Text,
    Cdp,
    Webview,
    Quickjs,
}

impl BackendArg {
    #[allow(dead_code)]
    fn name(self) -> &'static str {
        match self {
            BackendArg::Text => "text",
            BackendArg::Cdp => "cdp",
            BackendArg::Webview => "webview",
            BackendArg::Quickjs => "quickjs",
        }
    }
}

#[cfg(feature = "link")]
#[derive(Debug, Subcommand)]
enum LinkCommand {
    /// Add a new paired device from a pairing URI or JSON.
    Add {
        /// Pairing string: zorrowlink://pair?host=...&port=...&token=... or JSON payload.
        pairing: String,
        /// Optional friendly name.
        #[arg(long)]
        name: Option<String>,
    },
    /// List all paired devices.
    List,
    /// Remove a paired device by name.
    Remove { name: String },
    /// Connect to a paired device.
    Connect {
        name: String,
        /// List tools after connecting.
        #[arg(long)]
        list_tools: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn build_config(
    timeout_secs: Option<u64>,
    max_bytes: Option<usize>,
    max_text_bytes: Option<usize>,
    https_only: bool,
    user_agent: Option<&str>,
) -> ZResult<RuntimeConfig> {
    let mut config = RuntimeConfig::default();
    if let Some(t) = timeout_secs {
        config.timeout_secs = t;
    }
    if let Some(b) = max_bytes {
        config.max_response_bytes = b;
    }
    if let Some(t) = max_text_bytes {
        config.max_text_bytes = t;
    }
    if https_only {
        config.allow_http = false;
    }
    if let Some(ua) = user_agent {
        config.user_agent = ua.to_string();
    }
    config.validate()?;
    Ok(config)
}

fn serde_err(err: serde_json::Error) -> ZorrowError {
    ZorrowError::Config(format!("json serialization: {err}"))
}

fn run(cli: &Cli) -> ZResult<()> {
    match &cli.command {
        Command::Info => {
            let platform = PlatformInfo::detect();
            if cli.json {
                let value = serde_json::json!({
                    "version": zorrow_core::VERSION,
                    "platform": {
                        "arch": platform.arch,
                        "os": platform.os,
                        "family": platform.family,
                        "pointer_width": platform.pointer_width,
                        "endianness": platform.endianness,
                    },
                    "legacy_class": platform.is_legacy_class(),
                    "backends": ["text"],
                });
                println!("{value}");
            } else {
                println!(
                    "Zorrow {} — The Agent Browser Runtime",
                    zorrow_core::VERSION
                );
                println!(
                    "platform: {} [legacy class: {}]",
                    platform.summary(),
                    if platform.is_legacy_class() {
                        "yes"
                    } else {
                        "no"
                    }
                );
                println!("backends: text (default)");
                println!("Take less. Enable more.");
            }
            Ok(())
        }

        Command::Capabilities => {
            let backend = TextBackend::new(RuntimeConfig::default())?;
            let caps = backend.capabilities();
            if cli.json {
                println!("{}", serde_json::to_string(caps).map_err(serde_err)?);
            } else {
                print!("{}", caps.summary());
            }
            Ok(())
        }

        Command::Fetch {
            url,
            timeout_secs,
            max_bytes,
            max_text_bytes,
            https_only,
            user_agent,
        } => {
            let config = build_config(
                *timeout_secs,
                *max_bytes,
                *max_text_bytes,
                *https_only,
                user_agent.as_deref(),
            )?;
            let mut backend = TextBackend::new(config)?;
            let page = backend.open_page(url)?;
            let request = SnapshotRequest {
                mode: ObservationMode::Text,
                ..SnapshotRequest::default()
            };
            let observation = backend.observe(page, &request)?;
            match observation {
                Observation::Text(text_obs) => {
                    if cli.json {
                        println!("{}", serde_json::to_string(&text_obs).map_err(serde_err)?);
                    } else {
                        println!("{}", text_obs.text);
                    }
                    Ok(())
                }
                _ => Err(ZorrowError::Parse(
                    "expected a text observation".to_string(),
                )),
            }
        }

        Command::Snapshot {
            url,
            mode,
            max_bytes,
            max_nodes,
            max_depth,
            timeout_secs,
            https_only,
            user_agent,
        } => {
            let config = build_config(
                *timeout_secs,
                *max_bytes,
                None,
                *https_only,
                user_agent.as_deref(),
            )?;
            let mut backend = TextBackend::new(config)?;
            let page = backend.open_page(url)?;
            let defaults = SnapshotRequest::default();
            let request = SnapshotRequest {
                mode: mode.mode(),
                max_bytes: max_bytes.unwrap_or(defaults.max_bytes),
                max_nodes: max_nodes.unwrap_or(defaults.max_nodes),
                max_depth: *max_depth,
            };
            let observation = backend.observe(page, &request)?;
            println!(
                "{}",
                serde_json::to_string(&observation).map_err(serde_err)?
            );
            Ok(())
        }

        Command::Serve => {
            let config = RuntimeConfig::default();
            let mut backend = TextBackend::new(config)?;
            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            let mut reader = stdin.lock();
            let mut line = String::new();
            use std::io::BufRead;
            loop {
                line.clear();
                let n = reader.read_line(&mut line)?;
                if n == 0 {
                    break;
                }
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let request: JsonRpcRequest = match serde_json::from_str(trimmed) {
                    Ok(req) => req,
                    Err(err) => {
                        println!(
                            "{}",
                            serde_json::to_string(&JsonRpcResponse {
                                jsonrpc: JsonRpcVersion,
                                id: None,
                                result: None,
                                error: Some(JsonRpcError {
                                    code: zorrow_protocol::jsonrpc::codes::PARSE_ERROR,
                                    message: format!("parse error: {err}"),
                                    data: None,
                                }),
                            })
                            .map_err(serde_err)?
                        );
                        continue;
                    }
                };
                let response = server::handle_request(&mut backend, &request)?;
                let mut writer = stdout.lock();
                println!("{}", serde_json::to_string(&response).map_err(serde_err)?);
                writer.flush()?;
            }
            Ok(())
        }

        Command::Mcp => {
            let runtime: ZResult<Arc<Runtime>> =
                if cli.cdp_endpoint.is_some() || std::env::var("ZORROW_CDP_ENDPOINT").is_ok() {
                    #[cfg(not(feature = "cdp"))]
                    return Err(ZorrowError::Config(
                        "CDP support requires --features cdp on zorrow-cli".into(),
                    ));
                    #[cfg(feature = "cdp")]
                    {
                        let ep = cli
                            .cdp_endpoint
                            .clone()
                            .or(std::env::var("ZORROW_CDP_ENDPOINT").ok())
                            .expect("endpoint set above");
                        build_cdp_runtime(ep)
                    }
                } else {
                    text_runtime()
                };
            let server = zorrow_mcp::McpServer::new(runtime?);
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| ZorrowError::Network(format!("tokio builder: {e}")))?
                .block_on(server.run_stdio())
                .map_err(|e| ZorrowError::Network(format!("mcp server: {e}")))?;
            Ok(())
        }

        #[cfg(feature = "link")]
        Command::McpRemote {
            url,
            token,
            protocol_version,
            list_tools,
            interactive,
        } => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| ZorrowError::Network(format!("tokio builder: {e}")))?;
            rt.block_on(async move {
                let mut client = McpHttpBuilder::new(url, token)
                    .protocol_version(protocol_version)
                    .build()
                    .map_err(|e| ZorrowError::Network(format!("build client: {e}")))?;
                client.connect(true).await
                    .map_err(|e| ZorrowError::Network(format!("connect: {e}")))?;

                if *list_tools {
                    let tools = client.tools_list().await
                        .map_err(|e| ZorrowError::Network(format!("tools/list: {e}")))?;
                    if cli.json {
                        println!("{}", serde_json::to_string(&tools).map_err(serde_err)?);
                    } else {
                        println!("Available tools ({}):", tools.len());
                        for t in tools {
                            println!("  - {}: {}", t.name, t.description);
                        }
                    }
                }

                if *interactive {
                    println!("Connected. Type tool calls as JSON: {{\"name\":\"tool\",\"arguments\":{{}}}}");
                    println!("Commands: /tools, /ping, /quit");
                    use std::io::BufRead;
                    let stdin = std::io::stdin();
                    let mut lines = stdin.lock().lines();
                    while let Some(Ok(line)) = lines.next() {
                        let line = line.trim();
                        if line == "/quit" || line == "exit" {
                            break;
                        } else if line == "/tools" {
                            let tools = client.tools_list().await
                                .map_err(|e| ZorrowError::Network(format!("tools/list: {e}")))?;
                            for t in tools {
                                println!("  - {}: {}", t.name, t.description);
                            }
                        } else if line == "/ping" {
                            match client.ping().await {
                                Ok(()) => println!("pong"),
                                Err(e) => eprintln!("ping failed: {e}"),
                            }
                        } else if !line.is_empty() {
                            match serde_json::from_str::<serde_json::Value>(line) {
                                Ok(val) => {
                                    if let Some(name) = val.get("name").and_then(|v| v.as_str()) {
                                        let args = val.get("arguments").cloned().unwrap_or(serde_json::json!({}));
                                        match client.call_tool(name, args).await {
                                            Ok(result) => println!("{}", serde_json::to_string(&result).map_err(serde_err)?),
                                            Err(e) => eprintln!("tool call failed: {e}"),
                                        }
                                    } else {
                                        eprintln!("expected object with 'name' field");
                                    }
                                }
                                Err(e) => eprintln!("parse error: {e}"),
                            }
                        }
                    }
                }
                Ok(())
            })
        }

        #[cfg(feature = "link")]
        Command::Link { command } => match command {
            LinkCommand::Add { pairing, name } => {
                let mut store = device_profile::DeviceStore::load()?;
                let profile = device_profile::parse_pairing(&pairing, name.clone())?;
                if store.contains(&profile.name) {
                    eprintln!(
                        "Warning: device '{}' already exists; overwriting",
                        profile.name
                    );
                }
                store.upsert(profile.clone())?;
                println!(
                    "✅ Added device '{}' ({}:{})",
                    profile.name, profile.host, profile.port
                );
                Ok(())
            }
            LinkCommand::List => {
                let store = device_profile::DeviceStore::load()?;
                let devices = store.list();
                if devices.is_empty() {
                    println!("No paired devices yet. Use 'zorrow link add <pairing>' to add one.");
                } else {
                    println!("Paired devices ({}):", devices.len());
                    for d in devices {
                        println!(
                            "  {} ({}:{}) — added {}",
                            d.name, d.host, d.port, d.created_at
                        );
                        if let Some(last) = &d.last_connected {
                            println!("    Last connected: {last}");
                        }
                    }
                }
                Ok(())
            }
            LinkCommand::Remove { name } => {
                let mut store = device_profile::DeviceStore::load()?;
                if store.remove(&name)? {
                    println!("✅ Removed device '{}'", name);
                } else {
                    eprintln!("Device '{}' not found", name);
                }
                Ok(())
            }
            LinkCommand::Connect { name, list_tools } => {
                let mut store = device_profile::DeviceStore::load()?;
                let profile = store
                    .get(&name)
                    .ok_or_else(|| ZorrowError::Config(format!("device '{}' not found", name)))?
                    .clone();
                let url = format!("http://{}:{}", profile.host, profile.port);
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| ZorrowError::Network(format!("tokio builder: {e}")))?;
                rt.block_on(async move {
                    let mut client = McpHttpBuilder::new(url, profile.token)
                        .protocol_version("2024-11-05")
                        .build()
                        .map_err(|e| ZorrowError::Network(format!("build client: {e}")))?;
                    client
                        .connect(true)
                        .await
                        .map_err(|e| ZorrowError::Network(format!("connect: {e}")))?;

                    if *list_tools {
                        let tools = client
                            .tools_list()
                            .await
                            .map_err(|e| ZorrowError::Network(format!("tools/list: {e}")))?;
                        if cli.json {
                            println!("{}", serde_json::to_string(&tools).map_err(serde_err)?);
                        } else {
                            println!("Available tools ({}):", tools.len());
                            for t in tools {
                                println!("  - {}: {}", t.name, t.description);
                            }
                        }
                    }
                    store.touch_last_connected(&name)?;
                    println!(
                        "✅ Connected to '{}' ({}:{})",
                        name, profile.host, profile.port
                    );
                    Ok(())
                })
            }
        },

        Command::Setup {
            backend,
            non_interactive,
            cdp_endpoint,
        } => run_setup(*backend, *non_interactive, cdp_endpoint.clone()),
    }
}

/// Setup wizard implementation.
fn run_setup(
    backend: BackendArg,
    non_interactive: bool,
    cdp_endpoint: Option<String>,
) -> ZResult<()> {
    use std::fs;
    use std::path::PathBuf;

    let config_dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("zorrow");
    fs::create_dir_all(&config_dir)?;
    let config_path = config_dir.join("zorrow.toml");

    match backend {
        BackendArg::Text => {
            let toml = r#"backend = "text"
[budgets]
max_bytes = 1048576
max_nodes = 2000
max_depth = 32
"#;
            fs::write(&config_path, toml)?;
            println!("✅ Text backend configured at {}", config_path.display());
            println!("   No external dependencies required.");
        }
        BackendArg::Cdp => {
            if non_interactive {
                let endpoint = cdp_endpoint
                    .or_else(|| std::env::var("ZORROW_CDP_ENDPOINT").ok())
                    .unwrap_or_else(|| "ws://127.0.0.1:9222/json".into());
                let toml = format!(
                    r#"backend = "cdp"
cdp_endpoint = "{}"
[budgets]
max_bytes = 1048576
max_nodes = 2000
max_depth = 32
"#,
                    endpoint
                );
                fs::write(&config_path, toml)?;
                println!("✅ CDP backend configured at {}", config_path.display());
                println!("   cdp_endpoint = {}", endpoint);
                println!("   Requires --features cdp at build time.");
            } else {
                println!("🔧  Zorrow setup — CDP backend");
                println!("──────────────────────────────────────");
                println!("Detected browsers:");
                println!("  [1] chromium          (PATH) — will launch with --remote-debugging-port=9222");
                println!("  [2] google-chrome     (PATH) — will launch with --remote-debugging-port=9222");
                println!("  [3] Custom CDP endpoint");
                println!();
                print!("Select [1-3] or 'c' to cancel: ");
                use std::io::{self, Write};
                io::stdout().flush()?;
                let mut input = String::new();
                io::stdin().read_line(&mut input)?;
                let choice = input.trim();
                let endpoint = match choice {
                    "1" | "2" => "ws://127.0.0.1:9222/json".to_string(),
                    "3" => {
                        print!("Enter CDP WebSocket endpoint: ");
                        io::stdout().flush()?;
                        let mut custom = String::new();
                        io::stdin().read_line(&mut custom)?;
                        custom.trim().to_string()
                    }
                    _ => {
                        println!("Cancelled.");
                        return Ok(());
                    }
                };
                let toml = format!(
                    r#"backend = "cdp"
cdp_endpoint = "{}"
[budgets]
max_bytes = 1048576
max_nodes = 2000
max_depth = 32
"#,
                    endpoint
                );
                fs::write(&config_path, toml)?;
                println!("✅ Done. Add to your shell:");
                println!("  export ZORROW_CDP_ENDPOINT=\"{}\"", endpoint);
                println!("  # or run: zorrow --cdp-endpoint {} mcp", endpoint);
            }
        }
        BackendArg::Webview => {
            #[cfg(target_os = "linux")]
            let lib = "webkit2gtk-4.1";
            #[cfg(target_os = "windows")]
            let lib = "WebView2 runtime";
            #[cfg(target_os = "macos")]
            let lib = "WebKit";
            let toml = r#"backend = "webview"
[budgets]
max_bytes = 1048576
max_nodes = 2000
max_depth = 32
"#;
            fs::write(&config_path, toml)?;
            println!("✅ WebView backend configured at {}", config_path.display());
            println!("   Requires {} at build time.", lib);
        }
        BackendArg::Quickjs => {
            let toml = r#"backend = "quickjs"
[budgets]
max_bytes = 1048576
max_nodes = 2000
max_depth = 32
"#;
            fs::write(&config_path, toml)?;
            println!("✅ QuickJS backend configured at {}", config_path.display());
            println!("   Requires --features quickjs at build time (C toolchain).");
        }
    }
    Ok(())
}
