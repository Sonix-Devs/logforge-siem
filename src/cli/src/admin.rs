use super::*;
use logforge_service::SettingsBundle;
use logforge_ui::theme::Rgba;
use std::path::PathBuf;

pub(crate) fn handle_dashboard_cmd(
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

pub(crate) fn handle_retention_cmd(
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

pub(crate) fn handle_storage_cmd(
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

pub(crate) fn handle_notifier_cmd(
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

pub(crate) fn handle_audit_cmd(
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

pub(crate) fn handle_config_cmd(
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
        ConfigCmd::Icons { cmd } => handle_icon_cmd(service, cmd, fmt, out),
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

fn handle_icon_cmd(
    service: &LogforgeService,
    cmd: IconCmd,
    fmt: OutputFormat,
    out: &mut impl Write,
) -> Result<()> {
    let mut cfg = service.get_config()?;
    match cmd {
        IconCmd::Mode { mode } => {
            cfg.icons.mode = IconColorMode::parse(&mode).ok_or_else(|| {
                LogforgeError::validation(
                    "icons.mode",
                    "must be `monochrome` or `colourful`",
                    "Run `logforge config icons mode colourful`.",
                )
            })?;
            let updated = service.update_config("cli", cfg)?;
            print_item(
                out,
                fmt,
                &updated,
                &format!("Icon mode set to {}", updated.icons.mode.as_str()),
            )
        }
        IconCmd::Set { category, hex } => {
            let normalised = hex.trim();
            let normalised = if normalised.starts_with('#') {
                normalised.to_string()
            } else {
                format!("#{normalised}")
            };
            if Rgba::from_hex(&normalised).is_none() {
                return Err(LogforgeError::validation(
                    "icon_color",
                    "must be a #RRGGBB colour",
                    "Pass six hex digits, e.g. `#FF6B6B`.",
                ));
            }
            cfg.icons.set(&category, &normalised);
            cfg.icons.mode = IconColorMode::Colourful;
            let updated = service.update_config("cli", cfg)?;
            print_item(
                out,
                fmt,
                &updated,
                &format!("{category} icons now {normalised}"),
            )
        }
        IconCmd::Reset => {
            cfg.icons.overrides.clear();
            let updated = service.update_config("cli", cfg)?;
            print_item(
                out,
                fmt,
                &updated,
                "Icon colours reset to the defaults",
            )
        }
        IconCmd::Show => {
            let cfg = service.get_config()?;
            let mut lines = vec![format!("mode: {}", cfg.icons.mode.as_str())];
            // Report the dark-theme defaults; they are the reference table.
            let theme = logforge_ui::theme::ThemeTokens::dark();
            for (category, _) in logforge_ui::theme::IconColorDefaults::DARK {
                let colour = logforge_ui::theme::icon_color(&category, &theme, &cfg.icons);
                let source = if cfg.icons.overrides.contains_key(&category) {
                    "custom"
                } else {
                    "default"
                };
                lines.push(format!("{category}: {} ({source})", colour.to_hex()));
            }
            print_item(out, fmt, &cfg.icons, &lines.join("\n"))
        }
    }
}
