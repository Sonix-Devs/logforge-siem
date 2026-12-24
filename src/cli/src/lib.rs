use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use clap::CommandFactory;
use logforge_core::*;
use logforge_query::parse_time_expr;
use logforge_service::LogforgeService;
use std::io::Write;

mod admin;
mod args;
mod intake;
mod output;
pub mod timing;
mod triage;

pub use args::*;

use admin::*;
use intake::*;
use output::*;
use triage::*;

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

pub fn execute_cli(cli: Cli, out: &mut impl Write) -> Result<()> {
    let command = cli.command.unwrap_or(Commands::Gui);
    match &command {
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
            clap_complete::generate(*shell, &mut cmd, "logforge", out);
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

    match command {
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
        Commands::Tui { monochrome, frames } => match frames {
            Some(count) => logforge_tui::render_frames_headless(service, monochrome, count)?,
            None => logforge_tui::run_tui(service, monochrome)?,
        },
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
