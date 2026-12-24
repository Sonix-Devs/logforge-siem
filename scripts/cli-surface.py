#!/usr/bin/env python3
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CAMEL = re.compile(r"(?<!^)(?=[A-Z])")


def kebab(name: str) -> str:
    return CAMEL.sub("-", name).lower()


def enums(text: str) -> dict[str, list[dict]]:
    result: dict[str, list[dict]] = {}
    enum = None
    depth = 0
    variant = None
    attrs = ""
    for raw in text.splitlines():
        if enum is None:
            match = re.search(r"pub enum (\w+)\s*\{", raw)
            if not match:
                continue
            enum = match.group(1)
            result.setdefault(enum, [])
            depth = raw.count("{") - raw.count("}")
            if depth <= 0:
                enum = None
            continue
        if depth == 1:
            single = re.match(r"^    ([A-Z][A-Za-z0-9]*)\s*\{\s*(.+?)\s*\}\s*,?\s*$", raw)
            if single:
                entry = {"name": kebab(single.group(1)), "fields": [], "nested": None}
                for part in re.split(r",\s*(?![^<>]*>)", single.group(2)):
                    key, _, ty = part.partition(":")
                    if key.strip():
                        entry["fields"].append(parse_field(key.strip(), ty, ""))
                result[enum].append(entry)
                continue
            match = re.match(r"^    ([A-Z][A-Za-z0-9]*)\s*,?\s*(\{|\()?\s*$", raw)
            if match:
                variant = {"name": kebab(match.group(1)), "fields": [], "nested": None}
                result[enum].append(variant)
                if match.group(2) is None:
                    variant = None
                depth += raw.count("{") - raw.count("}")
                continue
        elif depth == 2 and variant is not None:
            attr = re.match(r"^        #\[arg\((?P<body>.*)\)\]\s*$", raw)
            if attr:
                attrs = attr.group("body")
                continue
            nested = re.match(r"^        action: (\w+),\s*$", raw)
            if nested:
                variant["nested"] = nested.group(1)
                attrs = ""
                continue
            field = re.match(r"^        (?:pub )?(?P<name>\w+):\s*(?P<ty>[^,]+),\s*$", raw)
            if field:
                variant["fields"].append(parse_field(field.group("name"), field.group("ty"), attrs))
                attrs = ""
        depth += raw.count("{") - raw.count("}")
        if depth <= 1:
            variant = None
        if depth <= 0:
            enum = None
    return result


def parse_field(name: str, ty: str, attrs: str) -> dict:
    ty = ty.strip()
    long = re.search(r"long(?:\s*=\s*\"([^\"]+)\")?", attrs)
    default = re.search(r'default_value\s*=\s*"([^"]*)"', attrs) or re.search(r"default_value_t\s*=\s*([^,\]]+)", attrs)
    env = re.search(r'env\s*=\s*"([^"]+)"', attrs)
    return {
        "name": name,
        "ty": ty,
        "long": bool(long),
        "flag": long.group(1) if long and long.group(1) else name.replace("_", "-"),
        "default": default.group(1) if default else None,
        "env": env.group(1) if env else None,
        "positional": not long and ty != "bool",
    }


def flatten(parsed: dict[str, list[dict]], entries: list[dict], prefix: str, depth: int) -> list[dict]:
    rows = []
    for entry in entries:
        path = f"{prefix}{entry['name']}".strip()
        if entry["nested"] and depth < 4:
            rows.extend(flatten(parsed, parsed.get(entry["nested"], []), path + " ", depth + 1))
        else:
            rows.append({"path": path, "fields": entry["fields"]})
    return rows


def surface(root: Path) -> list[dict]:
    parsed = enums((root / "src" / "cli" / "src" / "args.rs").read_text(encoding="utf-8"))
    return flatten(parsed, parsed.get("Commands", []), "", 0)


def usage(fields: list[dict]) -> str:
    parts = [f"<{field['name'].replace('_', ' ')}>" for field in fields if field["positional"]]
    for field in fields:
        if not field["long"]:
            continue
        flag = "--" + field["flag"]
        if field["default"] is not None:
            value = f" {field['default']}" if field["default"] else ""
            parts.append(f"[{flag}{value}]")
        elif field["ty"] == "bool":
            parts.append(f"[{flag}]")
        else:
            parts.append(f"[{flag} <{field['name'].replace('_', ' ')}>]")
    return " ".join(parts)


DESCRIPTIONS = {
    "gui": "Launch the desktop application.",
    "tui": "Launch the full-screen terminal interface.",
    "source": "Register, inspect, and test log sources.",
    "ingest": "Read files or directories into the event store.",
    "search": "Run a query against normalized events.",
    "query": "Save, run, and move named queries.",
    "schema": "Inspect the built-in parsers and try a sample line.",
    "rule": "Create, test, version, and move detection rules.",
    "alert": "Work the alert queue.",
    "case": "Work investigation cases, notes, tasks, and exports.",
    "dashboard": "Inspect and export custom dashboards.",
    "retention": "Set and run per-group retention policies.",
    "storage": "Inspect and compact the database file.",
    "notifier": "Install and drive the background notifier.",
    "audit": "Verify the hash chain and read audit rows.",
    "config": "Read, validate, and move settings.",
    "backup": "Create and restore online database copies.",
    "demo": "Load or remove synthetic demo data.",
    "doctor": "Run offline health checks.",
    "version": "Print the version, operating system, and architecture.",
    "completions": "Write shell completion scripts.",
    "manpage": "Write the manual page.",
}

INTRO_LINES = [
    '# Command reference',
    '',
    'Every command accepts `--db <path>` (`LOGFORGE_DB`) to choose the database file',
    'and `--format table|json|csv` to choose the output. The list below is generated',
    'from `src/cli/src/args.rs` by `scripts/cli-surface.py --write`; change the',
    'argument definitions, not this file.',
    '',
    'Exit codes',
    '',
    '| Code | Meaning |',
    '|---|---|',
    '| `0` | Success |',
    '| `2` | Rejected input: validation, query syntax, or a listener bound outside loopback |',
    '| `3` | The requested record does not exist |',
    '| `4` | `audit verify` found a broken hash chain |',
    '| `5` | Storage or filesystem failure |',
    '| `6` | A line or a file could not be parsed |',
    '',
    'Commands',
]


def render(rows: list[dict]) -> str:
    grouped: dict[str, list[str]] = {}
    for row in rows:
        top = row["path"].split()[0]
        grouped.setdefault(top, []).append(f"logforge {row['path']} {usage(row['fields'])}".strip())
    order = [name for name in DESCRIPTIONS if name in grouped]
    order += sorted(name for name in grouped if name not in DESCRIPTIONS)
    blocks = []
    for name in order:
        body = "\n".join(sorted(set(grouped[name])))
        blocks.append(f"### {name}\n\n{DESCRIPTIONS.get(name, '')}\n\n```\n{body}\n```")
    head = "\n".join(f"## {line}" if line in ("Exit codes", "Commands") else line for line in INTRO_LINES)
    return head + "\n\n" + "\n\n".join(blocks) + "\n"


def main() -> int:
    root = ROOT if not (Path.cwd() / "src" / "cli" / "src" / "args.rs").exists() else Path.cwd()
    rows = surface(root)
    target = root / "docs" / "COMMANDS.md"
    if "--write" in sys.argv:
        target.write_text(render(rows), encoding="utf-8")
        print(f"wrote {len(rows)} command paths into {target.relative_to(root)}")
        return 0
    check = "--check" in sys.argv
    if check:
        text = target.read_text(encoding="utf-8")
        missing = [row["path"] for row in rows if f"logforge {row['path']}" not in text]
        for path in missing:
            print(f"docs/COMMANDS.md has no entry for 'logforge {path}'", file=sys.stderr)
        stale = text != render(rows)
        if stale:
            print("docs/COMMANDS.md does not match the arguments; run scripts/cli-surface.py --write", file=sys.stderr)
        print(f"{len(rows)} command paths, {len(missing)} undocumented")
        return 1 if missing or stale else 0
    for row in rows:
        print(f"`logforge {row['path']} {usage(row['fields'])}`".strip())
    return 0


if __name__ == "__main__":
    sys.exit(main())
