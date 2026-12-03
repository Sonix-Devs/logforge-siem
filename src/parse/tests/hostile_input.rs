use chrono::{TimeZone, Utc};
use logforge_core::ParserKind;
use logforge_parse::{parse_and_normalize, ParseContext, Redactor};

fn ctx() -> ParseContext {
    ParseContext::new(
        Utc.timestamp_opt(1_700_000_000, 0)
            .single()
            .expect("fixed instant"),
    )
}

fn parsed(input: &str) {
    let context = ctx();
    for kind in ParserKind::ALL {
        let _ = parse_and_normalize(kind, input, &context);
    }
}

#[test]
fn every_parser_survives_hostile_and_truncated_lines() {
    let lines = [
        "",
        " ",
        "\u{0}",
        "{",
        "{}",
        "{\"a\":",
        "{\"a\": {\"b\": [[[[[[",
        "CEF:",
        "CEF:0",
        "CEF:0|a|b|c|d|e|",
        "LEEF:",
        "LEEF:1.0|a|b|c|d|",
        "1.1.1.1 - - [x] \"GET",
        "key=",
        "=<>&",
        "<134>1",
        "<134>Jan 32 99:99:99 host",
        "😀😀😀",
        &"a".repeat(100_000),
        &format!("key={}", "b".repeat(100_000)),
        &format!("{{\"message\":\"{}\"}}", "c".repeat(100_000)),
    ];
    for line in lines {
        parsed(line);
    }
}

#[test]
fn control_characters_and_bidi_overrides_do_not_panic() {
    for code in 0u32..0x80 {
        if let Some(character) = char::from_u32(code) {
            parsed(&format!("host=srv{character}04 message=x"));
        }
    }
    for character in ['\u{200b}', '\u{202e}', '\u{feff}', '\u{fffd}'] {
        parsed(&format!("host=srv{character}04"));
    }
}

#[test]
fn truncated_multibyte_text_is_cut_on_a_character_boundary() {
    let text = "naïve café 日本語 😀";
    for limit in 0..text.len() {
        let cut = logforge_parse::parsers::truncate_utf8(text, limit);
        assert!(cut.len() <= limit.max(1));
        assert!(text.starts_with(&cut));
    }
}

#[test]
fn a_secret_is_not_kept_in_any_field_it_copied_into() {
    let redactor = Redactor::default();
    let context = ctx();
    let line = "host=srv04 user=bob password=hunter2 message=password=hunter2";
    let draft = parse_and_normalize(ParserKind::KeyValue, line, &context).expect("parsed");
    let mut draft = draft;
    redactor.apply_to_draft(&mut draft);
    let user = draft.user.unwrap_or_default();
    let rendered = format!(
        "{} {} {} {:?}",
        draft.raw_line, draft.message, user, draft.fields
    );
    assert!(
        !rendered.contains("hunter2"),
        "a secret survived redaction in: {rendered}"
    );
}
