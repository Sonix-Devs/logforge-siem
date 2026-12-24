use super::*;
use logforge_detect::RulePack;
use logforge_report::ExportFormat;

pub(crate) fn handle_rule_cmd(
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

pub(crate) fn handle_alert_cmd(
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

pub(crate) fn handle_case_cmd(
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
