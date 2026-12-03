use super::*;
use crate::lexer::{tokenize, Token, TokenKind};

pub const MAX_NESTING: usize = 64;

struct Parser {
    tokens: Vec<Token>,
    idx: usize,
    input_len: usize,
    depth: usize,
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

    fn enter(&mut self, position: usize) -> Result<()> {
        if self.depth >= MAX_NESTING {
            return Err(LogforgeError::QuerySyntax {
                position,
                reason: format!("expression nests deeper than {MAX_NESTING} levels"),
                fix: "Simplify the query or split it into several searches.".to_string(),
            });
        }
        self.depth += 1;
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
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
                self.enter(pos)?;
                let inner = self.parse_unary()?;
                self.leave();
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
                self.enter(tok.pos)?;
                if matches!(self.peek().map(|t| &t.kind), Some(TokenKind::RParen)) {
                    self.leave();
                    return Err(LogforgeError::QuerySyntax {
                        position: tok.pos,
                        reason: "empty parentheses are not allowed".to_string(),
                        fix: "Put at least one search term inside '(' and ')'.".to_string(),
                    });
                }
                let inner = self.parse_or()?;
                self.leave();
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

pub fn parse_query(input: &str) -> Result<Expr> {
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        tokens,
        idx: 0,
        input_len: input.len(),
        depth: 0,
    };
    parser.parse_query()
}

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
