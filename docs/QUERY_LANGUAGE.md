# Query Language Specification

`logforge-query` compiles search strings into parameterized SQL (`?` placeholders only) plus FTS5 `MATCH`. Syntax errors report the exact 0-based byte offset in `LogforgeError::QuerySyntax`.

## Grammar overview

```text
query      := expr*                              (implicit AND between adjacent expressions)
expr       := or_expr
or_expr    := and_expr ("OR" and_expr)*
and_expr   := unary_expr ("AND"? unary_expr)*
unary_expr := "NOT" unary_expr | primary
primary    := "(" or_expr ")"
            | "exists:" field
            | field ":" "[" scalar "TO" scalar "]"
            | field (":" | "=" | ">" | ">=" | "<" | "<=") scalar
            | phrase
            | word
```

## Supported fields

- Core columns: `ts`, `host`, `user`, `src_ip`, `dst_ip`, `src_port`, `dst_port`, `action`, `outcome`, `process`, `severity`, `message`, `source_id`, `redacted`, `demo`.
- Dynamic JSON fields: `fields.<alphanumeric_key>` (compiled to `json_extract(e.fields_json, ?)`).

## Special predicates

- **CIDR containment:** `src_ip:10.0.0.0/8` or `dst_ip:2001:db8::/32` validates the CIDR network at compile time and binds it to the deterministic SQLite scalar `ip_in_cidr(column, ?)`.
- **Relative time:** `ts>=-15m`, `ts>=-2h`, `ts>=-7d`, `ts<now`.
- **Wildcards:** `host:web*` or `fields.http_path:*../*` escapes `%`, `_`, and `\` before binding to `LIKE ? ESCAPE '\'`.
- **Free text:** bare words and `"quoted phrases"` are escaped as FTS5 phrase literals and bound to `events_fts MATCH ?`.
