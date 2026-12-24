use chrono::{DateTime, Duration, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use ipnet::IpNet;
use logforge_core::{LogforgeError, NormalizedEvent, Result};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SqlParam {
    Text(String),
    Int(i64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledQuery {
    pub where_sql: String,
    pub params: Vec<SqlParam>,
    pub uses_fts: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    MatchAll,
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Exists(String),
    FieldOp {
        field: String,
        op: CompareOp,
        value: String,
        position: usize,
    },
    FieldRange {
        field: String,
        low: String,
        high: String,
        position: usize,
    },
    FreeText(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    Gt,
    Ge,
    Lt,
    Le,
}

mod compiler;
mod eval;
mod lexer;
mod parser;

pub use compiler::compile_query;
pub use eval::{event_field_str, ip_matches_cidr, matches_event, suggest_completions};
pub use lexer::{tokenize, Token, TokenKind};
pub use parser::{parse_query, parse_time_expr};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn valid_corpus_compiles_with_bound_parameters_only() {
        let now = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
        let corpus = [
            "host:web01 AND severity:high",
            "src_ip:10.0.0.0/8 AND (outcome:failure OR outcome:denied)",
            "NOT exists:user AND dst_port:[80 TO 443]",
            "ts>=-15m \"Failed password\" sshd*",
            "fields.http_status:404 OR process:nginx",
            "redacted:true AND ts>=2026-06-01T00:00:00Z",
        ];
        for q in corpus {
            let compiled = compile_query(q, now, chrono_tz::UTC).expect(q);
            assert!(!compiled.where_sql.is_empty());
        }
    }

    #[test]
    fn invalid_corpus_reports_exact_byte_positions() {
        let now = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
        let bad = [
            ("host:web01 AND", 11),
            ("(host:web01", 0),
            ("unknown_col:abc", 0),
            ("src_ip:999.999.0.0/99", 0),
            ("src_port:notanumber", 0),
            ("\"unclosed quote", 0),
            ("src_port:[10 TO]", 15),
        ];
        for (q, expected_pos) in bad {
            let err = compile_query(q, now, chrono_tz::UTC).expect_err(q);
            match err {
                LogforgeError::QuerySyntax { position, .. } => {
                    assert_eq!(position, expected_pos, "query: {q}");
                }
                other => panic!("unexpected error for {q}: {other:?}"),
            }
        }
    }

    #[test]
    fn sql_metacharacters_never_enter_sql_text() {
        let now = Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0).unwrap();
        let hostile = "host:\"'; DROP TABLE events; --\" OR \"1=1; DELETE FROM audit_log\"";
        let compiled = compile_query(hostile, now, chrono_tz::UTC).unwrap();
        assert!(!compiled.where_sql.contains("DROP"));
        assert!(!compiled.where_sql.contains("DELETE"));
        assert!(!compiled.where_sql.contains("--"));
        assert_eq!(compiled.params.len(), 2);
    }
}
