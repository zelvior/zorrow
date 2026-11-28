//! Zorrow CLI — the agent-first command surface.
//!
//! Subcommands:
//! - `info`          build facts (version, platform, backends)
//! - `capabilities`  honest capability matrix of available backends
//! - `fetch`         fetch a URL, print extracted text
//! - `snapshot`      structured observation (JSON) — the agent interface
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use zorrow_backend_text::TextBackend;
use zorrow_core::{PlatformInfo, RuntimeConfig, ZResult, ZorrowError};
use zorrow_engine_api::{EngineAdapter, SnapshotRequest};
use zorrow_protocol::{Observation, ObservationMode};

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
        /// Observation mode: semantic | dom | text.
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
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ModeArg {
    Semantic,
    Dom,
    Text,
}

impl ModeArg {
    fn mode(self) -> ObservationMode {
        match self {
            ModeArg::Semantic => ObservationMode::Semantic,
            ModeArg::Dom => ObservationMode::Dom,
            ModeArg::Text => ObservationMode::Text,
        }
    }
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
    }
}
