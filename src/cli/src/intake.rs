use super::*;

pub(crate) fn handle_source_cmd(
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

pub(crate) fn handle_ingest_cmd(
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

pub(crate) fn handle_query_cmd(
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

pub(crate) fn handle_schema_cmd(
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
