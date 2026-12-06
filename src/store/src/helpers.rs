use super::*;

pub(crate) fn compute_audit_hash(
    id: i64,
    created_at: &str,
    actor: &str,
    action: &str,
    summary: &str,
    prev_hash: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(id.to_le_bytes());
    hasher.update(b"|");
    hasher.update(created_at.as_bytes());
    hasher.update(b"|");
    hasher.update(actor.as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(summary.as_bytes());
    hasher.update(b"|");
    hasher.update(prev_hash.as_bytes());
    hex::encode(hasher.finalize())
}

/// The two colours a newly created category gets: a dark and a light variant
/// of one golden-angle hue. There is no reserved brand hue any more, so the
/// sequence is a plain golden-angle walk from slot 0 onwards.
pub fn golden_angle_oklch_pair(slot: usize) -> (String, String) {
    let hue_deg = (slot as f64 * 137.5).rem_euclid(360.0);
    (
        oklch_to_hex(0.52, 0.14, hue_deg),
        oklch_to_hex(0.76, 0.13, hue_deg),
    )
}

fn oklch_to_hex(l: f64, c: f64, h_deg: f64) -> String {
    let rad = h_deg.to_radians();
    let a = c * rad.cos();
    let b = c * rad.sin();

    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548_0 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r_lin = 4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3;
    let g_lin = -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3;
    let b_lin = -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3;

    let to_srgb = |x: f64| -> u8 {
        let clamped = x.clamp(0.0, 1.0);
        let encoded = if clamped <= 0.003_130_8 {
            12.92 * clamped
        } else {
            1.055 * clamped.powf(1.0 / 2.4) - 0.055
        };
        (encoded.clamp(0.0, 1.0) * 255.0).round() as u8
    };

    format!(
        "#{:02X}{:02X}{:02X}",
        to_srgb(r_lin),
        to_srgb(g_lin),
        to_srgb(b_lin)
    )
}

pub(crate) fn map_sql_err(err: rusqlite::Error) -> LogforgeError {
    LogforgeError::storage(
        err.to_string(),
        "Run `logforge storage check` or verify unique constraints and field values.",
    )
}

pub(crate) fn parse_ts_utc(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| DateTime::<Utc>::from_timestamp(0, 0).expect("unix epoch"))
}

pub(crate) fn collect_rows<T, F>(rows: rusqlite::MappedRows<'_, F>) -> Result<Vec<T>>
where
    F: FnMut(&Row<'_>) -> rusqlite::Result<T>,
{
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(map_sql_err)?);
    }
    Ok(out)
}

pub(crate) fn map_source_row(r: &Row<'_>) -> rusqlite::Result<Source> {
    let kind_str: String = r.get(2)?;
    let parser_str: String = r.get(5)?;
    let tags_json: String = r.get(9)?;
    let last_event: Option<String> = r.get(12)?;
    let created_str: String = r.get(17)?;
    Ok(Source {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: SourceKind::parse(&kind_str).unwrap_or(SourceKind::FileBatch),
        location: r.get(3)?,
        glob_pattern: r.get(4)?,
        parser: ParserKind::parse(&parser_str).unwrap_or(ParserKind::JsonLines),
        timezone: r.get(6)?,
        rate_limit_lps: r.get::<_, i64>(7)?.max(1) as u32,
        enabled: r.get::<_, i64>(8)? != 0,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        source_group: r.get(10)?,
        is_demo: r.get::<_, i64>(11)? != 0,
        last_event_at: last_event.as_deref().map(parse_ts_utc),
        lines_per_sec: r.get(13)?,
        error_count: r.get::<_, i64>(14)?.max(0) as u64,
        dropped_count: r.get::<_, i64>(15)?.max(0) as u64,
        clock_skew_seconds: r.get(16)?,
        created_at: parse_ts_utc(&created_str),
    })
}

pub(crate) fn map_field_mapping_row(r: &Row<'_>) -> rusqlite::Result<FieldMapping> {
    let p_str: String = r.get(1)?;
    Ok(FieldMapping {
        id: r.get(0)?,
        parser: ParserKind::parse(&p_str).unwrap_or(ParserKind::JsonLines),
        raw_field: r.get(2)?,
        target_field: r.get(3)?,
    })
}

pub(crate) fn map_event_row(r: &Row<'_>) -> rusqlite::Result<NormalizedEvent> {
    let event_ts_str: String = r.get(2)?;
    let ingested_str: String = r.get(3)?;
    let sev_str: String = r.get(14)?;
    let fields_json: String = r.get(16)?;
    let redacted_json: String = r.get(19)?;
    Ok(NormalizedEvent {
        id: r.get(0)?,
        source_id: r.get(1)?,
        event_ts: parse_ts_utc(&event_ts_str),
        ingested_at: parse_ts_utc(&ingested_str),
        original_ts: r.get(4)?,
        host: r.get(5)?,
        user: r.get(6)?,
        src_ip: r.get(7)?,
        dst_ip: r.get(8)?,
        src_port: r.get::<_, Option<i64>>(9)?.map(|v| v as u16),
        dst_port: r.get::<_, Option<i64>>(10)?.map(|v| v as u16),
        action: r.get(11)?,
        outcome: r.get(12)?,
        process: r.get(13)?,
        severity: Severity::parse(&sev_str).unwrap_or(Severity::Informational),
        message: r.get(15)?,
        fields: serde_json::from_str(&fields_json).unwrap_or_default(),
        raw_line: r.get(17)?,
        redacted: r.get::<_, i64>(18)? != 0,
        redacted_fields: serde_json::from_str(&redacted_json).unwrap_or_default(),
        dedup_hash: r.get(20)?,
        duplicate_count: r.get::<_, i64>(21)?.max(0) as u64,
        is_demo: r.get::<_, i64>(22)? != 0,
    })
}

pub(crate) fn map_saved_query_row(r: &Row<'_>) -> rusqlite::Result<SavedQuery> {
    let tags_json: String = r.get(4)?;
    let last_run: Option<String> = r.get(6)?;
    let created: String = r.get(7)?;
    Ok(SavedQuery {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        query_text: r.get(3)?,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        run_count: r.get::<_, i64>(5)?.max(0) as u64,
        last_run_at: last_run.as_deref().map(parse_ts_utc),
        created_at: parse_ts_utc(&created),
    })
}

pub(crate) fn map_rule_row(r: &Row<'_>) -> rusqlite::Result<DetectionRule> {
    let sev_str: String = r.get(3)?;
    let logic_json: String = r.get(4)?;
    let tags_json: String = r.get(7)?;
    let attack_json: String = r.get(8)?;
    let updated_str: String = r.get(12)?;
    let logic: RuleKind = serde_json::from_str(&logic_json).unwrap_or(RuleKind::Threshold {
        query: "*".to_string(),
        group_key: None,
        threshold: 1,
        window_seconds: 60,
    });
    Ok(DetectionRule {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        severity: Severity::parse(&sev_str).unwrap_or(Severity::Medium),
        logic,
        suppression_seconds: r.get(5)?,
        enabled: r.get::<_, i64>(6)? != 0,
        tags: serde_json::from_str(&tags_json).unwrap_or_default(),
        attack_techniques: serde_json::from_str(&attack_json).unwrap_or_default(),
        author: r.get(9)?,
        version: r.get::<_, i64>(10)?.max(1) as u32,
        is_demo: r.get::<_, i64>(11)? != 0,
        updated_at: parse_ts_utc(&updated_str),
    })
}

pub(crate) fn map_alert_row(r: &Row<'_>) -> rusqlite::Result<Alert> {
    let sev_str: String = r.get(4)?;
    let st_str: String = r.get(5)?;
    let first_str: String = r.get(8)?;
    let last_str: String = r.get(9)?;
    Ok(Alert {
        id: r.get(0)?,
        rule_id: r.get(1)?,
        rule_name: r.get(2)?,
        group_key: r.get(3)?,
        severity: Severity::parse(&sev_str).unwrap_or(Severity::Medium),
        status: AlertStatus::parse(&st_str).unwrap_or(AlertStatus::New),
        close_reason: r.get(6)?,
        assignee: r.get(7)?,
        first_seen_at: parse_ts_utc(&first_str),
        last_seen_at: parse_ts_utc(&last_str),
        hit_count: r.get::<_, i64>(10)?.max(1) as u64,
        event_ids: Vec::new(),
        summary: r.get(11)?,
        is_demo: r.get::<_, i64>(12)? != 0,
    })
}

pub(crate) fn map_retention_row(r: &Row<'_>) -> rusqlite::Result<RetentionPolicy> {
    Ok(RetentionPolicy {
        id: r.get(0)?,
        source_group: r.get(1)?,
        max_age_days: r.get::<_, Option<i64>>(2)?.map(|v| v as u32),
        max_events: r.get::<_, Option<i64>>(3)?.map(|v| v as u64),
        max_bytes: r.get::<_, Option<i64>>(4)?.map(|v| v as u64),
        schedule_minutes: r.get::<_, i64>(5)?.max(1) as u32,
        enabled: r.get::<_, i64>(6)? != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel_spread(hex: &str) -> i32 {
        let h = hex.trim_start_matches('#');
        let r = i32::from_str_radix(&h[0..2], 16).unwrap();
        let g = i32::from_str_radix(&h[2..4], 16).unwrap();
        let b = i32::from_str_radix(&h[4..6], 16).unwrap();
        r.max(g).max(b) - r.min(g).min(b)
    }

    #[test]
    fn category_colours_are_distinct_coloured_pairs_with_no_reserved_hue() {
        let mut seen = std::collections::BTreeSet::new();
        for slot in 0..24 {
            let (light, dark) = golden_angle_oklch_pair(slot);
            for hex in [&light, &dark] {
                assert!(
                    hex.starts_with('#') && hex.len() == 7,
                    "{hex} is not #RRGGBB"
                );
                assert!(
                    channel_spread(hex) > 12,
                    "slot {slot} is nearly grey ({hex}); the walk has stalled"
                );
                assert!(seen.insert(hex.clone()), "slot {slot} repeated {hex}");
            }
        }
    }

    #[test]
    fn the_first_slots_match_the_fixed_categorical_palette_by_hue_family() {
        // Slot 1 is 137.5 degrees. The old code skipped forward whenever a hue
        // landed within 15 degrees of the reserved brand hue, so slot 1 came
        // out at 275 degrees instead. A plain walk is the whole point now.
        let (light, _dark) = golden_angle_oklch_pair(1);
        let (slot2_light, _) = golden_angle_oklch_pair(2);
        assert_ne!(light, slot2_light);
        // Slot 0 is 0 degrees (red family): red is the strongest channel.
        let h = golden_angle_oklch_pair(0).0;
        let h = h.trim_start_matches('#');
        let r = i32::from_str_radix(&h[0..2], 16).unwrap();
        let g = i32::from_str_radix(&h[2..4], 16).unwrap();
        let b = i32::from_str_radix(&h[4..6], 16).unwrap();
        assert!(r > g && r > b, "slot 0 should open in the red family");
    }
}
