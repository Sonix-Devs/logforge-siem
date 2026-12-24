use chrono::{TimeZone, Utc};
use logforge_query::{compile_query, parse_query, tokenize};

fn now() -> chrono::DateTime<Utc> {
    Utc.timestamp_opt(1_700_000_000, 0)
        .single()
        .expect("fixed instant")
}

fn checked(input: &str) {
    let _ = tokenize(input);
    let _ = parse_query(input);
    let _ = compile_query(input, now(), chrono_tz::UTC);
}

fn mutations() -> Vec<String> {
    let seeds = [
        "",
        " ",
        "host:srv04",
        "\"quoted phrase with \\\"escape\\\"\"",
        "severity>=high AND NOT user:bob",
        "host IN [a, b, c]",
        "ts:[now-1h TO now]",
        "ip:10.0.0.0/8",
        "(a OR b) AND NOT c",
        "message:needle",
        "[",
        "]",
        "TO",
        "AND",
        "(",
        ")",
        "\"unterminated",
        "\\",
        "field:",
        ":value",
        "a AND",
        "-",
        "/",
        "()",
        "field:[]",
        "ts:[TO]",
        "&&",
        "||",
        "!!",
        "host:srv04 AND",
    ];
    let mut inputs: Vec<String> = seeds.iter().map(|s| (*s).to_string()).collect();
    let alphabet = [
        '"', '\\', '[', ']', '(', ')', ':', ' ', 'A', 'N', 'D', 'T', 'O', 'é', '日', '😀', '\u{0}',
        '\n', '\t', '0', '-', '/', '*', '?', '<', '>', '=', '&', '|', '!', '\u{200b}',
    ];
    for seed in seeds {
        let chars: Vec<char> = seed.chars().collect();
        for slot in 0..=chars.len() {
            for glyph in alphabet {
                let mut next: String = chars[..slot].iter().collect();
                next.push(glyph);
                next.extend(&chars[slot..]);
                inputs.push(next);
            }
        }
    }
    inputs
}

#[test]
fn every_single_glyph_variation_returns_or_reports_an_error() {
    for input in mutations() {
        checked(&input);
    }
}

#[test]
fn deep_nesting_is_refused_instead_of_overflowing_the_stack() {
    for depth in [8usize, 32] {
        let nested = format!("{}host:srv04{}", "(".repeat(depth), ")".repeat(depth));
        assert!(
            parse_query(&nested).is_ok(),
            "a nesting of {depth} should parse"
        );
    }
    for depth in [256usize, 1024, 4096] {
        let nested = format!("{}host:srv04{}", "(".repeat(depth), ")".repeat(depth));
        let result = parse_query(&nested);
        assert!(result.is_err(), "a nesting of {depth} should be refused");
        let message = result.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(
            message.contains("nest") || message.contains("deep"),
            "the refusal does not explain itself: {message}"
        );
    }
}

#[test]
fn a_wall_of_not_operators_is_refused() {
    let query = format!("{}host:srv04", "NOT ".repeat(2048));
    assert!(parse_query(&query).is_err());
    checked(&query);
}

#[test]
fn a_long_single_token_is_handled() {
    let long_field = "a".repeat(64 * 1024);
    checked(&format!("{long_field}:value"));
    let long_phrase = format!("\"{}\"", "b".repeat(64 * 1024));
    checked(&long_phrase);
}

#[test]
fn unterminated_quotes_are_an_error_and_not_a_hang() {
    for input in [
        "\"", "\"abc", "\"a\\", "\"a\\\"", "host:\"", "ts:[\"", "\"\\u",
    ] {
        assert!(
            parse_query(input).is_err(),
            "expected a syntax error for {input:?}"
        );
    }
}

#[test]
fn a_null_byte_does_not_truncate_the_value() {
    let Ok(expr) = parse_query("host:srv\u{0}04") else {
        return;
    };
    assert!(
        format!("{expr:?}").contains("04"),
        "the value was cut at the null byte"
    );
}
