//! Sample-based log format auto-detector with normalized confidence score.

use crate::parsers::{parse_and_normalize, ParseContext};
use chrono::Utc;
use logforge_core::ParserKind;
use serde::{Deserialize, Serialize};

/// Auto-detection result across a sample of lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormatGuess {
    pub parser: ParserKind,
    pub confidence: f64,
    pub matched_lines: usize,
    pub total_lines: usize,
}

/// Scores every built-in parser against a sample of non-empty lines and returns the highest-confidence match.
pub fn detect_format(sample_lines: &[&str]) -> FormatGuess {
    let non_empty: Vec<&str> = sample_lines
        .iter()
        .copied()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    if non_empty.is_empty() {
        return FormatGuess {
            parser: ParserKind::JsonLines,
            confidence: 0.0,
            matched_lines: 0,
            total_lines: 0,
        };
    }

    let ctx = ParseContext::new(Utc::now());
    // Ordered from strictest structural framing to most permissive.
    let candidates = [
        (ParserKind::Cef, 1.00_f64),
        (ParserKind::Leef, 1.00_f64),
        (ParserKind::JsonLines, 0.99_f64),
        (ParserKind::Rfc5424, 0.98_f64),
        (ParserKind::WebCombined, 0.97_f64),
        (ParserKind::Rfc3164, 0.94_f64),
        (ParserKind::KeyValue, 0.88_f64),
    ];

    let mut best = FormatGuess {
        parser: ParserKind::JsonLines,
        confidence: 0.0,
        matched_lines: 0,
        total_lines: non_empty.len(),
    };

    for (kind, specificity) in candidates {
        let mut ok_count = 0usize;
        for line in &non_empty {
            if parse_and_normalize(kind, line, &ctx).is_ok() {
                ok_count += 1;
            }
        }
        let ratio = ok_count as f64 / non_empty.len() as f64;
        let weighted = (ratio * specificity).clamp(0.0, 1.0);
        if weighted > best.confidence {
            best = FormatGuess {
                parser: kind,
                confidence: (weighted * 100.0).round() / 100.0,
                matched_lines: ok_count,
                total_lines: non_empty.len(),
            };
        }
    }
    best
}
