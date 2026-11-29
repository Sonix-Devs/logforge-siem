#!/usr/bin/env python3
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LABELS = ROOT / ".github" / "labels.yml"
START = "<!-- labels:start -->"
END = "<!-- labels:end -->"


def parse_labels(text: str) -> list[tuple[str, str, str]]:
    labels = []
    name = None
    color = None
    description = None
    for raw in text.splitlines():
        if not raw.strip():
            continue
        if not raw.startswith(" "):
            name = raw.rstrip(":").strip()
            color = None
            description = None
            continue
        key, _, value = raw.strip().partition(":")
        value = value.strip().strip('"')
        if key == "color":
            color = value
        elif key == "description":
            description = value
            labels.append((name, color or "FFFFFF", description))
    return labels


def table(labels: list[tuple[str, str, str]]) -> str:
    lines = [START, "| Label | Meaning |", "|---|---|"]
    for name, _color, description in labels:
        lines.append(f"| `{name}` | {description} |")
    lines.append(END)
    return "\n".join(lines)


def main() -> int:
    labels = parse_labels(LABELS.read_text(encoding="utf-8"))
    if not labels:
        print("no labels parsed", file=sys.stderr)
        return 1
    rendered = table(labels)
    path = ROOT / "CONTRIBUTING.md"
    text = path.read_text(encoding="utf-8")
    if START not in text or END not in text:
        print("label markers missing from CONTRIBUTING.md", file=sys.stderr)
        return 1
    head, rest = text.split(START, 1)
    _old, tail = rest.split(END, 1)
    updated = head + rendered + tail
    if len(sys.argv) > 1 and sys.argv[1] == "--check":
        if updated != text:
            print("CONTRIBUTING label table is stale; run scripts/render-labels.py", file=sys.stderr)
            return 1
        print(f"label table matches {len(labels)} labels")
        return 0
    path.write_text(updated, encoding="utf-8")
    print(f"wrote {len(labels)} labels into CONTRIBUTING.md")
    return 0


if __name__ == "__main__":
    sys.exit(main())
