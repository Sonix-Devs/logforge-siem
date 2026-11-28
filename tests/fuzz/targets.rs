// cargo-fuzz / libFuzzer entrypoints per parser format (Section 3 & 8).
// Execute with `cargo fuzz run <target>` or run deterministic corpus tests via `cargo test --test fuzz_parsers`.

use chrono::Utc;
use logforge_core::ParserKind;
use logforge_parse::{parse_and_normalize, ParseContext};

pub fn fuzz_rfc3164(bytes: &[u8]) {
    let _ = parse_and_normalize(
        ParserKind::Rfc3164,
        &String::from_utf8_lossy(bytes),
        &ParseContext::new(Utc::now()),
    );
}

pub fn fuzz_rfc5424(bytes: &[u8]) {
    let _ = parse_and_normalize(
        ParserKind::Rfc5424,
        &String::from_utf8_lossy(bytes),
        &ParseContext::new(Utc::now()),
    );
}

pub fn fuzz_json_lines(bytes: &[u8]) {
    let _ = parse_and_normalize(
        ParserKind::JsonLines,
        &String::from_utf8_lossy(bytes),
        &ParseContext::new(Utc::now()),
    );
}

pub fn fuzz_cef(bytes: &[u8]) {
    let _ = parse_and_normalize(
        ParserKind::Cef,
        &String::from_utf8_lossy(bytes),
        &ParseContext::new(Utc::now()),
    );
}

pub fn fuzz_leef(bytes: &[u8]) {
    let _ = parse_and_normalize(
        ParserKind::Leef,
        &String::from_utf8_lossy(bytes),
        &ParseContext::new(Utc::now()),
    );
}

pub fn fuzz_web_combined(bytes: &[u8]) {
    let _ = parse_and_normalize(
        ParserKind::WebCombined,
        &String::from_utf8_lossy(bytes),
        &ParseContext::new(Utc::now()),
    );
}

pub fn fuzz_key_value(bytes: &[u8]) {
    let _ = parse_and_normalize(
        ParserKind::KeyValue,
        &String::from_utf8_lossy(bytes),
        &ParseContext::new(Utc::now()),
    );
}
