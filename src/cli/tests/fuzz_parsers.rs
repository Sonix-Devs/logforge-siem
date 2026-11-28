//! Fuzz-corpus and randomized hostile-input harness covering all seven log parsers.

use chrono::Utc;
use logforge_core::ParserKind;
use logforge_parse::{parse_and_normalize, ParseContext};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

fn exercise_parser(kind: ParserKind, data: &[u8]) {
    let ctx = ParseContext::new(Utc::now());
    let s = String::from_utf8_lossy(data);
    let _ = parse_and_normalize(kind, &s, &ctx);
}

#[test]
fn fuzz_target_rfc3164() {
    run_seeded_fuzz(ParserKind::Rfc3164, 1001);
}

#[test]
fn fuzz_target_rfc5424() {
    run_seeded_fuzz(ParserKind::Rfc5424, 1002);
}

#[test]
fn fuzz_target_json_lines() {
    run_seeded_fuzz(ParserKind::JsonLines, 1003);
}

#[test]
fn fuzz_target_cef() {
    run_seeded_fuzz(ParserKind::Cef, 1004);
}

#[test]
fn fuzz_target_leef() {
    run_seeded_fuzz(ParserKind::Leef, 1005);
}

#[test]
fn fuzz_target_web_combined() {
    run_seeded_fuzz(ParserKind::WebCombined, 1006);
}

#[test]
fn fuzz_target_key_value() {
    run_seeded_fuzz(ParserKind::KeyValue, 1007);
}

fn run_seeded_fuzz(kind: ParserKind, seed: u64) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut buf = vec![0u8; 512];
    for len in [0, 1, 2, 7, 19, 64, 129, 512] {
        for _ in 0..150 {
            rng.fill(&mut buf[..len]);
            exercise_parser(kind, &buf[..len]);
        }
    }
}
