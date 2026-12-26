//! `warkam` CLI entrypoint (delegates HTTP API + frontend serving to `mod api`).

mod api;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use std::path::PathBuf;
use warkam_capabilities::McpServer;
use warkam_core::{
    canonical_subsystems, EpistemicStatus, MemoryId, OperatingMode, PermissionScope, Result,
    TaskId, WarkamConfig, WarkamError, CURRENT_VERSION, GENERATION, PRODUCT_NAME,
    TARGET_MATURE_VERSION,
};
use warkam_environment::{
    default_android_evaluation, default_ecosystem_apps, EnvironmentDiscovery,
};
use warkam_inference::pocketnpu_audit_report;
use warkam_kernel::{PlannedToolCall, TaskRequest, WarkamKernel};
use warkam_knowledge::{GraphKind, MemoryKind, ResourceAdaptiveKnowledgeEngine};
use warkam_resources::{ElasticIntelligenceEngine, HardwareTelemetryCollector};

#[derive(Debug, Parser)]
#[command(name = "warkam", version = CURRENT_VERSION, about = "WARKAM — Universal Adaptive Intelligence and Action Harness")]
struct Cli {
    #[arg(long, default_value = ".warkam")]
    data_dir: PathBuf,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Display product identity, version, and all 48 architectural subsystems.
    Version,
    /// Display runtime health, audit chain verification, providers, and PocketNPU audit.
    Status,
    /// Inspect live CPU, RAM, disk, GPU/VRAM, NPU telemetry and elastic plan.
    Hardware,
    /// Discover host OS, WSL2, Android ADB, and ecosystem integration contracts.
    Env,
    /// List registered typed capability manifests.
    Capabilities,
    /// Verify tamper-evident SHA-256 audit log chain and show recent entries.
    Audit,
    /// Inspect, rollback, or recover persistent durable tasks.
    Tasks {
        #[command(subcommand)]
        action: TaskAction,
    },
    /// Manage persistent memory (list, add, correct, delete, search, export).
    Memory {
        #[command(subcommand)]
        action: MemoryAction,
    },
    /// Inspect or query the provenance-tracked knowledge graph and hybrid index.
    Knowledge {
        #[command(subcommand)]
        action: KnowledgeAction,
    },
    /// Execute an objective through the unified kernel vertical slice.
    Run {
        objective: String,
        #[arg(long, default_value = "auto_adaptive")]
        mode: String,
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
        #[arg(long)]
        allow_write: bool,
        #[arg(long)]
        tool: Option<String>,
        #[arg(long)]
        args_json: Option<String>,
        #[arg(
            long,
            help = "Prefer an eligible inference provider (for example: pocketnpu)"
        )]
        provider: Option<String>,
    },
    /// Execute all 7 mandatory v0.1 milestone verification scenarios.
    Demo {
        #[arg(long, default_value = ".warkam/demo_workspace")]
        workspace: PathBuf,
    },
    /// Run a permission-bounded MCP JSON-RPC 2.0 server over stdio.
    McpServe {
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
        #[arg(long)]
        allow_write: bool,
    },
    /// Serve the backend Axum HTTP API and workspace UI (`web/dist/` or embedded fallback).
    Serve {
        #[arg(long, default_value = "127.0.0.1:8787")]
        bind: String,
        #[arg(long)]
        web_dir: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
enum TaskAction {
    List,
    Show { id: String },
    Rollback { id: String },
    Cancel { id: String },
    Recover,
}

#[derive(Debug, Subcommand)]
enum MemoryAction {
    List,
    Add {
        title: String,
        content: String,
        #[arg(long)]
        pinned: bool,
    },
    Correct {
        id: String,
        content: String,
        #[arg(long, default_value = "cli-correction")]
        note: String,
    },
    Delete {
        id: String,
    },
    Search {
        query: String,
    },
    Export,
}

#[derive(Debug, Subcommand)]
enum KnowledgeAction {
    List,
    Add {
        subject: String,
        predicate: String,
        content: String,
        #[arg(long, default_value = "cli")]
        source: String,
    },
    Search {
        query: String,
    },
    Integrity,
}

pub(crate) fn parse_mode(s: &str) -> OperatingMode {
    match s.to_lowercase().as_str() {
        "quick" => OperatingMode::Quick,
        "balanced" => OperatingMode::Balanced,
        "deep_intelligence" | "deep" => OperatingMode::DeepIntelligence,
        "maximum_quality" | "max" => OperatingMode::MaximumQuality,
        "research" => OperatingMode::Research,
        "resource_saver" | "saver" => OperatingMode::ResourceSaver,
        "offline" => OperatingMode::Offline,
        _ => OperatingMode::AutoAdaptive,
    }
}

fn build_config(data_dir: PathBuf) -> WarkamConfig {
    let mut cfg = WarkamConfig {
        data_dir,
        ..WarkamConfig::default()
    };
    cfg.apply_env_overrides();
    cfg
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();

    if let Err(err) = run_cli().await {
        eprintln!("WARKAM error: {err}");
        std::process::exit(1);
    }
}

async fn run_cli() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Version => {
            println!("{PRODUCT_NAME} ({GENERATION}) v{CURRENT_VERSION} -> target v{TARGET_MATURE_VERSION}");
            println!("\nCanonical 48 Architectural Subsystems:");
            for s in canonical_subsystems() {
                println!(
                    "  {:>2}. {:<38} {:<20} [{}]",
                    s.index, s.name, s.crate_name, s.status
                );
            }
        }
        Commands::Status => {
            let kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            let audit_len = kernel.audit.verify_chain()?;
            let out = json!({
                "product": PRODUCT_NAME,
                "generation": GENERATION,
                "version": CURRENT_VERSION,
                "backend": "rust-axum-modular-monolith (crates/)",
                "frontend": "static-html-css-js (frontend/)",
                "emergency_stop_active": kernel.emergency_stop.is_active(),
                "audit_chain_verified": true,
                "audit_chain_entries": audit_len,
                "capabilities_count": kernel.capabilities.list().len(),
                "memory_count": kernel.memory.list(None).len(),
                "knowledge_nodes": kernel.knowledge.nodes.len(),
                "experience_count": kernel.experiences.records.len(),
                "tasks_count": kernel.state_store.list_tasks()?.len(),
                "providers": kernel.gateway.list_providers(),
                "pocketnpu_audit": pocketnpu_audit_report(),
            });
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        Commands::Hardware => {
            let collector = HardwareTelemetryCollector::new();
            let snap = collector.collect(std::path::Path::new("."));
            let plan = ElasticIntelligenceEngine::plan(
                &snap,
                OperatingMode::AutoAdaptive,
                warkam_core::RiskLevel::Medium,
                2,
            );
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({"snapshot": snap, "elastic_plan": plan}))?
            );
        }
        Commands::Env => {
            let report = json!({
                "environment": EnvironmentDiscovery::discover(),
                "android_evaluation": default_android_evaluation(),
                "ecosystem_contracts": default_ecosystem_apps(),
            });
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Commands::Capabilities => {
            let kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            println!(
                "{}",
                serde_json::to_string_pretty(kernel.capabilities.list())?
            );
        }
        Commands::Audit => {
            let kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            let verified = kernel.audit.verify_chain()?;
            let entries = kernel.audit.read_all()?;
            let tail: Vec<_> = entries.iter().rev().take(15).cloned().collect();
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &json!({"chain_verified": true, "total_entries": verified, "recent": tail})
                )?
            );
        }
        Commands::Tasks { action } => {
            let kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            match action {
                TaskAction::List => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.state_store.list_tasks()?)?
                ),
                TaskAction::Show { id } => println!(
                    "{}",
                    serde_json::to_string_pretty(
                        &kernel.state_store.load_task(&TaskId::from_raw(id))?
                    )?
                ),
                TaskAction::Rollback { id } => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.rollback_task(&TaskId::from_raw(id))?)?
                ),
                TaskAction::Cancel { id } => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.cancel_task(&TaskId::from_raw(id))?)?
                ),
                TaskAction::Recover => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.state_store.recover_incomplete_tasks()?)?
                ),
            }
        }
        Commands::Memory { action } => {
            let mut kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            match action {
                MemoryAction::List => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.memory.list(None))?
                ),
                MemoryAction::Add {
                    title,
                    content,
                    pinned,
                } => {
                    let e = kernel.memory.record(
                        MemoryKind::Semantic,
                        title,
                        content,
                        vec![],
                        EpistemicStatus::UserBelief,
                        "cli-user",
                        pinned,
                    )?;
                    println!("{}", serde_json::to_string_pretty(&e)?);
                }
                MemoryAction::Correct { id, content, note } => {
                    let e = kernel
                        .memory
                        .correct(&MemoryId::from_raw(id), content, &note)?;
                    println!("{}", serde_json::to_string_pretty(&e)?);
                }
                MemoryAction::Delete { id } => {
                    let removed = kernel.memory.delete(&MemoryId::from_raw(id))?;
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({"deleted": removed}))?
                    );
                }
                MemoryAction::Search { query } => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.memory.retrieve(&query, 10))?
                ),
                MemoryAction::Export => println!("{}", kernel.memory.export_json()?),
            }
        }
        Commands::Knowledge { action } => {
            let mut kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            match action {
                KnowledgeAction::List => {
                    println!("{}", serde_json::to_string_pretty(&kernel.knowledge.nodes)?)
                }
                KnowledgeAction::Add {
                    subject,
                    predicate,
                    content,
                    source,
                } => {
                    let n = kernel
                        .add_knowledge_node(
                            subject,
                            predicate,
                            content,
                            vec![],
                            GraphKind::Knowledge,
                            vec!["general".into()],
                            EpistemicStatus::VerifiedFact,
                            source,
                            5,
                        )
                        .await?;
                    println!("{}", serde_json::to_string_pretty(&n)?);
                }
                KnowledgeAction::Search { query } => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.hybrid_search(&query, 10).await?)?
                ),
                KnowledgeAction::Integrity => {
                    let report =
                        ResourceAdaptiveKnowledgeEngine::validate_integrity(&kernel.knowledge);
                    let contradictions = kernel.knowledge.detect_contradictions();
                    println!(
                        "{}",
                        serde_json::to_string_pretty(
                            &json!({"integrity": report, "contradictions": contradictions})
                        )?
                    );
                }
            }
        }
        Commands::Run {
            objective,
            mode,
            workspace,
            allow_write,
            tool,
            args_json,
            provider,
        } => {
            let mut kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            let mut req = TaskRequest::simple(objective, workspace.clone());
            req.mode = parse_mode(&mode);
            req.preferred_provider = provider;
            if allow_write {
                req.granted_permissions
                    .push(PermissionScope::FsWrite(workspace));
            }
            if let Some(cap) = tool {
                let args: Value = match args_json {
                    Some(raw) => serde_json::from_str(&raw)?,
                    None => json!({}),
                };
                req.planned_tools.push(PlannedToolCall {
                    capability_id: cap.clone(),
                    label: format!("CLI requested {cap}"),
                    args,
                });
            }
            let outcome = kernel.execute_objective(req).await?;
            println!("{}", serde_json::to_string_pretty(&outcome)?);
        }
        Commands::Demo { workspace } => {
            let mut kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            let report = kernel.run_milestone_suite(&workspace).await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            if report.passed != report.total {
                return Err(WarkamError::VerificationFailed(format!(
                    "only {}/{} milestone scenarios passed",
                    report.passed, report.total
                )));
            }
        }
        Commands::McpServe {
            workspace,
            allow_write,
        } => {
            let kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            let mut perms = vec![
                PermissionScope::FsRead(workspace.clone()),
                PermissionScope::EnvironmentDiscover,
            ];
            if allow_write {
                perms.push(PermissionScope::FsWrite(workspace.clone()));
            }
            let server = McpServer::new(kernel.capabilities, kernel.tools, workspace, perms);
            server.serve_stdio()?;
        }
        Commands::Serve { bind, web_dir } => {
            let kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            api::serve_http(kernel, &bind, web_dir).await?;
        }
    }
    Ok(())
}
