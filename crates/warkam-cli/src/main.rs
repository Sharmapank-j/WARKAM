//! `warkam` CLI entrypoint (delegates HTTP API + frontend serving to `mod api`).

mod api;
mod browser;
mod cloud;
mod extensions;
mod live;
mod models;
mod projects;
mod records;
mod resources;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use warkam_capabilities::McpServer;
use warkam_core::{
    apply_profile_and_patch, canonical_subsystems, EpistemicStatus, HarnessPatch, HarnessProfile,
    HarnessRecipe, MemoryId, OperatingMode, PermissionScope, Result, TaskId, WarkamConfig,
    WarkamError, CURRENT_VERSION, GENERATION, PRODUCT_NAME, TARGET_MATURE_VERSION,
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
    #[arg(
        long,
        global = true,
        help = "Harness profile name or .toml/.json path (e.g. minimal, research, balanced)"
    )]
    profile: Option<String>,
    #[arg(
        long,
        global = true,
        help = "Explicit user overlay patch.toml/.json path"
    )]
    patch: Option<PathBuf>,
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
    /// List available built-in skill IDs and their orchestration stages.
    Skills,
    /// Execute an objective through the unified kernel vertical slice.
    Run {
        #[arg(required_unless_present = "recipe")]
        objective: Option<String>,
        /// Comma-separated skill IDs, auto (default), or off.
        #[arg(long)]
        skills: Option<String>,
        #[arg(
            long,
            help = "Override operating mode (quick, balanced, deep, research, offline, ...)"
        )]
        mode: Option<String>,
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
        #[arg(
            long,
            help = "Reusable recipe name or .toml/.json path (e.g. math_verify)"
        )]
        recipe: Option<String>,
        #[arg(
            long = "var",
            value_name = "KEY=VALUE",
            help = "Variable override for --recipe (repeatable)"
        )]
        vars: Vec<String>,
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

fn parse_vars(raw_vars: &[String]) -> Result<HashMap<String, String>> {
    let mut map = HashMap::new();
    for entry in raw_vars {
        let Some((k, v)) = entry.split_once('=') else {
            return Err(WarkamError::Validation(format!(
                "invalid --var '{entry}'; expected KEY=VALUE"
            )));
        };
        map.insert(k.trim().to_string(), v.to_string());
    }
    Ok(map)
}

fn build_config(
    data_dir: PathBuf,
    workspace_hint: &Path,
    profile_arg: Option<&str>,
    patch_arg: Option<&Path>,
) -> Result<WarkamConfig> {
    let mut cfg = WarkamConfig {
        data_dir: data_dir.clone(),
        ..WarkamConfig::default()
    };
    cfg.apply_env_overrides();

    let requested_profile = profile_arg.map(str::to_string).or_else(|| {
        let env_p = cfg.active_profile.trim();
        if env_p.is_empty() || env_p == "balanced" {
            None
        } else {
            Some(env_p.to_string())
        }
    });
    let resolved_profile = match requested_profile {
        Some(name) => Some(HarnessProfile::resolve(&name, workspace_hint, &data_dir)?),
        None => Some(HarnessProfile::resolve(
            "balanced",
            workspace_hint,
            &data_dir,
        )?),
    };
    let (resolved_patch, patch_source) = if let Some(path) = patch_arg {
        (
            Some(HarnessPatch::from_file(path)?),
            Some(path.display().to_string()),
        )
    } else if let Some((found_path, p)) = HarnessPatch::discover_default(workspace_hint, &data_dir)?
    {
        (Some(p), Some(found_path.display().to_string()))
    } else {
        (None, None)
    };
    apply_profile_and_patch(
        &mut cfg,
        resolved_profile.as_ref(),
        resolved_patch.as_ref(),
        patch_source,
    );
    let explicit_profile_id = profile_arg.map(|_| cfg.active_profile.clone());
    cfg.apply_env_overrides();
    if let Some(pid) = explicit_profile_id {
        cfg.active_profile = pid;
    }
    Ok(cfg)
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
            let cfg = build_config(
                cli.data_dir,
                Path::new("."),
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let kernel = WarkamKernel::initialize(cfg).await?;
            let audit_len = kernel.audit.verify_chain()?;
            let out = json!({
                "product": PRODUCT_NAME,
                "generation": GENERATION,
                "version": CURRENT_VERSION,
                "backend": "rust-axum-modular-monolith (crates/)",
                "frontend": "static-html-css-js (frontend/)",
                "active_profile": kernel.config.active_profile,
                "preferred_provider": kernel.config.preferred_provider,
                "applied_patch": kernel.config.applied_patch,
                "enabled_hooks": kernel.hooks.hook_ids(),
                "disabled_capabilities": kernel.config.disabled_capabilities,
                "disabled_providers": kernel.config.disabled_providers,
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
            let cfg = build_config(
                cli.data_dir,
                Path::new("."),
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let kernel = WarkamKernel::initialize(cfg).await?;
            println!(
                "{}",
                serde_json::to_string_pretty(kernel.capabilities.list())?
            );
        }
        Commands::Audit => {
            let cfg = build_config(
                cli.data_dir,
                Path::new("."),
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let kernel = WarkamKernel::initialize(cfg).await?;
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
            let cfg = build_config(
                cli.data_dir,
                Path::new("."),
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let kernel = WarkamKernel::initialize(cfg).await?;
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
            let cfg = build_config(
                cli.data_dir,
                Path::new("."),
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let mut kernel = WarkamKernel::initialize(cfg).await?;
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
                    kernel.reindex_hybrid_stores().await?;
                    println!("{}", serde_json::to_string_pretty(&e)?);
                }
                MemoryAction::Correct { id, content, note } => {
                    let e = kernel
                        .memory
                        .correct(&MemoryId::from_raw(id), content, &note)?;
                    kernel.reindex_hybrid_stores().await?;
                    println!("{}", serde_json::to_string_pretty(&e)?);
                }
                MemoryAction::Delete { id } => {
                    let removed = kernel.memory.delete(&MemoryId::from_raw(id))?;
                    if removed {
                        kernel.reindex_hybrid_stores().await?;
                    }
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
            let cfg = build_config(
                cli.data_dir,
                Path::new("."),
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let mut kernel = WarkamKernel::initialize(cfg).await?;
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
        Commands::Skills => {
            let catalog = warkam_kernel::skills::CATALOG;
            println!("{}", serde_json::to_string_pretty(catalog)?);
        }
        Commands::Run {
            objective,
            skills,
            mode,
            workspace,
            allow_write,
            tool,
            args_json,
            provider,
            recipe,
            vars,
        } => {
            let rendered_recipe = if let Some(ref r_name) = recipe {
                let parsed_vars = parse_vars(&vars)?;
                let loaded = HarnessRecipe::resolve(r_name, &workspace, &cli.data_dir)?;
                Some(loaded.render(&parsed_vars)?)
            } else {
                None
            };
            let effective_profile = cli
                .profile
                .as_deref()
                .or_else(|| rendered_recipe.as_ref().and_then(|r| r.profile.as_deref()));
            let cfg = build_config(
                cli.data_dir,
                &workspace,
                effective_profile,
                cli.patch.as_deref(),
            )?;
            let mut kernel = WarkamKernel::initialize(cfg).await?;

            let effective_objective = match (objective, &rendered_recipe) {
                (Some(obj), _) => obj,
                (None, Some(r)) => r.objective.clone(),
                (None, None) => {
                    return Err(WarkamError::Validation(
                        "either <OBJECTIVE> or --recipe must be specified".into(),
                    ))
                }
            };
            let mut req = TaskRequest::simple(effective_objective, workspace.clone());
            req.skills = match skills.as_deref() {
                None | Some("auto") => None,
                Some("off") => Some(Vec::new()),
                Some(ids) => Some(ids.split(',').map(|id| id.trim().to_owned()).collect()),
            };
            req.mode = match mode.as_deref() {
                Some(m) => parse_mode(m),
                None => rendered_recipe
                    .as_ref()
                    .and_then(|r| r.mode)
                    .unwrap_or(kernel.config.mode),
            };
            req.preferred_provider = provider.or_else(|| kernel.config.preferred_provider.clone());
            req.budget.max_retries = kernel.config.max_retries;
            req.budget.max_context_bytes = kernel.config.default_context_budget_bytes;
            req.budget.max_cost_usd = kernel.config.default_cost_limit_usd;

            if !allow_write && rendered_recipe.as_ref().is_some_and(|r| r.allow_write) {
                return Err(WarkamError::Unauthorized(
                    "Recipe requires explicit --allow-write".into(),
                ));
            }
            if allow_write {
                req.granted_permissions
                    .push(PermissionScope::FsWrite(workspace));
            }
            if let Some(ref rendered) = rendered_recipe {
                for step in &rendered.steps {
                    req.planned_tools.push(PlannedToolCall {
                        capability_id: step.capability_id.clone(),
                        label: step.label.clone(),
                        args: step.args.clone(),
                    });
                }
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
            let cfg = build_config(
                cli.data_dir,
                &workspace,
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let mut kernel = WarkamKernel::initialize(cfg).await?;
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
            let cfg = build_config(
                cli.data_dir,
                &workspace,
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let kernel = WarkamKernel::initialize(cfg).await?;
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
            let cfg = build_config(
                cli.data_dir,
                Path::new("."),
                cli.profile.as_deref(),
                cli.patch.as_deref(),
            )?;
            let kernel = WarkamKernel::initialize(cfg).await?;
            api::serve_http(kernel, &bind, web_dir).await?;
        }
    }
    Ok(())
}
