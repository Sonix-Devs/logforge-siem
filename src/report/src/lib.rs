//! Investigation case reports, search result exports, and dashboard exports in Markdown, HTML, JSON, and CSV.
//! Every rendered field originates strictly from normalized database records (already redacted at ingest).

use csv::WriterBuilder;
use logforge_core::{Alert, CaseRecord, Dashboard, LogforgeError, NormalizedEvent, Result};

/// Supported case report and table export formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Markdown,
    Html,
    Json,
    Csv,
}

impl ExportFormat {
    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "md" | "markdown" => Ok(Self::Markdown),
            "html" => Ok(Self::Html),
            "json" => Ok(Self::Json),
            "csv" => Ok(Self::Csv),
            other => Err(LogforgeError::validation(
                "export.format",
                format!("unsupported format '{other}'"),
                "Use 'markdown', 'html', 'json', or 'csv'.",
            )),
        }
    }
}

/// Renders a complete case report containing every timeline entry and strictly database-backed attributes.
pub fn render_case_report(case: &CaseRecord, format: ExportFormat) -> Result<String> {
    match format {
        ExportFormat::Json => {
            serde_json::to_string_pretty(case).map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })
        }
        ExportFormat::Csv => {
            let mut wtr = WriterBuilder::new().from_writer(Vec::new());
            wtr.write_record([
                "case_id",
                "timestamp",
                "entry_kind",
                "reference_id",
                "summary",
            ])
            .map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })?;
            for entry in &case.timeline {
                wtr.write_record([
                    case.id.to_string(),
                    entry.timestamp.to_rfc3339(),
                    entry.kind.clone(),
                    entry.reference_id.to_string(),
                    entry.summary.clone(),
                ])
                .map_err(|e| LogforgeError::Serialization {
                    context: e.to_string(),
                })?;
            }
            let bytes = wtr.into_inner().map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })?;
            String::from_utf8(bytes).map_err(|e| LogforgeError::Serialization {
                context: e.to_string(),
            })
        }
        ExportFormat::Markdown => {
            let mut out = String::new();
            let demo_badge = if case.is_demo { " [DEMO DATA]" } else { "" };
            out.push_str(&format!(
                "# Case #{}: {}{}\n\n",
                case.id, case.title, demo_badge
            ));
            out.push_str(&format!("- Severity: {}\n", case.severity.label()));
            out.push_str(&format!("- Status: {}\n", case.status.as_str()));
            out.push_str(&format!(
                "- Owner: {}\n",
                case.owner.as_deref().unwrap_or("unassigned")
            ));
            out.push_str(&format!("- Created: {}\n", case.created_at.to_rfc3339()));
            out.push_str(&format!("- Updated: {}\n\n", case.updated_at.to_rfc3339()));

            out.push_str("## Checklist\n\n");
            if case.tasks.is_empty() {
                out.push_str("No tasks recorded.\n\n");
            } else {
                for task in &case.tasks {
                    let mark = if task.completed { "x" } else { " " };
                    out.push_str(&format!("- [{mark}] {}\n", task.title));
                }
                out.push('\n');
            }

            out.push_str("## Timeline\n\n");
            out.push_str("| Timestamp (UTC) | Kind | Ref | Summary |\n");
            out.push_str("|---|---|---|---|\n");
            for item in &case.timeline {
                let safe_summary = item.summary.replace('|', "\\|").replace('\n', " ");
                out.push_str(&format!(
                    "| {} | {} | {} | {} |\n",
                    item.timestamp.to_rfc3339(),
                    item.kind,
                    item.reference_id,
                    safe_summary
                ));
            }
            Ok(out)
        }
        ExportFormat::Html => {
            let mut html = String::new();
            let demo_badge = if case.is_demo { " [DEMO DATA]" } else { "" };
            html.push_str("<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">");
            html.push_str(&format!(
                "<title>Case #{}: {}</title>",
                case.id,
                escape_html(&case.title)
            ));
            html.push_str("<style>body{font-family:sans-serif;background:#F6F7FA;color:#0B0F14;padding:24px}main{background:#FFFFFF;border:1px solid #E0E3EF;border-radius:8px;padding:24px}table{width:100%;border-collapse:collapse;margin-top:16px}th,td{border:1px solid #E0E3EF;padding:8px;text-align:left;font-variant-numeric:tabular-nums}th{background:#1E3A8A;color:#FFFFFF}</style></head><body><main>");
            html.push_str(&format!(
                "<h1>Case #{}: {}{}</h1>",
                case.id,
                escape_html(&case.title),
                demo_badge
            ));
            html.push_str(&format!(
                "<p><strong>Severity:</strong> {} | <strong>Status:</strong> {} | <strong>Owner:</strong> {}</p>",
                escape_html(case.severity.label()),
                escape_html(case.status.as_str()),
                escape_html(case.owner.as_deref().unwrap_or("unassigned"))
            ));
            html.push_str("<h2>Timeline</h2><table><thead><tr><th>Timestamp (UTC)</th><th>Kind</th><th>Ref</th><th>Summary</th></tr></thead><tbody>");
            for entry in &case.timeline {
                html.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    escape_html(&entry.timestamp.to_rfc3339()),
                    escape_html(&entry.kind),
                    entry.reference_id,
                    escape_html(&entry.summary)
                ));
            }
            html.push_str("</tbody></table></main></body></html>");
            Ok(html)
        }
    }
}

/// Exports normalized events as JSON or CSV.
pub fn export_events(events: &[NormalizedEvent], csv_mode: bool) -> Result<String> {
    if !csv_mode {
        return serde_json::to_string_pretty(events).map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        });
    }
    let mut wtr = WriterBuilder::new().from_writer(Vec::new());
    wtr.write_record([
        "id",
        "event_ts",
        "severity",
        "host",
        "user",
        "src_ip",
        "dst_ip",
        "action",
        "outcome",
        "redacted",
        "duplicate_count",
        "demo",
        "message",
    ])
    .map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })?;
    for ev in events {
        wtr.write_record([
            ev.id.to_string(),
            ev.event_ts.to_rfc3339(),
            ev.severity.as_str().to_string(),
            ev.host.clone().unwrap_or_default(),
            ev.user.clone().unwrap_or_default(),
            ev.src_ip.clone().unwrap_or_default(),
            ev.dst_ip.clone().unwrap_or_default(),
            ev.action.clone().unwrap_or_default(),
            ev.outcome.clone().unwrap_or_default(),
            ev.redacted.to_string(),
            ev.duplicate_count.to_string(),
            ev.is_demo.to_string(),
            ev.message.clone(),
        ])
        .map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        })?;
    }
    let bytes = wtr.into_inner().map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })?;
    String::from_utf8(bytes).map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })
}

pub fn export_alerts_csv(alerts: &[Alert]) -> Result<String> {
    let mut wtr = WriterBuilder::new().from_writer(Vec::new());
    wtr.write_record([
        "id",
        "rule_name",
        "severity",
        "status",
        "group_key",
        "hit_count",
        "first_seen_at",
        "last_seen_at",
        "demo",
    ])
    .map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })?;
    for a in alerts {
        wtr.write_record([
            a.id.to_string(),
            a.rule_name.clone(),
            a.severity.as_str().to_string(),
            a.status.as_str().to_string(),
            a.group_key.clone(),
            a.hit_count.to_string(),
            a.first_seen_at.to_rfc3339(),
            a.last_seen_at.to_rfc3339(),
            a.is_demo.to_string(),
        ])
        .map_err(|e| LogforgeError::Serialization {
            context: e.to_string(),
        })?;
    }
    let bytes = wtr.into_inner().map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })?;
    String::from_utf8(bytes).map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })
}

pub fn export_dashboard_json(dashboard: &Dashboard) -> Result<String> {
    serde_json::to_string_pretty(dashboard).map_err(|e| LogforgeError::Serialization {
        context: e.to_string(),
    })
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
