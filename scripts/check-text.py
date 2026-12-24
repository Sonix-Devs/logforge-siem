#!/usr/bin/env python3
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

HYPE = re.compile(
    r"\b(seamless(?:ly)?|powerful|robust(?:ly)?|cutting[- ]edge|leverag\w*|supercharg\w*|"
    r"unlock\w*|revolutionar\w*|game[- ]chang\w*|effortless\w*|blazing\w*|world[- ]class|"
    r"best[- ]in[- ]class|state[- ]of[- ]the[- ]art|next[- ]gen\w*|ai[- ]powered|magic\w*)\b",
    re.IGNORECASE,
)
ATTRIBUTION = re.compile(
    r"\b(skill|skills|prompt|prompts|agent|agents|assistant|llm|gpt|claude|gemini|copilot|"
    r"ai-model|anthropic|openai)\b",
    re.IGNORECASE,
)
DASHES = re.compile(r"[\u2014\u2013]")
TEXT_SUFFIXES = {".md", ".yml", ".yaml", ".toml", ".txt", ".json"}
SKIP_DIRS = {".git", "target", "node_modules", "__pycache__"}


def is_text(path: Path) -> bool:
    if path.suffix.lower() not in TEXT_SUFFIXES:
        return False
    return True


def files(root: Path):
    for path in root.rglob("*"):
        if not path.is_file():
            continue
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        if is_text(path):
            yield path


def main() -> int:
    root = ROOT if not (Path.cwd() / "scripts").exists() else Path.cwd()
    hype_hits = []
    attr_hits = []
    dash_hits = []
    for path in files(root):
        if path.name == "check-text.py":
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        for lineno, line in enumerate(text.splitlines(), start=1):
            for match in HYPE.finditer(line):
                hype_hits.append(f"{path.relative_to(root)}:{lineno}: {match.group(0)}")
            for match in ATTRIBUTION.finditer(line):
                attr_hits.append(f"{path.relative_to(root)}:{lineno}: {match.group(0)}")
            for match in DASHES.finditer(line):
                dash_hits.append(f"{path.relative_to(root)}:{lineno}: dash")
    for line in hype_hits:
        print(f"hype word: {line}", file=sys.stderr)
    for line in attr_hits:
        print(f"attribution word: {line}", file=sys.stderr)
    for line in dash_hits:
        print(f"dash: {line}", file=sys.stderr)
    print(f"{len(hype_hits)} hype words, {len(attr_hits)} attribution words, {len(dash_hits)} em/en dashes")
    return 1 if hype_hits or attr_hits or dash_hits else 0


if __name__ == "__main__":
    sys.exit(main())
