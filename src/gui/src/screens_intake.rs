use super::*;

impl GuiApp {
    pub(crate) fn render_overview(&self, canvas: &mut Canvas, area: Rect) {
        let Ok(ov) = self.service.overview() else {
            draw_screen_state_overlay(
                canvas,
                area,
                &ScreenLoadState::Error {
                    message: "Unable to read overview snapshot".to_string(),
                    fix: "Run `logforge storage check`.".to_string(),
                },
                &self.theme,
            );
            return;
        };

        if ov.total_events == 0 {
            draw_screen_state_overlay(
                canvas,
                area,
                &ScreenLoadState::Empty {
                    next_step:
                        "Run `logforge demo load` or drag a log file onto this window to start."
                            .to_string(),
                },
                &self.theme,
            );
            return;
        }

        let tile_w = ((area.w - 36) / 4).max(140);
        draw_stat_tile(
            canvas,
            Rect::new(area.x, area.y, tile_w, 76),
            "Events (Last 24h)",
            &ov.events_last_24h.to_string(),
            &format!("Total stored: {}", ov.total_events),
            false,
            &self.theme,
        );
        draw_stat_tile(
            canvas,
            Rect::new(area.x + tile_w + 12, area.y, tile_w, 76),
            "Open Alerts",
            &ov.open_alerts.to_string(),
            "Click Alerts (Alt+7) to triage",
            ov.open_alerts > 0,
            &self.theme,
        );
        draw_stat_tile(
            canvas,
            Rect::new(area.x + (tile_w + 12) * 2, area.y, tile_w, 76),
            "Active Cases",
            &ov.open_cases.to_string(),
            &format!(
                "Malformed: {} | Drops: {}",
                ov.malformed_total, ov.dropped_total
            ),
            false,
            &self.theme,
        );
        draw_stat_tile(
            canvas,
            Rect::new(area.x + (tile_w + 12) * 3, area.y, tile_w, 76),
            "SQLite Storage",
            &format!("{} KB", ov.database_bytes / 1024),
            &format!("Quiet sources: {}", ov.quiet_sources.len()),
            false,
            &self.theme,
        );

        let chart_w = ((area.w - 16) * 2 / 3).max(240);
        let vals: Vec<f64> = ov.events_over_time.iter().map(|b| b.count as f64).collect();
        let series = vec![ChartSeries {
            name: "Events".to_string(),
            values: if vals.is_empty() { vec![0.0] } else { vals },
            color: None,
            highlighted: false,
        }];
        render_line_chart(
            canvas,
            Rect::new(area.x, area.y + 92, chart_w, 220),
            "Events Over Time",
            "Last 24 hours (5m buckets, UTC)",
            &series,
            None,
            None,
            &self.theme,
        );

        let ring_parts: Vec<(String, u64, Rgba)> = ov
            .alerts_by_severity
            .iter()
            .map(|f| {
                let sev = Severity::parse(&f.value).unwrap_or(Severity::Medium);
                (
                    sev.label().to_string(),
                    f.count,
                    SeverityPalette::color(sev, self.theme.is_dark),
                )
            })
            .collect();
        render_ring_chart(
            canvas,
            Rect::new(
                area.x + chart_w + 16,
                area.y + 92,
                area.w - chart_w - 16,
                220,
            ),
            "Open Alerts by Severity",
            "Active queue",
            &ring_parts,
            &self.theme,
        );

        let half_w = ((area.w - 16) / 2).max(200);
        let host_bars: Vec<(String, u64, Option<Rgba>)> = ov
            .top_hosts
            .iter()
            .enumerate()
            .map(|(i, f)| {
                (
                    f.value.clone(),
                    f.count,
                    Some(CategoricalPalette::color_at(i, self.theme.is_dark)),
                )
            })
            .collect();
        render_sorted_horizontal_bar_chart(
            canvas,
            Rect::new(area.x, area.y + 328, half_w, (area.h - 328).max(160)),
            "Top Hosts",
            "Sorted event volume by host",
            &host_bars,
            &self.theme,
        );

        let src_bars: Vec<(String, u64, Option<Rgba>)> = ov
            .top_sources
            .iter()
            .enumerate()
            .map(|(i, f)| {
                (
                    f.value.clone(),
                    f.count,
                    Some(CategoricalPalette::color_at(
                        (i + 2) % 8,
                        self.theme.is_dark,
                    )),
                )
            })
            .collect();
        render_sorted_horizontal_bar_chart(
            canvas,
            Rect::new(
                area.x + half_w + 16,
                area.y + 328,
                area.w - half_w - 16,
                (area.h - 328).max(160),
            ),
            "Top Sources",
            "Sorted event volume by source",
            &src_bars,
            &self.theme,
        );
    }

    pub(crate) fn render_search(&self, canvas: &mut Canvas, area: Rect) {
        let field = Rect::new(area.x, area.y + 14, area.w - 220, 30);
        self.register_focus_region("search", field);
        draw_text_input(
            canvas,
            field,
            "Search Query (field:value, AND/OR/NOT, CIDR, FTS5)",
            &self.search_input,
            self.search_editing,
            &self.theme,
        );
        draw_select(
            canvas,
            Rect::new(area.x + area.w - 208, area.y + 14, 208, 30),
            "Timezone",
            &self.config.default_timezone,
            false,
            &self.theme,
        );
        let suggestions = logforge_query::suggest_completions(&self.search_input);
        if !suggestions.is_empty() {
            let hint = format!(
                "Suggestions: {}",
                suggestions
                    .into_iter()
                    .take(5)
                    .collect::<Vec<_>>()
                    .join("  ")
            );
            canvas.draw_text(area.x + 360, area.y, &hint, self.theme.text_on_base, 1);
        }

        match self.service.search(
            &self.search_input,
            None,
            None,
            Some(&self.config.default_timezone),
            200,
            0,
        ) {
            Err(e) => {
                draw_screen_state_overlay(
                    canvas,
                    Rect::new(area.x, area.y + 54, area.w, area.h - 54),
                    &ScreenLoadState::Error {
                        message: e.to_string(),
                        fix: e.fix_hint().to_string(),
                    },
                    &self.theme,
                );
            }
            Ok(resp) => {
                let bars: Vec<(String, u64, Option<Rgba>)> = resp
                    .histogram
                    .iter()
                    .take(36)
                    .map(|b| {
                        (
                            String::new(),
                            b.count,
                            Some(CategoricalPalette::color_at(0, self.theme.is_dark)),
                        )
                    })
                    .collect();
                render_bar_chart(
                    canvas,
                    Rect::new(area.x, area.y + 52, area.w, 128),
                    &format!("Matches Over Time ({} total)", resp.total_matches),
                    &format!(
                        "Brush / filter time window ({})",
                        self.config.default_timezone
                    ),
                    &bars,
                    None,
                    &self.theme,
                );

                let facet_w = (area.w / 5).clamp(140, 200);
                let facet_rect = Rect::new(area.x, area.y + 190, facet_w, area.h - 190);
                canvas.fill_rounded_rect(facet_rect, 8, self.theme.surface);
                canvas.stroke_rounded_rect(facet_rect, 8, self.theme.border);
                canvas.draw_text(
                    facet_rect.x + 10,
                    facet_rect.y + 10,
                    "Field Facets",
                    self.theme.text_on_surface,
                    1,
                );
                let mut fy = facet_rect.y + 30;
                for (hdr, list) in [
                    ("Top Hosts", &resp.top_hosts),
                    ("Top Users", &resp.top_users),
                    ("Severities", &resp.top_severities),
                ] {
                    if fy + 20 > facet_rect.y + facet_rect.h {
                        break;
                    }
                    canvas.draw_text(facet_rect.x + 10, fy, hdr, self.theme.text_on_surface, 1);
                    fy += 16;
                    for item in list.iter().take(4) {
                        if fy + 16 > facet_rect.y + facet_rect.h {
                            break;
                        }
                        canvas.draw_text_clipped(
                            facet_rect.x + 14,
                            fy,
                            &format!("{}: {}", item.value, item.count),
                            self.theme.text_on_surface,
                            1,
                            Rect::new(facet_rect.x + 10, fy, facet_rect.w - 16, 16),
                        );
                        fy += 15;
                    }
                    fy += 6;
                }

                let rem_w = (area.w - facet_w - 12).max(320);
                let table_w = (rem_w * 3 / 5).max(200);
                let table_x = area.x + facet_w + 12;
                let rows: Vec<Vec<String>> = resp
                    .events
                    .iter()
                    .map(|ev| {
                        let demo_tag = if ev.is_demo { "[DEMO] " } else { "" };
                        let red_tag = if ev.redacted { "[REDACTED] " } else { "" };
                        vec![
                            ev.event_ts.format("%H:%M:%S").to_string(),
                            ev.severity.label().to_string(),
                            ev.host.clone().unwrap_or_else(|| "-".to_string()),
                            ev.user.clone().unwrap_or_else(|| "-".to_string()),
                            format!("{demo_tag}{red_tag}{}", ev.message),
                        ]
                    })
                    .collect();
                let markers: Vec<Option<Rgba>> = resp
                    .events
                    .iter()
                    .map(|ev| Some(SeverityPalette::color(ev.severity, self.theme.is_dark)))
                    .collect();

                self.table.render(
                    canvas,
                    Rect::new(table_x, area.y + 190, table_w, area.h - 190),
                    &rows,
                    &markers,
                    "No matching events. Try `*` or `logforge demo load`.",
                    &self.theme,
                );

                let detail = Rect::new(
                    table_x + table_w + 12,
                    area.y + 190,
                    (rem_w - table_w - 12).max(120),
                    area.h - 190,
                );
                canvas.fill_rounded_rect(detail, 8, self.theme.surface);
                canvas.stroke_rounded_rect(detail, 8, self.theme.border);
                canvas.draw_text(
                    detail.x + 12,
                    detail.y + 12,
                    "Event Detail & Pivots",
                    self.theme.text_on_surface,
                    1,
                );
                if let Some(sel) = resp.events.get(self.table.selected_row) {
                    let _ = draw_severity_chip(
                        canvas,
                        detail.x + 12,
                        detail.y + 32,
                        sel.severity,
                        &self.theme,
                    );
                    let lines = [
                        format!("ID: #{} (dups: {})", sel.id, sel.duplicate_count),
                        format!("UTC: {}", sel.event_ts.to_rfc3339()),
                        format!("Host: {}", sel.host.as_deref().unwrap_or("-")),
                        format!("User: {}", sel.user.as_deref().unwrap_or("-")),
                        format!("Src IP: {}", sel.src_ip.as_deref().unwrap_or("-")),
                        format!("Redacted: {} {:?}", sel.redacted, sel.redacted_fields),
                        format!("Demo: {}", sel.is_demo),
                        "Pivots: [Same Host] [Same User] [Same IP]".to_string(),
                        format!("Raw: {}", sel.raw_line),
                    ];
                    for (i, l) in lines.iter().enumerate() {
                        canvas.draw_text_clipped(
                            detail.x + 12,
                            detail.y + 62 + i as i32 * 18,
                            l,
                            self.theme.text_on_surface,
                            1,
                            Rect::new(detail.x + 8, detail.y + 58, detail.w - 16, detail.h - 66),
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn render_saved_queries(&self, canvas: &mut Canvas, area: Rect) {
        let queries = self.service.list_saved_queries().unwrap_or_default();
        let rows: Vec<Vec<String>> = queries
            .iter()
            .map(|q| {
                vec![
                    q.name.clone(),
                    q.run_count.to_string(),
                    q.tags.join(","),
                    q.query_text.clone(),
                    q.description.clone(),
                ]
            })
            .collect();
        self.table.render(
            canvas,
            area,
            &rows,
            &vec![None; rows.len()],
            "No saved queries yet. Save one with `logforge query save`.",
            &self.theme,
        );
    }

    pub(crate) fn render_sources(&self, canvas: &mut Canvas, area: Rect) {
        let sources = self.service.list_sources().unwrap_or_default();
        let rows: Vec<Vec<String>> = sources
            .iter()
            .map(|s| {
                vec![
                    format!("{}{}", s.name, if s.is_demo { " [DEMO]" } else { "" }),
                    s.kind.as_str().to_string(),
                    s.parser.as_str().to_string(),
                    format!(
                        "lps={:.1} err={} drop={}",
                        s.lines_per_sec, s.error_count, s.dropped_count
                    ),
                    s.location.clone(),
                ]
            })
            .collect();
        self.table.render(
            canvas,
            area,
            &rows,
            &vec![Some(CategoricalPalette::color_at(0, self.theme.is_dark)); rows.len()],
            "No sources configured. Add a file or directory source.",
            &self.theme,
        );
    }

    pub(crate) fn render_schema(&self, canvas: &mut Canvas, area: Rect) {
        let mappings = self.service.list_field_mappings(None).unwrap_or_default();
        let mut rows: Vec<Vec<String>> = ParserKind::ALL
            .iter()
            .map(|p| {
                vec![
                    p.as_str().to_string(),
                    "built-in".to_string(),
                    "host,user,src_ip,dst_ip,action,outcome,severity".to_string(),
                    "active".to_string(),
                    "Preview & field mapper ready".to_string(),
                ]
            })
            .collect();
        for m in mappings {
            rows.push(vec![
                m.parser.as_str().to_string(),
                "custom-map".to_string(),
                m.raw_field,
                m.target_field,
                "mapped".to_string(),
            ]);
        }
        self.table.render(
            canvas,
            area,
            &rows,
            &vec![None; rows.len()],
            "No parsers",
            &self.theme,
        );
    }
}
