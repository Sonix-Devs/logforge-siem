//! Complete CLI definition, `--format table|json|csv` formatters, shell completions, man page generator,
//! and front-end launchers (`gui` and `tui`) over `logforge-service`.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use clap::{CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use csv::WriterBuilder;
use logforge_core::*;
use logforge_detect::RulePack;
use logforge_query::parse_time_expr;
use logforge_report::ExportFormat;
use logforge_service::{LogforgeService, SettingsBundle};
use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;

/// Capability list supported by the CLI (verified in the cross-frontend capability matrix test).
pub const CLI_CAPABILITIES: &[&str] = &[
    "overview",
    "search",
    "saved_queries",
    "sources",
    "schema",
    "detections",
    "alerts",
    "cases",
    "dashboards",
    "retention",
    "notifications",
    "audit",
    "settings",
    "about",
];

/// Scriptable output serialization format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Csv,
}

#[derive(Debug, Parser)]
#[command(
    name = "logforge",
    version,
    about = "Local-first SIEM in one SQLite file: desktop GUI, terminal UI, and scriptable CLI"
)]
pub struct Cli {
    /// Path to the SQLite database file
    #[arg(long, env = "LOGFORGE_DB", global = true)]
    pub db: Option<PathBuf>,

    /// Output format for scriptable commands
    #[arg(long, default_value = "table", global = true)]
    pub format: OutputFormat,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Launch the desktop GUI
    Gui,
    /// Launch the full-screen terminal UI
    Tui {
        /// Force monochrome mode
        #[arg(long)]
        monochrome: bool,
    },
    /// Manage ingestion sources
    Source {
        #[command(subcommand)]
        action: SourceCmd,
    },
    /// Ingest files, directories, or view ingestion status
    Ingest {
        #[command(subcommand)]
        action: IngestCmd,
    },
    /// Search normalized events using the LogForge query language
    Search {
        /// Query expression (e.g. `host:web01 AND severity:high`)
        query: String,
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
        #[arg(long, default_value = "UTC")]
        tz: String,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    /// Manage saved queries
    Query {
        #[command(subcommand)]
        action: QueryCmd,
    },
    /// Inspect parsers and schema field mappings
    Schema {
        #[command(subcommand)]
        action: SchemaCmd,
    },
    /// Manage detection rules, rule tester, and rule packs
    Rule {
        #[command(subcommand)]
        action: RuleCmd,
    },
    /// Manage raised alerts
    Alert {
        #[command(subcommand)]
        action: AlertCmd,
    },
    /// Manage investigation cases and timeline exports
    Case {
        #[command(subcommand)]
        action: CaseCmd,
    },
    /// Manage custom dashboards
    Dashboard {
        #[command(subcommand)]
        action: DashboardCmd,
    },
    /// Configure and execute retention policies
    Retention {
        #[command(subcommand)]
        action: RetentionCmd,
    },
    /// Inspect SQLite storage, run VACUUM, or verify integrity
    Storage {
        #[command(subcommand)]
        action: StorageCmd,
    },
    /// Opt-in per-user notification runner and autostart installer
    Notifier {
        #[command(subcommand)]
        action: NotifierCmd,
    },
    /// Verify or inspect the SHA-256 hash-chained audit log
    Audit {
        #[command(subcommand)]
        action: AuditCmd,
    },
    /// Read, update, export, or import settings and themes
    Config {
        #[command(subcommand)]
        action: ConfigCmd,
    },
    /// Create or restore full SQLite database backups
    Backup {
        #[command(subcommand)]
        action: BackupCmd,
    },
    /// Load or clear labeled synthetic demo data
    Demo {
        #[command(subcommand)]
        action: DemoCmd,
    },
    /// Run offline database, audit, and configuration diagnostics
    Doctor,
    /// Print version and platform metadata
    Version,
    /// Generate shell completion scripts
    Completions { shell: Shell },
    /// Render ROFF man page to stdout
    Manpage,
}

#[derive(Debug, Subcommand)]
pub enum SourceCmd {
    Add {
        name: String,
        #[arg(long, default_value = "file_batch")]
        kind: String,
        #[arg(long)]
        location: String,
        #[arg(long)]
        glob: Option<String>,
        #[arg(long, default_value = "json_lines")]
        parser: String,
        #[arg(long, default_value = "UTC")]
        tz: String,
        #[arg(long, default_value_t = 50_000)]
        rate_limit: u32,
        #[arg(long, default_value = "default")]
        group: String,
    },
    List,
    Show {
        id: i64,
    },
    Enable {
        id: i64,
    },
    Disable {
        id: i64,
    },
    Remove {
        id: i64,
    },
    Test {
        file: PathBuf,
        #[arg(long)]
        parser: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum IngestCmd {
    File {
        path: PathBuf,
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        parser: Option<String>,
        #[arg(long)]
        resume: bool,
    },
    Dir {
        path: PathBuf,
        #[arg(long, default_value = "*.log")]
        glob: String,
        #[arg(long)]
        parser: Option<String>,
    },
    Status,
}

#[derive(Debug, Subcommand)]
pub enum QueryCmd {
    Save {
        name: String,
        query: String,
        #[arg(long, default_value = "")]
        description: String,
    },
    List,
    Run {
        name: String,
        #[arg(long, default_value_t = 100)]
        limit: usize,
    },
    Delete {
        name: String,
    },
    Export {
        file: PathBuf,
    },
    Import {
        file: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
pub enum SchemaCmd {
    Parser {
        #[command(subcommand)]
        action: SchemaParserCmd,
    },
}

#[derive(Debug, Subcommand)]
pub enum SchemaParserCmd {
    List,
    Show {
        name: String,
    },
    Test {
        line: String,
        #[arg(long)]
        parser: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum RuleCmd {
    Add {
        name: String,
        #[arg(long)]
        query: String,
        #[arg(long, default_value = "high")]
        severity: String,
        #[arg(long, default_value_t = 5)]
        threshold: u32,
        #[arg(long, default_value_t = 120)]
        window: i64,
        #[arg(long)]
        key: Option<String>,
        #[arg(long, default_value = "")]
        description: String,
    },
    Edit {
        id: i64,
        #[arg(long)]
        threshold: Option<u32>,
        #[arg(long)]
        window: Option<i64>,
        #[arg(long)]
        severity: Option<String>,
    },
    Test {
        id: i64,
        #[arg(long, default_value_t = 5000)]
        limit: usize,
    },
    Enable {
        id: i64,
    },
    Disable {
        id: i64,
    },
    List,
    Export {
        file: PathBuf,
    },
    Import {
        file: PathBuf,
        #[arg(long)]
        dry_run: bool,
    },
    History {
        id: i64,
    },
}

#[derive(Debug, Subcommand)]
pub enum AlertCmd {
    List {
        #[arg(long)]
        status: Option<String>,
    },
    Show {
        id: i64,
    },
    Ack {
        ids: Vec<i64>,
    },
    Close {
        ids: Vec<i64>,
        #[arg(long, default_value = "resolved")]
        reason: String,
    },
    Assign {
        id: i64,
        #[arg(long)]
        to: String,
    },
    Note {
        id: i64,
        #[arg(long)]
        text: String,
    },
    LinkCase {
        alert_id: i64,
        #[arg(long)]
        case_id: i64,
    },
}

#[derive(Debug, Subcommand)]
pub enum CaseCmd {
    Create {
        title: String,
        #[arg(long, default_value = "high")]
        severity: String,
        #[arg(long)]
        owner: Option<String>,
    },
    List,
    Show {
        id: i64,
    },
    Note {
        id: i64,
        #[arg(long)]
        text: String,
    },
    Task {
        id: i64,
        #[arg(long)]
        add: Option<String>,
        #[arg(long)]
        complete: Option<i64>,
    },
    Export {
        id: i64,
        #[arg(long, default_value = "markdown")]
        report_format: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DashboardCmd {
    List,
    Show {
        name: String,
    },
    Export {
        name: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum RetentionCmd {
    Set {
        #[arg(long, default_value = "default")]
        group: String,
        #[arg(long)]
        max_age_days: Option<u32>,
        #[arg(long)]
        max_events: Option<u64>,
        #[arg(long)]
        max_bytes: Option<u64>,
    },
    Show,
    Run {
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum StorageCmd {
    Show,
    Vacuum,
    Check,
}

#[derive(Debug, Subcommand)]
pub enum NotifierCmd {
    Run {
        #[arg(long)]
        once: bool,
    },
    Install,
    Uninstall,
    Status,
}

#[derive(Debug, Subcommand)]
pub enum AuditCmd {
    Verify,
    Show {
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
}

#[derive(Debug, Subcommand)]
pub enum ConfigCmd {
    Get { key: String },
    Set { key: String, value: String },
    List,
    Export { file: PathBuf },
    Import { file: PathBuf },
    Theme { choice: String },
}

#[derive(Debug, Subcommand)]
pub enum BackupCmd {
    Create { path: PathBuf },
    Restore { path: PathBuf },
}

#[derive(Debug, Subcommand)]
pub enum DemoCmd {
    Load,
    Clear,
}

/// Executes a parsed [`Cli`] command, writing formatted output to `out`.
pub fn execute_cli(cli: Cli, out: &mut impl Write) -> Result<()> {
    match cli.command {
        Commands::Version => {
            let info = serde_json::json!({
                "name": "LogForge-SIEM",
                "version": env!("CARGO_PKG_VERSION"),
                "os": std::env::consts::OS,
                "arch": std::env::consts::ARCH,
            });
            match cli.format {
                OutputFormat::Json => {
                    writeln!(
                        out,
                        "{}",
                        serde_json::to_string_pretty(&info).unwrap_or_default()
                    )
                    .map_err(|e| LogforgeError::io("stdout", &e))?;
                }
                OutputFormat::Csv => {
                    writeln!(
                        out,
                        "name,version,os,arch\nLogForge-SIEM,{},{},{}",
                        env!("CARGO_PKG_VERSION"),
                        std::env::consts::OS,
                        std::env::consts::ARCH
                    )
                    .map_err(|e| LogforgeError::io("stdout", &e))?;
                }
                OutputFormat::Table => {
                    writeln!(
                        out,
                        "LogForge-SIEM {} ({}/{})",
                        env!("CARGO_PKG_VERSION"),
                        std::env::consts::OS,
                        std::env::consts::ARCH
                    )
                    .map_err(|e| LogforgeError::io("stdout", &e))?;
                }
            }
            return Ok(());
        }
        Commands::Completions { shell } => {
            let mut cmd = Cli::command();
            clap_complete::generate(shell, &mut cmd, "logforge", out);
            return Ok(());
        }
        Commands::Manpage => {
            let cmd = Cli::command();
            let man = clap_mangen::Man::new(cmd);
            man.render(out)
                .map_err(|e| LogforgeError::io("stdout", &e))?;
            return Ok(());
        }
        _ => {}
    }

    let db_path = cli.db.unwrap_or_else(|| AppConfig::default().database_path);
    let service = LogforgeService::open(&db_path)?;
    let fmt = cli.format;

    match cli.command {
        Commands::Gui => {
            #[cfg(feature = "gui")]
            {
                logforge_gui::run_desktop_gui(service)?;
            }
            #[cfg(not(feature = "gui"))]
            {
                return Err(LogforgeError::validation(
                    "gui",
                    "this binary was built with --no-default-features (GUI disabled)",
                    "Use `logforge tui` or rebuild with default features.",
                ));
            }
        }
        Commands::Tui { monochrome } => {
            logforge_tui::run_tui(service, monochrome)?;
        }
        Commands::Source { action } => handle_source_cmd(&service, action, fmt, out)?,
        Commands::Ingest { action } => handle_ingest_cmd(&service, action, fmt, out)?,
        Commands::Search {
            query,
            from,
            to,
            tz,
            limit,
        } => {
            let zone: Tz = tz.parse().map_err(|_| {
                LogforgeError::validation(
                    "tz",
                    format!("unknown IANA timezone '{tz}'"),
                    "Use 'UTC' or a zone like 'Europe/Athens'.",
                )
            })?;
            let now = service.now();
            let from_dt: Option<DateTime<Utc>> = match from {
                Some(f) => Some(parse_time_expr(&f, now, zone, 0)?),
                None => None,
            };
            let to_dt: Option<DateTime<Utc>> = match to {
                Some(t) => Some(parse_time_expr(&t, now, zone, 0)?),
                None => None,
            };
            let resp = service.search(&query, from_dt, to_dt, Some(&tz), limit, 0)?;
            match fmt {
                OutputFormat::Json => write_json(out, &resp)?,
                OutputFormat::Csv => {
                    let csv_str = service.export_events_view(&resp.events, true)?;
                    write!(out, "{csv_str}").map_err(|e| LogforgeError::io("stdout", &e))?;
                }
                OutputFormat::Table => {
                    writeln!(out, "Total matches: {}", resp.total_matches)
                        .map_err(|e| LogforgeError::io("stdout", &e))?;
                    for ev in &resp.events {
                        let demo = if ev.is_demo { "[DEMO] " } else { "" };
                        let red = if ev.redacted { "[REDACTED] " } else { "" };
                        writeln!(
                            out,
                            "#{} {} [{}] host={} user={} {demo}{red}{}",
                            ev.id,
                            ev.event_ts.to_rfc3339(),
                            ev.severity.as_str(),
                            ev.host.as_deref().unwrap_or("-"),
                            ev.user.as_deref().unwrap_or("-"),
                            ev.message
                        )
                        .map_err(|e| LogforgeError::io("stdout", &e))?;
                    }
                }
            }
        }
        Commands::Query { action } => handle_query_cmd(&service, action, fmt, out)?,
        Commands::Schema { action } => handle_schema_cmd(&service, action, fmt, out)?,
        Commands::Rule { action } => handle_rule_cmd(&service, action, fmt, out)?,
        Commands::Alert { action } => handle_alert_cmd(&service, action, fmt, out)?,
        Commands::Case { action } => handle_case_cmd(&service, action, fmt, out)?,
        Commands::Dashboard { action } => handle_dashboard_cmd(&service, action, fmt, out)?,
        Commands::Retention { action } => handle_retention_cmd(&service, action, fmt, out)?,
        Commands::Storage { action } => handle_storage_cmd(&service, action, fmt, out)?,
        Commands::Notifier { action } => handle_notifier_cmd(&service, action, fmt, out)?,
        Commands::Audit { action } => handle_audit_cmd(&service, action, fmt, out)?,
        Commands::Config { action } => handle_config_cmd(&service, action, fmt, out)?,
        Commands::Backup { action } => match action {
            BackupCmd::Create { path } => {
                service.create_backup("cli", &path)?;
                writeln!(out, "Backup created at {}", path.display())
                    .map_err(|e| LogforgeError::io("stdout", &e))?;
            }
            BackupCmd::Restore { path } => {
                service.restore_backup("cli", &path)?;
                writeln!(out, "Database restored from {}", path.display())
                    .map_err(|e| LogforgeError::io("stdout", &e))?;
            }
        },
        Commands::Demo { action } => match action {
            DemoCmd::Load => {
                let sum = service.load_demo_data("cli")?;
                match fmt {
                    OutputFormat::Json => write_json(out, &sum)?,
                    OutputFormat::Csv => write_single_row_csv(
                        out,
                        &["inserted_events", "duplicate_events", "alerts_raised"],
                        &[
                            sum.inserted_events.to_string(),
                            sum.duplicate_events.to_string(),
                            sum.alerts_raised.to_string(),
                        ],
                    )?,
                    OutputFormat::Table => {
                        writeln!(
                            out,
                            "Loaded demo data [DEMO]: {} events inserted, {} alerts raised",
                            sum.inserted_events, sum.alerts_raised
                        )
                        .map_err(|e| LogforgeError::io("stdout", &e))?;
                    }
                }
            }
            DemoCmd::Clear => {
                let removed = service.clear_demo_data("cli")?;
                writeln!(out, "Cleared {removed} demo records")
                    .map_err(|e| LogforgeError::io("stdout", &e))?;
            }
        },
        Commands::Doctor => {
            let rep = service.doctor()?;
            match fmt {
                OutputFormat::Json => write_json(out, &rep)?,
                OutputFormat::Csv => write_single_row_csv(
                    out,
                    &["version", "os", "arch", "integrity", "audit_healthy"],
                    &[
                        rep.version,
                        rep.os,
                        rep.arch,
                        rep.integrity_status,
                        rep.audit_healthy.to_string(),
                    ],
                )?,
                OutputFormat::Table => {
                    writeln!(
                        out,
                        "Doctor OK: integrity={} audit_healthy={} (rows={}) sources={} rules={}",
                        rep.integrity_status,
                        rep.audit_healthy,
                        rep.audit_verified_rows,
                        rep.enabled_sources,
                        rep.enabled_rules
                    )
                    .map_err(|e| LogforgeError::io("stdout", &e))?;
                }
            }
        }
        Commands::Version | Commands::Completions { .. } | Commands::Manpage => unreachable!(),
    }
    Ok(())
}

fn handle_source_cmd(
    service: &LogforgeService,
    cmd: SourceCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        SourceCmd::Add {
            name,
            kind,
            location,
            glob,
            parser,
            tz,
            rate_limit,
            group,
        } => {
            let sk = SourceKind::parse(&kind).ok_or_else(|| {
                LogforgeError::validation("kind", "unknown source kind", "Use file_batch, file_tail, directory_watch, tcp_syslog, udp_syslog, or http_jsonl.")
            })?;
            let pk = ParserKind::parse(&parser).ok_or_else(|| {
                LogforgeError::validation(
                    "parser",
                    "unknown parser",
                    "Use rfc3164, rfc5424, json_lines, cef, leef, web_combined, or key_value.",
                )
            })?;
            let src = service.add_source(
                "cli",
                &name,
                sk,
                &location,
                glob.as_deref(),
                pk,
                &tz,
                rate_limit,
                &[],
                &group,
            )?;
            print_item(
                out,
                fmt,
                &src,
                &format!("Added source #{} '{}'", src.id, src.name),
            )
        }
        SourceCmd::List => {
            let list = service.list_sources()?;
            match fmt {
                OutputFormat::Json => write_json(out, &list),
                OutputFormat::Csv => {
                    let rows: Vec<[String; 5]> = list
                        .iter()
                        .map(|s| {
                            [
                                s.id.to_string(),
                                s.name.clone(),
                                s.kind.as_str().to_string(),
                                s.parser.as_str().to_string(),
                                s.enabled.to_string(),
                            ]
                        })
                        .collect();
                    write_csv_matrix(out, &["id", "name", "kind", "parser", "enabled"], &rows)
                }
                OutputFormat::Table => {
                    for s in list {
                        writeln!(
                            out,
                            "#{} {} ({}/{}) enabled={} drop={} err={}",
                            s.id,
                            s.name,
                            s.kind.as_str(),
                            s.parser.as_str(),
                            s.enabled,
                            s.dropped_count,
                            s.error_count
                        )
                        .map_err(|e| LogforgeError::io("stdout", &e))?;
                    }
                    Ok(())
                }
            }
        }
        SourceCmd::Show { id } => {
            let src = service.get_source(id)?;
            print_item(
                out,
                fmt,
                &src,
                &format!("Source #{}: {} ({})", src.id, src.name, src.location),
            )
        }
        SourceCmd::Enable { id } => {
            service.set_source_enabled("cli", id, true)?;
            writeln!(out, "Enabled source #{id}").map_err(|e| LogforgeError::io("stdout", &e))
        }
        SourceCmd::Disable { id } => {
            service.set_source_enabled("cli", id, false)?;
            writeln!(out, "Disabled source #{id}").map_err(|e| LogforgeError::io("stdout", &e))
        }
        SourceCmd::Remove { id } => {
            service.remove_source("cli", id)?;
            writeln!(out, "Removed source #{id}").map_err(|e| LogforgeError::io("stdout", &e))
        }
        SourceCmd::Test { file, parser } => {
            let content =
                std::fs::read_to_string(&file).map_err(|e| LogforgeError::io(&file, &e))?;
            let sample: Vec<&str> = content.lines().take(20).collect();
            let pk = match parser {
                Some(p) => Some(ParserKind::parse(&p).ok_or_else(|| {
                    LogforgeError::validation(
                        "parser",
                        "unknown parser",
                        "Check `schema parser list`.",
                    )
                })?),
                None => None,
            };
            let (guess, previews) = service.test_parser_lines(pk, &sample)?;
            let ok_count = previews.iter().filter(|r| r.is_ok()).count();
            print_item(
                out,
                fmt,
                &guess,
                &format!(
                    "Detected parser={} confidence={:.2} ({}/{} sample lines parsed)",
                    guess.parser.as_str(),
                    guess.confidence,
                    ok_count,
                    previews.len()
                ),
            )
        }
    }
}

fn handle_ingest_cmd(
    service: &LogforgeService,
    cmd: IngestCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        IngestCmd::File {
            path,
            source,
            parser,
            resume,
        } => {
            let pk = match parser {
                Some(p) => Some(ParserKind::parse(&p).ok_or_else(|| {
                    LogforgeError::validation(
                        "parser",
                        "unknown parser",
                        "Check `schema parser list`.",
                    )
                })?),
                None => None,
            };
            let sum = service.ingest_file("cli", &path, source.as_deref(), pk, resume)?;
            print_item(
                out,
                fmt,
                &sum,
                &format!(
                    "Ingested {}: inserted={} duplicates={} malformed={} alerts={}",
                    path.display(),
                    sum.inserted_events,
                    sum.duplicate_events,
                    sum.malformed_events,
                    sum.alerts_raised
                ),
            )
        }
        IngestCmd::Dir { path, glob, parser } => {
            let pk = match parser {
                Some(p) => Some(ParserKind::parse(&p).ok_or_else(|| {
                    LogforgeError::validation(
                        "parser",
                        "unknown parser",
                        "Check `schema parser list`.",
                    )
                })?),
                None => None,
            };
            let sum = service.ingest_directory("cli", &path, &glob, pk)?;
            print_item(
                out,
                fmt,
                &sum,
                &format!(
                    "Ingested directory {}: inserted={} duplicates={} malformed={}",
                    path.display(),
                    sum.inserted_events,
                    sum.duplicate_events,
                    sum.malformed_events
                ),
            )
        }
        IngestCmd::Status => {
            let ov = service.overview()?;
            print_item(
                out,
                fmt,
                &ov,
                &format!(
                    "Events={} (24h={}) Malformed={} Drops={} QuietSources={}",
                    ov.total_events,
                    ov.events_last_24h,
                    ov.malformed_total,
                    ov.dropped_total,
                    ov.quiet_sources.len()
                ),
            )
        }
    }
}

fn handle_query_cmd(
    service: &LogforgeService,
    cmd: QueryCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        QueryCmd::Save {
            name,
            query,
            description,
        } => {
            let sq = service.save_query("cli", &name, &description, &query, &[])?;
            print_item(out, fmt, &sq, &format!("Saved query '{}'", sq.name))
        }
        QueryCmd::List => {
            let list = service.list_saved_queries()?;
            print_item(out, fmt, &list, &format!("{} saved queries", list.len()))
        }
        QueryCmd::Run { name, limit } => {
            let resp = service.run_saved_query(&name, limit)?;
            print_item(
                out,
                fmt,
                &resp,
                &format!("Query '{}' matched {} events", name, resp.total_matches),
            )
        }
        QueryCmd::Delete { name } => {
            service.delete_saved_query("cli", &name)?;
            writeln!(out, "Deleted saved query '{name}'")
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
        QueryCmd::Export { file } => {
            let list = service.list_saved_queries()?;
            let json =
                serde_json::to_string_pretty(&list).map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            std::fs::write(&file, json).map_err(|e| LogforgeError::io(&file, &e))?;
            writeln!(out, "Exported {} queries to {}", list.len(), file.display())
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
        QueryCmd::Import { file } => {
            let raw = std::fs::read_to_string(&file).map_err(|e| LogforgeError::io(&file, &e))?;
            let items: Vec<SavedQuery> =
                serde_json::from_str(&raw).map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            for sq in &items {
                service.save_query("cli", &sq.name, &sq.description, &sq.query_text, &sq.tags)?;
            }
            writeln!(out, "Imported {} queries", items.len())
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
    }
}

fn handle_schema_cmd(
    service: &LogforgeService,
    cmd: SchemaCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        SchemaCmd::Parser { action } => match action {
            SchemaParserCmd::List => {
                let names: Vec<&str> = ParserKind::ALL.iter().map(|p| p.as_str()).collect();
                print_item(out, fmt, &names, &names.join(", "))
            }
            SchemaParserCmd::Show { name } => {
                let pk = ParserKind::parse(&name).ok_or_else(|| LogforgeError::NotFound {
                    kind: "parser",
                    id: name.clone(),
                })?;
                let mappings = service.list_field_mappings(Some(pk))?;
                print_item(
                    out,
                    fmt,
                    &mappings,
                    &format!(
                        "Parser '{}' ({} custom mappings)",
                        pk.as_str(),
                        mappings.len()
                    ),
                )
            }
            SchemaParserCmd::Test { line, parser } => {
                let pk = match parser {
                    Some(p) => Some(ParserKind::parse(&p).ok_or_else(|| {
                        LogforgeError::validation(
                            "parser",
                            "unknown parser",
                            "Check `schema parser list`.",
                        )
                    })?),
                    None => None,
                };
                let (guess, previews) = service.test_parser_lines(pk, &[line.as_str()])?;
                match &previews[0] {
                    Ok(draft) => print_item(
                        out,
                        fmt,
                        draft,
                        &format!(
                            "Parsed OK ({}, confidence={:.2}): ts={} host={:?} msg={}",
                            guess.parser.as_str(),
                            guess.confidence,
                            draft.event_ts.to_rfc3339(),
                            draft.host,
                            draft.message
                        ),
                    ),
                    Err(reason) => Err(LogforgeError::Parse {
                        parser: guess.parser.as_str().to_string(),
                        reason: reason.clone(),
                    }),
                }
            }
        },
    }
}

fn handle_rule_cmd(
    service: &LogforgeService,
    cmd: RuleCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        RuleCmd::Add {
            name,
            query,
            severity,
            threshold,
            window,
            key,
            description,
        } => {
            let sev = Severity::parse(&severity).ok_or_else(|| {
                LogforgeError::validation(
                    "severity",
                    "unknown severity",
                    "Use critical, high, medium, low, or informational.",
                )
            })?;
            let rule = DetectionRule {
                id: 0,
                name,
                description,
                severity: sev,
                logic: RuleKind::Threshold {
                    query,
                    group_key: key,
                    threshold,
                    window_seconds: window,
                },
                suppression_seconds: 300,
                enabled: true,
                tags: Vec::new(),
                attack_techniques: Vec::new(),
                author: "local-analyst".to_string(),
                version: 1,
                is_demo: false,
                updated_at: service.now(),
            };
            let saved = service.upsert_rule("cli", &rule)?;
            print_item(
                out,
                fmt,
                &saved,
                &format!("Saved rule #{} '{}'", saved.id, saved.name),
            )
        }
        RuleCmd::Edit {
            id,
            threshold,
            window,
            severity,
        } => {
            let mut rule = service.get_rule(id)?;
            if let Some(sev_str) = severity {
                rule.severity = Severity::parse(&sev_str).ok_or_else(|| {
                    LogforgeError::validation(
                        "severity",
                        "unknown severity",
                        "Use critical..informational.",
                    )
                })?;
            }
            if let RuleKind::Threshold {
                threshold: ref mut th,
                window_seconds: ref mut win,
                ..
            } = rule.logic
            {
                if let Some(new_th) = threshold {
                    *th = new_th;
                }
                if let Some(new_w) = window {
                    *win = new_w;
                }
            }
            let saved = service.upsert_rule("cli", &rule)?;
            print_item(
                out,
                fmt,
                &saved,
                &format!("Updated rule #{} to version {}", saved.id, saved.version),
            )
        }
        RuleCmd::Test { id, limit } => {
            let hits = service.test_rule_dry_run(id, limit)?;
            print_item(
                out,
                fmt,
                &hits,
                &format!("Dry-run produced {} hypothetical firing(s)", hits.len()),
            )
        }
        RuleCmd::Enable { id } => {
            service.set_rule_enabled("cli", id, true)?;
            writeln!(out, "Enabled rule #{id}").map_err(|e| LogforgeError::io("stdout", &e))
        }
        RuleCmd::Disable { id } => {
            service.set_rule_enabled("cli", id, false)?;
            writeln!(out, "Disabled rule #{id}").map_err(|e| LogforgeError::io("stdout", &e))
        }
        RuleCmd::List => {
            let rules = service.list_rules()?;
            match fmt {
                OutputFormat::Json => write_json(out, &rules),
                OutputFormat::Csv => {
                    let rows: Vec<[String; 5]> = rules
                        .iter()
                        .map(|r| {
                            [
                                r.id.to_string(),
                                r.name.clone(),
                                r.severity.as_str().to_string(),
                                r.logic.kind_name().to_string(),
                                r.enabled.to_string(),
                            ]
                        })
                        .collect();
                    write_csv_matrix(out, &["id", "name", "severity", "kind", "enabled"], &rows)
                }
                OutputFormat::Table => {
                    for r in rules {
                        writeln!(
                            out,
                            "#{} [{}] {} ({}) v{} enabled={}",
                            r.id,
                            r.severity.as_str(),
                            r.name,
                            r.logic.kind_name(),
                            r.version,
                            r.enabled
                        )
                        .map_err(|e| LogforgeError::io("stdout", &e))?;
                    }
                    Ok(())
                }
            }
        }
        RuleCmd::Export { file } => {
            let pack = service.export_rule_pack()?;
            let json =
                serde_json::to_string_pretty(&pack).map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            std::fs::write(&file, json).map_err(|e| LogforgeError::io(&file, &e))?;
            writeln!(
                out,
                "Exported {} rules to {}",
                pack.rules.len(),
                file.display()
            )
            .map_err(|e| LogforgeError::io("stdout", &e))
        }
        RuleCmd::Import { file, dry_run } => {
            let raw = std::fs::read_to_string(&file).map_err(|e| LogforgeError::io(&file, &e))?;
            let pack: RulePack =
                serde_json::from_str(&raw).map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            let diff = if dry_run {
                service.preview_rule_pack_import(&pack)?
            } else {
                service.import_rule_pack("cli", &pack)?
            };
            print_item(
                out,
                fmt,
                &diff,
                &format!(
                    "Rule pack diff: added={} modified={} unchanged={}",
                    diff.added.len(),
                    diff.modified.len(),
                    diff.unchanged.len()
                ),
            )
        }
        RuleCmd::History { id } => {
            let hist = service.list_rule_history(id)?;
            print_item(
                out,
                fmt,
                &hist,
                &format!("Rule #{id} has {} recorded version(s)", hist.len()),
            )
        }
    }
}

fn handle_alert_cmd(
    service: &LogforgeService,
    cmd: AlertCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        AlertCmd::List { status } => {
            let st = match status {
                Some(s) => Some(AlertStatus::parse(&s).ok_or_else(|| {
                    LogforgeError::validation(
                        "status",
                        "unknown alert status",
                        "Use new, acknowledged, linked_to_case, or closed.",
                    )
                })?),
                None => None,
            };
            let alerts = service.list_alerts(st)?;
            match fmt {
                OutputFormat::Json => write_json(out, &alerts),
                OutputFormat::Csv => {
                    let s = service.export_alerts_view(&alerts)?;
                    write!(out, "{s}").map_err(|e| LogforgeError::io("stdout", &e))
                }
                OutputFormat::Table => {
                    for a in alerts {
                        let demo = if a.is_demo { "[DEMO] " } else { "" };
                        writeln!(
                            out,
                            "#{} [{}] {} {demo}{} key={} count={}",
                            a.id,
                            a.severity.as_str(),
                            a.status.as_str(),
                            a.rule_name,
                            a.group_key,
                            a.hit_count
                        )
                        .map_err(|e| LogforgeError::io("stdout", &e))?;
                    }
                    Ok(())
                }
            }
        }
        AlertCmd::Show { id } => {
            let detail = service.get_alert(id)?;
            print_item(
                out,
                fmt,
                &detail,
                &format!(
                    "Alert #{}: {} [{}] ({} events, {} notes)",
                    detail.0.id,
                    detail.0.rule_name,
                    detail.0.status.as_str(),
                    detail.1.len(),
                    detail.2.len()
                ),
            )
        }
        AlertCmd::Ack { ids } => {
            let n = service.acknowledge_alerts("cli", &ids)?;
            writeln!(out, "Acknowledged {n} alert(s)").map_err(|e| LogforgeError::io("stdout", &e))
        }
        AlertCmd::Close { ids, reason } => {
            let n = service.close_alerts("cli", &ids, &reason)?;
            writeln!(out, "Closed {n} alert(s)").map_err(|e| LogforgeError::io("stdout", &e))
        }
        AlertCmd::Assign { id, to } => {
            service.assign_alert("cli", id, &to)?;
            writeln!(out, "Assigned alert #{id} to {to}")
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
        AlertCmd::Note { id, text } => {
            let note = service.add_alert_note("cli", id, &text)?;
            print_item(
                out,
                fmt,
                &note,
                &format!("Added note #{} to alert #{id}", note.id),
            )
        }
        AlertCmd::LinkCase { alert_id, case_id } => {
            service.link_alert_to_case("cli", case_id, alert_id)?;
            writeln!(out, "Linked alert #{alert_id} to case #{case_id}")
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
    }
}

fn handle_case_cmd(
    service: &LogforgeService,
    cmd: CaseCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        CaseCmd::Create {
            title,
            severity,
            owner,
        } => {
            let sev = Severity::parse(&severity).ok_or_else(|| {
                LogforgeError::validation(
                    "severity",
                    "unknown severity",
                    "Use critical..informational.",
                )
            })?;
            let c = service.create_case("cli", &title, sev, owner.as_deref(), &[])?;
            print_item(
                out,
                fmt,
                &c,
                &format!("Created case #{} '{}'", c.id, c.title),
            )
        }
        CaseCmd::List => {
            let cases = service.list_cases()?;
            print_item(out, fmt, &cases, &format!("{} case(s)", cases.len()))
        }
        CaseCmd::Show { id } => {
            let c = service.get_case(id)?;
            print_item(
                out,
                fmt,
                &c,
                &format!(
                    "Case #{}: {} [{}] ({} timeline entries)",
                    c.id,
                    c.title,
                    c.status.as_str(),
                    c.timeline.len()
                ),
            )
        }
        CaseCmd::Note { id, text } => {
            let n = service.add_case_note("cli", id, &text)?;
            print_item(out, fmt, &n, &format!("Added note #{} to case #{id}", n.id))
        }
        CaseCmd::Task { id, add, complete } => {
            if let Some(title) = add {
                let t = service.add_case_task("cli", id, &title)?;
                return print_item(out, fmt, &t, &format!("Added task #{}", t.id));
            }
            if let Some(task_id) = complete {
                service.set_case_task_completed("cli", task_id, true)?;
                return writeln!(out, "Completed task #{task_id}")
                    .map_err(|e| LogforgeError::io("stdout", &e));
            }
            let c = service.get_case(id)?;
            print_item(out, fmt, &c.tasks, &format!("{} task(s)", c.tasks.len()))
        }
        CaseCmd::Export {
            id,
            report_format,
            out: out_file,
        } => {
            let ef = ExportFormat::parse(&report_format)?;
            let rendered = service.export_case(id, ef)?;
            if let Some(path) = out_file {
                std::fs::write(&path, &rendered).map_err(|e| LogforgeError::io(&path, &e))?;
                writeln!(out, "Exported case #{id} to {}", path.display())
                    .map_err(|e| LogforgeError::io("stdout", &e))
            } else {
                write!(out, "{rendered}").map_err(|e| LogforgeError::io("stdout", &e))
            }
        }
    }
}

fn handle_dashboard_cmd(
    service: &LogforgeService,
    cmd: DashboardCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        DashboardCmd::List => {
            let list = service.list_dashboards()?;
            print_item(out, fmt, &list, &format!("{} dashboard(s)", list.len()))
        }
        DashboardCmd::Show { name } => {
            let d = service.get_dashboard(&name)?;
            print_item(
                out,
                fmt,
                &d,
                &format!("Dashboard '{}' ({} panels)", d.name, d.panels.len()),
            )
        }
        DashboardCmd::Export { name, out: path } => {
            let json = service.export_dashboard(&name)?;
            if let Some(p) = path {
                std::fs::write(&p, &json).map_err(|e| LogforgeError::io(&p, &e))?;
                writeln!(out, "Exported dashboard '{}' to {}", name, p.display())
                    .map_err(|e| LogforgeError::io("stdout", &e))
            } else {
                writeln!(out, "{json}").map_err(|e| LogforgeError::io("stdout", &e))
            }
        }
    }
}

fn handle_retention_cmd(
    service: &LogforgeService,
    cmd: RetentionCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        RetentionCmd::Set {
            group,
            max_age_days,
            max_events,
            max_bytes,
        } => {
            let pol = service.set_retention_policy(
                "cli",
                &RetentionPolicy {
                    id: 0,
                    source_group: group,
                    max_age_days,
                    max_events,
                    max_bytes,
                    schedule_minutes: 60,
                    enabled: true,
                },
            )?;
            print_item(
                out,
                fmt,
                &pol,
                &format!("Updated retention policy for '{}'", pol.source_group),
            )
        }
        RetentionCmd::Show => {
            let policies = service.list_retention_policies()?;
            print_item(
                out,
                fmt,
                &policies,
                &format!("{} retention policies", policies.len()),
            )
        }
        RetentionCmd::Run { dry_run } => {
            let rep = service.run_retention("cli", dry_run)?;
            print_item(
                out,
                fmt,
                &rep,
                &format!(
                    "Retention (dry_run={}): {} candidate events (~{} bytes), {} deleted",
                    rep.dry_run,
                    rep.event_ids.len(),
                    rep.estimated_bytes_freed,
                    rep.deleted_count
                ),
            )
        }
    }
}

fn handle_storage_cmd(
    service: &LogforgeService,
    cmd: StorageCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        StorageCmd::Show => {
            let b = service.storage_breakdown()?;
            print_item(
                out,
                fmt,
                &b,
                &format!(
                    "Database={} bytes Freelist={} bytes Events={} Alerts={} Cases={} Audit={}",
                    b.database_bytes,
                    b.freelist_bytes,
                    b.events_count,
                    b.alerts_count,
                    b.cases_count,
                    b.audit_count
                ),
            )
        }
        StorageCmd::Vacuum => {
            service.storage_vacuum("cli")?;
            writeln!(out, "SQLite VACUUM completed").map_err(|e| LogforgeError::io("stdout", &e))
        }
        StorageCmd::Check => {
            let status = service.storage_integrity_check()?;
            writeln!(out, "Integrity check: {status}").map_err(|e| LogforgeError::io("stdout", &e))
        }
    }
}

fn handle_notifier_cmd(
    service: &LogforgeService,
    cmd: NotifierCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        NotifierCmd::Status => {
            let st = service.notifier_status();
            print_item(
                out,
                fmt,
                &st,
                &format!(
                    "Notifier installed={} ({})",
                    st.installed,
                    st.autostart_path.display()
                ),
            )
        }
        NotifierCmd::Install => {
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("logforge"));
            let st = service.notifier_install("cli", &exe)?;
            print_item(
                out,
                fmt,
                &st,
                &format!(
                    "Installed user autostart at {}",
                    st.autostart_path.display()
                ),
            )
        }
        NotifierCmd::Uninstall => {
            let st = service.notifier_uninstall("cli")?;
            print_item(out, fmt, &st, "Removed user autostart entry")
        }
        NotifierCmd::Run { once } => {
            loop {
                let unread = service.list_notifications(true)?;
                for item in unread {
                    let _ = logforge_notify::dispatch_desktop_banner(&item);
                    let _ = service.mark_notification_read(item.id);
                }
                if once {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
            writeln!(out, "Notifier poll pass completed")
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
    }
}

fn handle_audit_cmd(
    service: &LogforgeService,
    cmd: AuditCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        AuditCmd::Verify => {
            let verified = service.verify_audit()?;
            let payload = serde_json::json!({ "status": "ok", "verified_rows": verified });
            print_item(
                out,
                fmt,
                &payload,
                &format!("Audit chain OK ({verified} verified rows)"),
            )
        }
        AuditCmd::Show { limit } => {
            let rows = service.list_audit(limit)?;
            print_item(out, fmt, &rows, &format!("{} audit entries", rows.len()))
        }
    }
}

fn handle_config_cmd(
    service: &LogforgeService,
    cmd: ConfigCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    match cmd {
        ConfigCmd::List => {
            let cfg = service.get_config()?;
            print_item(
                out,
                fmt,
                &cfg,
                &format!(
                    "theme={} queue_capacity={} drop_policy={} tz={}",
                    cfg.theme.as_str(),
                    cfg.queue_capacity,
                    cfg.drop_policy.as_str(),
                    cfg.default_timezone
                ),
            )
        }
        ConfigCmd::Get { key } => {
            let cfg = service.get_config()?;
            let val = serde_json::to_value(&cfg).map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })?;
            let found = val.get(&key).ok_or_else(|| LogforgeError::NotFound {
                kind: "config_key",
                id: key.clone(),
            })?;
            writeln!(out, "{found}").map_err(|e| LogforgeError::io("stdout", &e))
        }
        ConfigCmd::Set { key, value } => {
            let mut cfg = service.get_config()?;
            match key.as_str() {
                "theme" => cfg.theme = ThemeChoice::parse(&value)?,
                "drop_policy" => cfg.drop_policy = DropPolicy::parse(&value)?,
                "queue_capacity" => {
                    cfg.queue_capacity = value.parse().map_err(|_| {
                        LogforgeError::validation(
                            "queue_capacity",
                            "must be an integer",
                            "Provide 1..=1000000.",
                        )
                    })?;
                }
                "text_scale_percent" => {
                    cfg.text_scale_percent = value.parse().map_err(|_| {
                        LogforgeError::validation(
                            "text_scale_percent",
                            "must be 100..=200",
                            "Provide 100..=200.",
                        )
                    })?;
                }
                "default_timezone" => cfg.default_timezone = value,
                "reduced_motion" => {
                    cfg.reduced_motion = value.eq_ignore_ascii_case("true") || value == "1"
                }
                other => {
                    return Err(LogforgeError::NotFound {
                        kind: "config_key",
                        id: other.to_string(),
                    });
                }
            }
            let updated = service.update_config("cli", cfg)?;
            print_item(out, fmt, &updated, &format!("Updated '{key}'"))
        }
        ConfigCmd::Theme { choice } => {
            let mut cfg = service.get_config()?;
            cfg.theme = ThemeChoice::parse(&choice)?;
            let updated = service.update_config("cli", cfg)?;
            print_item(
                out,
                fmt,
                &updated,
                &format!("Active theme set to {}", updated.theme.as_str()),
            )
        }
        ConfigCmd::Export { file } => {
            let bundle = service.export_settings_bundle()?;
            let json = serde_json::to_string_pretty(&bundle).map_err(|e| {
                LogforgeError::Serialization {
                    context: e.to_string(),
                }
            })?;
            std::fs::write(&file, json).map_err(|e| LogforgeError::io(&file, &e))?;
            writeln!(out, "Exported settings bundle to {}", file.display())
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
        ConfigCmd::Import { file } => {
            let raw = std::fs::read_to_string(&file).map_err(|e| LogforgeError::io(&file, &e))?;
            let bundle: SettingsBundle =
                serde_json::from_str(&raw).map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            service.import_settings_bundle("cli", bundle)?;
            writeln!(out, "Imported settings bundle from {}", file.display())
                .map_err(|e| LogforgeError::io("stdout", &e))
        }
    }
}

fn print_item<T: Serialize>(
    out: &mut impl Write,
    fmt: OutputFormat,
    value: &T,
    table_summary: &str,
) -> Result<()> {
    match fmt {
        OutputFormat::Json => write_json(out, value),
        OutputFormat::Csv => write_single_row_csv(out, &["summary"], &[table_summary.to_string()]),
        OutputFormat::Table => {
            writeln!(out, "{table_summary}").map_err(|e| LogforgeError::io("stdout", &e))
        }
    }
}

fn write_json<T: Serialize>(out: &mut impl Write, value: &T) -> Result<()> {
    let s = serde_json::to_string_pretty(value).map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })?;
    writeln!(out, "{s}").map_err(|e| LogforgeError::io("stdout", &e))
}

fn write_single_row_csv(out: &mut impl Write, headers: &[&str], values: &[String]) -> Result<()> {
    let mut wtr = WriterBuilder::new().from_writer(Vec::new());
    wtr.write_record(headers)
        .map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        })?;
    wtr.write_record(values)
        .map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        })?;
    let bytes = wtr.into_inner().map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })?;
    out.write_all(&bytes)
        .map_err(|e| LogforgeError::io("stdout", &e))
}

fn write_csv_matrix<const N: usize>(
    out: &mut impl Write,
    headers: &[&str; N],
    rows: &[[String; N]],
) -> Result<()> {
    let mut wtr = WriterBuilder::new().from_writer(Vec::new());
    wtr.write_record(headers)
        .map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        })?;
    for r in rows {
        wtr.write_record(r)
            .map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })?;
    }
    let bytes = wtr.into_inner().map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })?;
    out.write_all(&bytes)
        .map_err(|e| LogforgeError::io("stdout", &e))
}
