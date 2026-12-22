//! `warkam` CLI and local Axum HTTP API server.

use axum::{
    extract::State,
    response::Html,
    routing::{get, post},
    Json, Router,
};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use warkam_capabilities::McpServer;
use warkam_core::{
    canonical_subsystems, EpistemicStatus, OperatingMode, PermissionScope, Result, WarkamConfig,
    WarkamError, CURRENT_VERSION, GENERATION, PRODUCT_NAME, TARGET_MATURE_VERSION,
};
use warkam_environment::{
    default_android_evaluation, default_ecosystem_apps, EnvironmentDiscovery,
};
use warkam_inference::pocketnpu_audit_report;
use warkam_kernel::{PlannedToolCall, TaskRequest, WarkamKernel};
use warkam_knowledge::MemoryKind;
use warkam_resources::{ElasticIntelligenceEngine, HardwareTelemetryCollector};

const INDEX_HTML: &str = include_str!("../assets/index.html");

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
    /// Manage persistent memory (list, add, search, export).
    Memory {
        #[command(subcommand)]
        action: MemoryAction,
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
    /// Serve the local Axum HTTP API and minimalist WARKAM workspace UI.
    Serve {
        #[arg(long, default_value = "127.0.0.1:8787")]
        bind: String,
    },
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
    Search {
        query: String,
    },
    Export,
}

fn parse_mode(s: &str) -> OperatingMode {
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
    WarkamConfig {
        data_dir,
        ..WarkamConfig::default()
    }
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
                MemoryAction::Search { query } => println!(
                    "{}",
                    serde_json::to_string_pretty(&kernel.memory.retrieve(&query, 10))?
                ),
                MemoryAction::Export => println!("{}", kernel.memory.export_json()?),
            }
        }
        Commands::Run {
            objective,
            mode,
            workspace,
            allow_write,
            tool,
            args_json,
        } => {
            let mut kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            let mut req = TaskRequest::simple(objective, workspace.clone());
            req.mode = parse_mode(&mode);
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
        Commands::Serve { bind } => {
            let kernel = WarkamKernel::initialize(build_config(cli.data_dir)).await?;
            let shared = Arc::new(Mutex::new(kernel));
            let app = Router::new()
                .route("/", get(|| async { Html(INDEX_HTML) }))
                .route("/api/status", get(api_status))
                .route("/api/hardware", get(api_hardware))
                .route("/api/capabilities", get(api_capabilities))
                .route("/api/audit", get(api_audit))
                .route(
                    "/api/subsystems",
                    get(|| async { Json(canonical_subsystems()) }),
                )
                .route("/api/tasks", post(api_run_task))
                .with_state(shared);
            let listener = tokio::net::TcpListener::bind(&bind)
                .await
                .map_err(|e| WarkamError::StorageError(format!("failed to bind {bind}: {e}")))?;
            println!("WARKAM workspace listening on http://{bind}");
            axum::serve(listener, app)
                .await
                .map_err(|e| WarkamError::StorageError(format!("server error: {e}")))?;
        }
    }
    Ok(())
}

type SharedKernel = Arc<Mutex<WarkamKernel>>;

async fn api_status(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    let audit_len = kernel.audit.verify_chain().unwrap_or(0);
    Json(json!({
        "product": PRODUCT_NAME,
        "generation": GENERATION,
        "version": CURRENT_VERSION,
        "audit_chain_entries": audit_len,
        "capabilities_count": kernel.capabilities.list().len(),
        "memory_count": kernel.memory.list(None).len(),
        "experience_count": kernel.experiences.records.len(),
        "providers": kernel.gateway.list_providers(),
        "pocketnpu_audit": pocketnpu_audit_report(),
    }))
}

async fn api_hardware() -> Json<Value> {
    let collector = HardwareTelemetryCollector::new();
    let snap = collector.collect(std::path::Path::new("."));
    let plan = ElasticIntelligenceEngine::plan(
        &snap,
        OperatingMode::AutoAdaptive,
        warkam_core::RiskLevel::Medium,
        2,
    );
    Json(json!({"snapshot": snap, "elastic_plan": plan}))
}

async fn api_capabilities(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    Json(json!(kernel.capabilities.list()))
}

async fn api_audit(State(k): State<SharedKernel>) -> Json<Value> {
    let kernel = k.lock().await;
    let verified = kernel.audit.verify_chain().is_ok();
    let entries = kernel.audit.read_all().unwrap_or_default();
    let tail: Vec<_> = entries.iter().rev().take(25).cloned().collect();
    Json(json!({"chain_verified": verified, "total_entries": entries.len(), "recent": tail}))
}

#[derive(Debug, Deserialize, Serialize)]
struct RunTaskPayload {
    objective: String,
    mode: Option<String>,
}

async fn api_run_task(
    State(k): State<SharedKernel>,
    Json(payload): Json<RunTaskPayload>,
) -> Json<Value> {
    let mut kernel = k.lock().await;
    let mut req = TaskRequest::simple(payload.objective, kernel.config.workspace_root.clone());
    if let Some(m) = payload.mode {
        req.mode = parse_mode(&m);
    }
    match kernel.execute_objective(req).await {
        Ok(outcome) => {
            Json(serde_json::to_value(outcome).unwrap_or_else(|_| json!({"error": "serialize"})))
        }
        Err(e) => Json(json!({"error": e.to_string()})),
    }
}
