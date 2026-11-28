//! Query language lexer, parser, AST evaluator, and parameterized SQL compiler.
//!
//! Supported syntax:
//! - `field:value`, `field:"quoted phrase"`, `field:prefix*`, `field:*sub*`
//! - Comparisons: `src_port>=1024`, `dst_port<1024`, `ts>=2026-01-01T00:00:00Z`, `ts>=-15m`
//! - Ranges: `src_port:[1000 TO 2000]`
//! - CIDR match on IP fields: `src_ip:10.0.0.0/8`, `dst_ip:192.168.1.0/24`
//! - Field existence: `exists:user`, `NOT exists:dst_ip`
//! - Boolean operators: `AND`, `OR`, `NOT`, parentheses `(...)`, implicit `AND`
//! - Free-text terms and quoted phrases routed through SQLite FTS5 `MATCH` with bound parameters

use chrono::{DateTime, Duration, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use ipnet::IpNet;
use logforge_core::{LogforgeError, NormalizedEvent, Result};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

/// Bound parameter emitted by the SQL compiler. Only bound parameters carry user values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SqlParam {
    Text(String),
    Int(i64),
}

/// Compiled SQL predicate ready for `rusqlite` parameter binding.
#[derive(Debug, Clone, PartialEq)]
pub struct CompiledQuery {
    pub where_sql: String,
    pub params: Vec<SqlParam>,
    pub uses_fts: bool,
}

/// Parsed query AST node.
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

/// Field comparison operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    Eq,
    Gt,
    Ge,
    Lt,
    Le,
}

#[derive(Debug, Clone, PartialEq)]
struct Token {
    kind: TokenKind,
    pos: usize,
}

#[derive(Debug, Clone, PartialEq)]
enum TokenKind {
    LParen,
    RParen,
    LBracket,
    RBracket,
    Colon,
    Ge,
    Le,
    Gt,
    Lt,
    Eq,
    Word(String),
    Phrase(String),
}

/// Tokenizes a query string while tracking byte offsets for syntax error reporting.
fn tokenize(input: &str) -> Result<Vec<Token>> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        match ch {
            '(' => {
                tokens.push(Token {
                    kind: TokenKind::LParen,
                    pos: start,
                });
                i += 1;
            }
            ')' => {
                tokens.push(Token {
                    kind: TokenKind::RParen,
                    pos: start,
                });
                i += 1;
            }
            '[' => {
                tokens.push(Token {
                    kind: TokenKind::LBracket,
                    pos: start,
                });
                i += 1;
            }
            ']' => {
                tokens.push(Token {
                    kind: TokenKind::RBracket,
                    pos: start,
                });
                i += 1;
            }
            ':' => {
                tokens.push(Token {
                    kind: TokenKind::Colon,
                    pos: start,
                });
                i += 1;
            }
            '>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    tokens.push(Token {
                        kind: TokenKind::Ge,
                        pos: start,
                    });
                    i += 2;
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Gt,
                        pos: start,
                    });
                    i += 1;
                }
            }
            '<' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'=' {
                    tokens.push(Token {
                        kind: TokenKind::Le,
                        pos: start,
                    });
                    i += 2;
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Lt,
                        pos: start,
                    });
                    i += 1;
                }
            }
            '=' => {
                tokens.push(Token {
                    kind: TokenKind::Eq,
                    pos: start,
                });
                i += 1;
            }
            '"' => {
                i += 1;
                let mut buf = String::new();
                let mut closed = false;
                while i < input.len() {
                    let rest = &input[i..];
                    let Some(c) = rest.chars().next() else {
                        break;
                    };
                    i += c.len_utf8();
                    if c == '\\' {
                        if let Some(escaped) = input[i..].chars().next() {
                            i += escaped.len_utf8();
                            buf.push(escaped);
                        } else {
                            return Err(LogforgeError::QuerySyntax {
                                position: start,
                                reason: "unterminated escape sequence in quoted phrase".to_string(),
                                fix: "Close the quoted string with '\"'.".to_string(),
                            });
                        }
                    } else if c == '"' {
                        closed = true;
                        break;
                    } else {
                        buf.push(c);
                    }
                }
                if !closed {
                    return Err(LogforgeError::QuerySyntax {
                        position: start,
                        reason: "unterminated quoted string".to_string(),
                        fix: "Add a closing '\"' quote.".to_string(),
                    });
                }
                tokens.push(Token {
                    kind: TokenKind::Phrase(buf),
                    pos: start,
                });
            }
            _ => {
                let mut buf = String::new();
                while i < input.len() {
                    let Some(c) = input[i..].chars().next() else {
                        break;
                    };
                    if c.is_whitespace()
                        || matches!(c, '(' | ')' | '[' | ']' | ':' | '>' | '<' | '=' | '"')
                    {
                        break;
                    }
                    // Keep colon inside ISO timestamps when it follows digits, e.g. 2026-05-01T12:00:00Z
                    buf.push(c);
                    i += c.len_utf8();
                    if i < input.len()
                        && input.as_bytes()[i] == b':'
                        && looks_like_timestamp_prefix(&buf)
                    {
                        buf.push(':');
                        i += 1;
                    }
                }
                tokens.push(Token {
                    kind: TokenKind::Word(buf),
                    pos: start,
                });
            }
        }
    }
    Ok(tokens)
}

fn looks_like_timestamp_prefix(s: &str) -> bool {
    s.len() >= 11
        && s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && (s.contains('T') || s.contains('t'))
}

struct Parser {
    tokens: Vec<Token>,
    idx: usize,
    input_len: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.idx)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.idx).cloned();
        if tok.is_some() {
            self.idx += 1;
        }
        tok
    }

    fn parse_query(&mut self) -> Result<Expr> {
        if self.tokens.is_empty() {
            return Ok(Expr::MatchAll);
        }
        let expr = self.parse_or()?;
        if let Some(extra) = self.peek() {
            return Err(LogforgeError::QuerySyntax {
                position: extra.pos,
                reason: "unexpected token after expression".to_string(),
                fix: "Check parentheses and boolean operators.".to_string(),
            });
        }
        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<Expr> {
        let mut left = self.parse_and()?;
        while let Some(tok) = self.peek() {
            if matches!(&tok.kind, TokenKind::Word(w) if w == "OR") {
                let op_pos = tok.pos;
                self.next();
                if self.peek().is_none() {
                    return Err(LogforgeError::QuerySyntax {
                        position: op_pos,
                        reason: "missing right-hand expression after OR".to_string(),
                        fix: "Provide a search term or field filter after OR.".to_string(),
                    });
                }
                let right = self.parse_and()?;
                left = Expr::Or(Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            if matches!(tok.kind, TokenKind::RParen) {
                break;
            }
            if matches!(&tok.kind, TokenKind::Word(w) if w == "OR") {
                break;
            }
            if matches!(&tok.kind, TokenKind::Word(w) if w == "AND") {
                let op_pos = tok.pos;
                self.next();
                if self.peek().is_none()
                    || matches!(self.peek().map(|t| &t.kind), Some(TokenKind::RParen))
                {
                    return Err(LogforgeError::QuerySyntax {
                        position: op_pos,
                        reason: "missing right-hand expression after AND".to_string(),
                        fix: "Provide a search term or field filter after AND.".to_string(),
                    });
                }
            }
            let right = self.parse_unary()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        if let Some(tok) = self.peek() {
            if matches!(&tok.kind, TokenKind::Word(w) if w == "NOT") {
                let pos = tok.pos;
                self.next();
                if self.peek().is_none() {
                    return Err(LogforgeError::QuerySyntax {
                        position: pos,
                        reason: "missing expression after NOT".to_string(),
                        fix: "Follow NOT with a field filter, term, or parenthesized group."
                            .to_string(),
                    });
                }
                let inner = self.parse_unary()?;
                return Ok(Expr::Not(Box::new(inner)));
            }
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        let Some(tok) = self.next() else {
            return Err(LogforgeError::QuerySyntax {
                position: self.input_len,
                reason: "expected search term or expression".to_string(),
                fix: "Enter a query such as 'host:web01 AND severity:high'.".to_string(),
            });
        };

        match tok.kind {
            TokenKind::LParen => {
                if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::RParen)) {
                    return Err(LogforgeError::QuerySyntax {
                        position: tok.pos,
                        reason: "empty parentheses are not allowed".to_string(),
                        fix: "Put at least one search term inside '(' and ')'.".to_string(),
                    });
                }
                let inner = self.parse_or()?;
                match self.next() {
                    Some(Token {
                        kind: TokenKind::RParen,
                        ..
                    }) => Ok(inner),
                    _ => Err(LogforgeError::QuerySyntax {
                        position: tok.pos,
                        reason: "unclosed '('".to_string(),
                        fix: "Add a matching ')' parenthesis.".to_string(),
                    }),
                }
            }
            TokenKind::Phrase(p) => {
                if p.trim().is_empty() {
                    return Err(LogforgeError::QuerySyntax {
                        position: tok.pos,
                        reason: "empty quoted phrase".to_string(),
                        fix: "Provide non-empty text inside quotes.".to_string(),
                    });
                }
                Ok(Expr::FreeText(p))
            }
            TokenKind::Word(w) => {
                if matches!(w.as_str(), "AND" | "OR") {
                    return Err(LogforgeError::QuerySyntax {
                        position: tok.pos,
                        reason: format!("unexpected binary operator '{w}'"),
                        fix: "Place a search term on both sides of AND/OR.".to_string(),
                    });
                }
                if let Some(next_tok) = self.peek() {
                    let op = match next_tok.kind {
                        TokenKind::Colon | TokenKind::Eq => Some(CompareOp::Eq),
                        TokenKind::Ge => Some(CompareOp::Ge),
                        TokenKind::Gt => Some(CompareOp::Gt),
                        TokenKind::Le => Some(CompareOp::Le),
                        TokenKind::Lt => Some(CompareOp::Lt),
                        _ => None,
                    };
                    if let Some(cmp_op) = op {
                        let op_pos = next_tok.pos;
                        let is_colon = matches!(next_tok.kind, TokenKind::Colon);
                        self.next();

                        if is_colon && w.eq_ignore_ascii_case("exists") {
                            let field_name = self.expect_scalar(op_pos)?;
                            validate_field_name(&field_name, op_pos)?;
                            return Ok(Expr::Exists(field_name));
                        }

                        validate_field_name(&w, tok.pos)?;

                        if is_colon
                            && matches!(self.peek().map(|t| &t.kind), Some(TokenKind::LBracket))
                        {
                            let bracket = self.next().expect("checked peek");
                            let low = self.expect_scalar(bracket.pos)?;
                            match self.next() {
                                Some(Token {
                                    kind: TokenKind::Word(to_kw),
                                    ..
                                }) if to_kw.eq_ignore_ascii_case("TO") => {}
                                other => {
                                    let pos = other.map(|t| t.pos).unwrap_or(self.input_len);
                                    return Err(LogforgeError::QuerySyntax {
                                        position: pos,
                                        reason: "expected 'TO' inside range expression".to_string(),
                                        fix: "Write ranges as field:[low TO high].".to_string(),
                                    });
                                }
                            }
                            let high = self.expect_scalar(bracket.pos)?;
                            match self.next() {
                                Some(Token {
                                    kind: TokenKind::RBracket,
                                    ..
                                }) => {}
                                other => {
                                    let pos = other.map(|t| t.pos).unwrap_or(self.input_len);
                                    return Err(LogforgeError::QuerySyntax {
                                        position: pos,
                                        reason: "unclosed '[' in range expression".to_string(),
                                        fix: "Close the range with ']'.".to_string(),
                                    });
                                }
                            }
                            return Ok(Expr::FieldRange {
                                field: w,
                                low,
                                high,
                                position: tok.pos,
                            });
                        }

                        let val = self.expect_scalar(op_pos)?;
                        return Ok(Expr::FieldOp {
                            field: w,
                            op: cmp_op,
                            value: val,
                            position: tok.pos,
                        });
                    }
                }
                if w == "*" {
                    return Ok(Expr::MatchAll);
                }
                Ok(Expr::FreeText(w))
            }
            other => Err(LogforgeError::QuerySyntax {
                position: tok.pos,
                reason: format!("unexpected token {other:?}"),
                fix: "Check query syntax (`field:value`, quotes, or parentheses).".to_string(),
            }),
        }
    }

    fn expect_scalar(&mut self, op_pos: usize) -> Result<String> {
        match self.next() {
            Some(Token {
                kind: TokenKind::Word(w),
                ..
            }) => Ok(w),
            Some(Token {
                kind: TokenKind::Phrase(p),
                ..
            }) => Ok(p),
            Some(tok) => Err(LogforgeError::QuerySyntax {
                position: tok.pos,
                reason: "expected a field value".to_string(),
                fix: "Provide a value or quoted string after the operator.".to_string(),
            }),
            None => Err(LogforgeError::QuerySyntax {
                position: op_pos,
                reason: "missing value at end of query".to_string(),
                fix: "Provide a value after ':' or comparison operator.".to_string(),
            }),
        }
    }
}

fn validate_field_name(field: &str, pos: usize) -> Result<()> {
    let valid = matches!(
        field,
        "ts" | "host"
            | "user"
            | "src_ip"
            | "dst_ip"
            | "src_port"
            | "dst_port"
            | "action"
            | "outcome"
            | "process"
            | "severity"
            | "message"
            | "source_id"
            | "redacted"
            | "demo"
    ) || field.strip_prefix("fields.").is_some_and(|sub| {
        !sub.is_empty() && sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    });

    if !valid {
        return Err(LogforgeError::QuerySyntax {
            position: pos,
            reason: format!("unknown field '{field}'"),
            fix: "Use a schema field (host, user, src_ip, dst_ip, src_port, dst_port, action, outcome, process, severity, message, ts, redacted) or fields.<key>."
                .to_string(),
        });
    }
    Ok(())
}

/// Parses a query string into an AST, reporting exact byte offsets on syntax errors.
pub fn parse_query(input: &str) -> Result<Expr> {
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        tokens,
        idx: 0,
        input_len: input.len(),
    };
    parser.parse_query()
}

/// Parses relative (`-15m`, `-2h`, `-7d`, `-30s`) or explicit ISO/zone timestamps into UTC epoch seconds.
pub fn parse_time_expr(
    raw: &str,
    now: DateTime<Utc>,
    default_tz: Tz,
    position: usize,
) -> Result<DateTime<Utc>> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("now") {
        return Ok(now);
    }
    if let Some(rest) = trimmed.strip_prefix('-') {
        if rest.len() >= 2 {
            let (num_str, unit) = rest.split_at(rest.len() - 1);
            if let Ok(amount) = num_str.parse::<i64>() {
                let delta = match unit {
                    "s" | "S" => Some(Duration::seconds(amount)),
                    "m" | "M" => Some(Duration::minutes(amount)),
                    "h" | "H" => Some(Duration::hours(amount)),
                    "d" | "D" => Some(Duration::days(amount)),
                    "w" | "W" => Some(Duration::weeks(amount)),
                    _ => None,
                };
                if let Some(d) = delta {
                    return Ok(now - d);
                }
            }
        }
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(dt.with_timezone(&Utc));
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            if let Some(local_dt) = default_tz.from_local_datetime(&naive).earliest() {
                return Ok(local_dt.with_timezone(&Utc));
            }
        }
    }
    Err(LogforgeError::QuerySyntax {
        position,
        reason: format!("invalid timestamp expression '{raw}'"),
        fix: "Use RFC 3339 ('2026-05-01T12:00:00Z') or relative offsets ('-15m', '-2h', '-7d')."
            .to_string(),
    })
}

/// Compiles a query string into parameterized SQL against the `events e` alias.
///
/// Every user-supplied literal is pushed onto `params` and referenced only via `?`.
/// Custom SQLite scalar `ip_in_cidr(column, ?)` evaluates IPv4/IPv6 CIDR predicates safely.
pub fn compile_query(query: &str, now: DateTime<Utc>, default_tz: Tz) -> Result<CompiledQuery> {
    let ast = parse_query(query)?;
    let mut params = Vec::new();
    let mut uses_fts = false;
    let where_sql = compile_expr(&ast, now, default_tz, &mut params, &mut uses_fts)?;
    Ok(CompiledQuery {
        where_sql,
        params,
        uses_fts,
    })
}

fn compile_expr(
    expr: &Expr,
    now: DateTime<Utc>,
    tz: Tz,
    params: &mut Vec<SqlParam>,
    uses_fts: &mut bool,
) -> Result<String> {
    match expr {
        Expr::MatchAll => Ok("1 = 1".to_string()),
        Expr::And(a, b) => {
            let lhs = compile_expr(a, now, tz, params, uses_fts)?;
            let rhs = compile_expr(b, now, tz, params, uses_fts)?;
            Ok(format!("({lhs} AND {rhs})"))
        }
        Expr::Or(a, b) => {
            let lhs = compile_expr(a, now, tz, params, uses_fts)?;
            let rhs = compile_expr(b, now, tz, params, uses_fts)?;
            Ok(format!("({lhs} OR {rhs})"))
        }
        Expr::Not(inner) => {
            let sub = compile_expr(inner, now, tz, params, uses_fts)?;
            Ok(format!("(NOT {sub})"))
        }
        Expr::Exists(field) => {
            if let Some(json_key) = field.strip_prefix("fields.") {
                params.push(SqlParam::Text(format!("$.{json_key}")));
                Ok("json_extract(e.fields_json, ?) IS NOT NULL".to_string())
            } else {
                let col = sql_column_for_field(field);
                Ok(format!("{col} IS NOT NULL"))
            }
        }
        Expr::FieldOp {
            field,
            op,
            value,
            position,
        } => compile_field_op(field, *op, value, *position, now, tz, params),
        Expr::FieldRange {
            field,
            low,
            high,
            position,
        } => compile_field_range(field, low, high, *position, now, tz, params),
        Expr::FreeText(term) => {
            *uses_fts = true;
            let fts_phrase = sanitize_fts5_phrase(term);
            params.push(SqlParam::Text(fts_phrase));
            Ok("e.id IN (SELECT rowid FROM events_fts WHERE events_fts MATCH ?)".to_string())
        }
    }
}

fn sql_column_for_field(field: &str) -> &'static str {
    match field {
        "ts" => "e.event_ts_epoch",
        "host" => "e.host",
        "user" => "e.user",
        "src_ip" => "e.src_ip",
        "dst_ip" => "e.dst_ip",
        "src_port" => "e.src_port",
        "dst_port" => "e.dst_port",
        "action" => "e.action",
        "outcome" => "e.outcome",
        "process" => "e.process",
        "severity" => "e.severity",
        "message" => "e.message",
        "source_id" => "e.source_id",
        "redacted" => "e.redacted",
        "demo" => "e.is_demo",
        _ => "e.message",
    }
}

fn compile_field_op(
    field: &str,
    op: CompareOp,
    value: &str,
    pos: usize,
    now: DateTime<Utc>,
    tz: Tz,
    params: &mut Vec<SqlParam>,
) -> Result<String> {
    let sql_op = match op {
        CompareOp::Eq => "=",
        CompareOp::Gt => ">",
        CompareOp::Ge => ">=",
        CompareOp::Lt => "<",
        CompareOp::Le => "<=",
    };

    if field == "ts" {
        let dt = parse_time_expr(value, now, tz, pos)?;
        params.push(SqlParam::Int(dt.timestamp()));
        return Ok(format!("e.event_ts_epoch {sql_op} ?"));
    }

    if matches!(field, "src_port" | "dst_port" | "source_id") {
        let num = value
            .parse::<i64>()
            .map_err(|_| LogforgeError::QuerySyntax {
                position: pos,
                reason: format!("field '{field}' requires an integer, got '{value}'"),
                fix: "Provide a numeric port or identifier.".to_string(),
            })?;
        params.push(SqlParam::Int(num));
        let col = sql_column_for_field(field);
        return Ok(format!("{col} {sql_op} ?"));
    }

    if matches!(field, "redacted" | "demo") {
        let flag = match value.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => 1,
            "false" | "0" | "no" => 0,
            _ => {
                return Err(LogforgeError::QuerySyntax {
                    position: pos,
                    reason: format!("field '{field}' expects true or false"),
                    fix: "Use redacted:true or redacted:false.".to_string(),
                })
            }
        };
        params.push(SqlParam::Int(flag));
        let col = sql_column_for_field(field);
        return Ok(format!("{col} = ?"));
    }

    if matches!(field, "src_ip" | "dst_ip") && op == CompareOp::Eq && value.contains('/') {
        let net: IpNet = value.parse().map_err(|_| LogforgeError::QuerySyntax {
            position: pos,
            reason: format!("invalid CIDR network '{value}'"),
            fix: "Specify a valid IPv4 or IPv6 CIDR such as 10.0.0.0/8.".to_string(),
        })?;
        params.push(SqlParam::Text(net.to_string()));
        let col = sql_column_for_field(field);
        return Ok(format!("ip_in_cidr({col}, ?) = 1"));
    }

    if let Some(json_key) = field.strip_prefix("fields.") {
        params.push(SqlParam::Text(format!("$.{json_key}")));
        if op == CompareOp::Eq && value.contains('*') {
            params.push(SqlParam::Text(wildcard_to_like(value)));
            return Ok(
                "CAST(json_extract(e.fields_json, ?) AS TEXT) LIKE ? ESCAPE '\\'".to_string(),
            );
        }
        params.push(SqlParam::Text(value.to_string()));
        return Ok(format!(
            "CAST(json_extract(e.fields_json, ?) AS TEXT) {sql_op} ?"
        ));
    }

    let col = sql_column_for_field(field);
    if op == CompareOp::Eq && value.contains('*') {
        params.push(SqlParam::Text(wildcard_to_like(value)));
        return Ok(format!("{col} LIKE ? ESCAPE '\\'"));
    }

    let normalized_val = if field == "severity" {
        logforge_core::Severity::parse(value)
            .map(|s| s.as_str().to_string())
            .unwrap_or_else(|| value.to_ascii_lowercase())
    } else {
        value.to_string()
    };
    params.push(SqlParam::Text(normalized_val));
    Ok(format!("{col} {sql_op} ?"))
}

fn compile_field_range(
    field: &str,
    low: &str,
    high: &str,
    pos: usize,
    now: DateTime<Utc>,
    tz: Tz,
    params: &mut Vec<SqlParam>,
) -> Result<String> {
    if field == "ts" {
        let lo = parse_time_expr(low, now, tz, pos)?.timestamp();
        let hi = parse_time_expr(high, now, tz, pos)?.timestamp();
        params.push(SqlParam::Int(lo));
        params.push(SqlParam::Int(hi));
        return Ok("(e.event_ts_epoch >= ? AND e.event_ts_epoch <= ?)".to_string());
    }
    if matches!(field, "src_port" | "dst_port" | "source_id") {
        let lo = low.parse::<i64>().map_err(|_| LogforgeError::QuerySyntax {
            position: pos,
            reason: format!("invalid lower bound '{low}' for '{field}'"),
            fix: "Use integer bounds for numeric ranges.".to_string(),
        })?;
        let hi = high
            .parse::<i64>()
            .map_err(|_| LogforgeError::QuerySyntax {
                position: pos,
                reason: format!("invalid upper bound '{high}' for '{field}'"),
                fix: "Use integer bounds for numeric ranges.".to_string(),
            })?;
        let col = sql_column_for_field(field);
        params.push(SqlParam::Int(lo));
        params.push(SqlParam::Int(hi));
        return Ok(format!("({col} >= ? AND {col} <= ?)"));
    }
    let col = sql_column_for_field(field);
    params.push(SqlParam::Text(low.to_string()));
    params.push(SqlParam::Text(high.to_string()));
    Ok(format!("({col} >= ? AND {col} <= ?)"))
}

fn wildcard_to_like(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len() + 4);
    for ch in pattern.chars() {
        match ch {
            '*' => out.push('%'),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            '\\' => out.push_str("\\\\"),
            other => out.push(other),
        }
    }
    out
}

/// Quotes user text as an FTS5 double-quoted literal so FTS5 operators cannot cause syntax traps.
fn sanitize_fts5_phrase(term: &str) -> String {
    if let Some(prefix) = term.strip_suffix('*') {
        if !prefix.is_empty() && prefix.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return format!("\"{prefix}\"*");
        }
    }
    let escaped = term.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

/// Evaluates a parsed [`Expr`] in memory against a [`NormalizedEvent`] (used by streaming detection rules).
pub fn matches_event(expr: &Expr, event: &NormalizedEvent, now: DateTime<Utc>) -> bool {
    match expr {
        Expr::MatchAll => true,
        Expr::And(a, b) => matches_event(a, event, now) && matches_event(b, event, now),
        Expr::Or(a, b) => matches_event(a, event, now) || matches_event(b, event, now),
        Expr::Not(inner) => !matches_event(inner, event, now),
        Expr::Exists(field) => event_field_str(event, field).is_some(),
        Expr::FieldOp {
            field, op, value, ..
        } => match_field_op(event, field, *op, value, now),
        Expr::FieldRange {
            field, low, high, ..
        } => {
            match_field_op(event, field, CompareOp::Ge, low, now)
                && match_field_op(event, field, CompareOp::Le, high, now)
        }
        Expr::FreeText(needle) => {
            let n = needle.trim_end_matches('*').to_ascii_lowercase();
            event.message.to_ascii_lowercase().contains(&n)
                || event
                    .host
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
                || event
                    .user
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
                || event
                    .action
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
                || event
                    .process
                    .as_deref()
                    .is_some_and(|v| v.to_ascii_lowercase().contains(&n))
        }
    }
}

/// Extracts a string representation of any schema or `fields.<key>` attribute on an event.
pub fn event_field_str(event: &NormalizedEvent, field: &str) -> Option<String> {
    match field {
        "host" => event.host.clone(),
        "user" => event.user.clone(),
        "src_ip" => event.src_ip.clone(),
        "dst_ip" => event.dst_ip.clone(),
        "src_port" => event.src_port.map(|p| p.to_string()),
        "dst_port" => event.dst_port.map(|p| p.to_string()),
        "action" => event.action.clone(),
        "outcome" => event.outcome.clone(),
        "process" => event.process.clone(),
        "severity" => Some(event.severity.as_str().to_string()),
        "message" => Some(event.message.clone()),
        "source_id" => Some(event.source_id.to_string()),
        "redacted" => Some(event.redacted.to_string()),
        "demo" => Some(event.is_demo.to_string()),
        other => {
            let key = other.strip_prefix("fields.")?;
            let val = event.fields.get(key)?;
            match val {
                serde_json::Value::Null => None,
                serde_json::Value::String(s) => Some(s.clone()),
                other_val => Some(other_val.to_string()),
            }
        }
    }
}

fn match_field_op(
    event: &NormalizedEvent,
    field: &str,
    op: CompareOp,
    value: &str,
    now: DateTime<Utc>,
) -> bool {
    if field == "ts" {
        let Ok(target) = parse_time_expr(value, now, chrono_tz::UTC, 0) else {
            return false;
        };
        return cmp_ord(event.event_ts.timestamp(), target.timestamp(), op);
    }
    if matches!(field, "src_port" | "dst_port" | "source_id") {
        let Some(actual_str) = event_field_str(event, field) else {
            return false;
        };
        let (Ok(actual), Ok(expected)) = (actual_str.parse::<i64>(), value.parse::<i64>()) else {
            return false;
        };
        return cmp_ord(actual, expected, op);
    }
    if matches!(field, "src_ip" | "dst_ip") && op == CompareOp::Eq && value.contains('/') {
        let Some(ip_str) = event_field_str(event, field) else {
            return false;
        };
        return ip_matches_cidr(&ip_str, value);
    }
    let Some(actual) = event_field_str(event, field) else {
        return false;
    };
    if op == CompareOp::Eq && value.contains('*') {
        return wildcard_match(&actual, value);
    }
    let expected = if field == "severity" {
        logforge_core::Severity::parse(value)
            .map(|s| s.as_str().to_string())
            .unwrap_or_else(|| value.to_ascii_lowercase())
    } else {
        value.to_string()
    };
    cmp_ord(actual.as_str(), expected.as_str(), op)
}

fn cmp_ord<T: Ord>(a: T, b: T, op: CompareOp) -> bool {
    match op {
        CompareOp::Eq => a == b,
        CompareOp::Gt => a > b,
        CompareOp::Ge => a >= b,
        CompareOp::Lt => a < b,
        CompareOp::Le => a <= b,
    }
}

/// Checks whether an IPv4 or IPv6 literal belongs to a CIDR network.
pub fn ip_matches_cidr(ip_text: &str, cidr_text: &str) -> bool {
    let (Ok(ip), Ok(net)) = (ip_text.parse::<IpAddr>(), cidr_text.parse::<IpNet>()) else {
        return false;
    };
    net.contains(&ip)
}

fn wildcard_match(text: &str, pattern: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return text == pattern;
    }
    let mut remainder = text;
    for (idx, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if idx == 0 && !pattern.starts_with('*') {
            if let Some(rest) = remainder.strip_prefix(part) {
                remainder = rest;
                continue;
            }
            return false;
        }
        if idx == parts.len() - 1 && !pattern.ends_with('*') {
            return remainder.ends_with(part);
        }
        if let Some(found) = remainder.find(part) {
            remainder = &remainder[found + part.len()..];
        } else {
            return false;
        }
    }
    true
}

/// Interactive autocomplete candidates for the search query bar.
pub fn suggest_completions(partial: &str) -> Vec<String> {
    const FIELDS: &[&str] = &[
        "host:",
        "user:",
        "src_ip:",
        "dst_ip:",
        "src_port:",
        "dst_port:",
        "action:",
        "outcome:",
        "process:",
        "severity:",
        "message:",
        "ts>=",
        "exists:",
        "redacted:",
    ];
    let token = partial
        .rsplit_once(char::is_whitespace)
        .map(|(_, tail)| tail)
        .unwrap_or(partial);

    if let Some(sev_prefix) = token.strip_prefix("severity:") {
        return ["critical", "high", "medium", "low", "informational"]
            .into_iter()
            .filter(|s| s.starts_with(&sev_prefix.to_ascii_lowercase()))
            .map(|s| format!("severity:{s}"))
            .collect();
    }

    FIELDS
        .iter()
        .filter(|f| f.starts_with(&token.to_ascii_lowercase()))
        .map(|f| (*f).to_string())
        .collect()
}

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
