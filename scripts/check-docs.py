#!/usr/bin/env python3
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
IMAGE = re.compile(r"!\[[^\]]*\]\(([^)\s]+)\)")
HTML_SRC = re.compile(r'<(?:img|a)[^>]+(?:src|href)="([^"]+)"')
FENCE = re.compile(r"^```")
INLINE_CODE = re.compile(r"`([^`]+)`")
COMMAND = re.compile(r"^\s*(?:\$ )?(?:logforge|\./target/[a-z0-9]+/logforge)(\s.*)?$")


def doc_files(root: Path) -> list[Path]:
    files = [root / name for name in ("README.md", "CONTRIBUTING.md", "SUPPORT.md", "SECURITY.md", "CODE_OF_CONDUCT.md")]
    files += sorted((root / "docs").rglob("*.md"))
    return [path for path in files if path.exists()]


def relative_targets(text: str) -> list[tuple[int, str]]:
    found = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        images = {match.span() for match in IMAGE.finditer(line)}
        for match in IMAGE.finditer(line):
            found.append((lineno, match.group(1)))
        for match in LINK.finditer(line):
            if any(start <= match.start() and match.end() <= end for start, end in images):
                continue
            found.append((lineno, match.group(1)))
        for match in HTML_SRC.finditer(line):
            found.append((lineno, match.group(1)))
    return found


def normalise(target: str) -> str | None:
    if re.match(r"^[a-z][a-z0-9+.-]*:", target) or target.startswith("#"):
        return None
    target = target.split("#", 1)[0].split("?", 1)[0]
    if not target or re.search(r"[\s<>{}*|]", target):
        return None
    return target


def command_lines(text: str) -> list[tuple[int, str]]:
    lines = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if stripped.startswith("|") or stripped.startswith("#"):
            continue
        candidate = stripped[4:] if stripped.startswith("> ") else stripped
        if COMMAND.match(candidate):
            lines.append((lineno, candidate))
        for match in INLINE_CODE.finditer(line):
            chunk = match.group(1).strip()
            if COMMAND.match(chunk):
                lines.append((lineno, chunk))
    return lines


def documented_subcommands() -> set[str]:
    text = (ROOT / "docs" / "COMMANDS.md").read_text(encoding="utf-8")
    names = set()
    for match in re.finditer(r"^#+\s+`?([a-z][a-z-]*)`?", text, re.MULTILINE):
        names.add(match.group(1))
    for match in re.finditer(r"`logforge ([a-z][a-z-]*)", text):
        names.add(match.group(1))
    return names


def main() -> int:
    problems: list[str] = []
    link_count = 0
    command_count = 0
    known = documented_subcommands()
    for doc in doc_files(ROOT):
        text = doc.read_text(encoding="utf-8")
        name = doc.relative_to(ROOT)
        for lineno, raw in relative_targets(text):
            target = normalise(raw)
            if target is None:
                continue
            link_count += 1
            if not (doc.parent / target).resolve().exists():
                problems.append(f"{name}:{lineno}: missing path {raw}")
        for lineno, line in command_lines(text):
            command_count += 1
            words = line.replace("`", "").split()
            subcommands = [word for word in words[1:] if re.fullmatch(r"[a-z][a-z-]*", word)]
            if not subcommands:
                continue
            head = subcommands[0]
            if head in {"version", "gui", "tui", "--help", "-h", "--version", "-V"}:
                continue
            if head.startswith("-"):
                continue
            if head not in known:
                problems.append(f"{name}:{lineno}: unknown subcommand '{head}' in: {line.strip()}")
    print(f"checked {link_count} relative links and {command_count} commands across {len(doc_files(ROOT))} files")
    for line in problems:
        print(line, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
