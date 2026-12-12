#![no_main]

use chrono::{TimeZone, Utc};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let now = Utc.timestamp_opt(1_700_000_000, 0).single();
        let _ = logforge_query::parse_query(text);
        if let Some(now) = now {
            let _ = logforge_query::compile_query(text, now, chrono_tz::UTC);
        }
    }
});
