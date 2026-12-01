#![no_main]

use chrono::{TimeZone, Utc};
use libfuzzer_sys::fuzz_target;
use logforge_core::ParserKind;
use logforge_parse::{parse_and_normalize, ParseContext};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Some(now) = Utc.timestamp_opt(1_700_000_000, 0).single() else {
        return;
    };
    let ctx = ParseContext::new(now);
    for kind in ParserKind::ALL {
        let _ = parse_and_normalize(kind, text, &ctx);
    }
});
