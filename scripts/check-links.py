#!/usr/bin/env python3
import re
import sys
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIP_DIRS = {".git", "target", "node_modules", ".venv", "__pycache__", "dist"}
MD_LINK = re.compile(r"\[[^\]]*\]\(([^)\n]+)\)")
HTML_LINK = re.compile(r"(?:src|href)\s*=\s*[\"']([^\"']+)[\"']")
SCHEME = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")


def strip_fences(text):
    out = []
    fenced = False
    for line in text.splitlines():
        if line.lstrip().startswith("```") or line.lstrip().startswith("~~~"):
            fenced = not fenced
            continue
        if not fenced:
            out.append(line)
    return "\n".join(out)


def slugify(heading):
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    for ch in ("`", "*", "~"):
        text = text.replace(ch, "")
    text = re.sub(r"<[^>]+>", "", text)
    text = text.strip().lower()
    kept = "".join(ch for ch in text if ch.isalnum() or ch in (" ", "-", "_"))
    return kept.replace(" ", "-")


def anchors_for(path):
    slugs = set()
    counts = {}
    for line in strip_fences(path.read_text(encoding="utf-8")).splitlines():
        stripped = line.lstrip()
        if stripped.startswith("#"):
            m = re.match(r"^#{1,6}\s+(.+?)\s*#*$", stripped)
            if m:
                base = slugify(m.group(1))
                n = counts.get(base, 0)
                slug = base if n == 0 else f"{base}-{n}"
                counts[base] = n + 1
                slugs.add(slug)
    return slugs


def targets_in(text):
    found = []
    clean = strip_fences(text)
    for m in MD_LINK.finditer(clean):
        raw = m.group(1).strip()
        if raw.startswith("<") and ">" in raw:
            dest = raw[1 : raw.index(">")]
        else:
            dest = raw.split()[0] if raw.split() else ""
        found.append((m.group(0), dest))
    for m in HTML_LINK.finditer(clean):
        found.append((m.group(0), m.group(1).strip()))
    return found


def markdown_files(root):
    out = []
    for path in sorted(root.rglob("*.md")):
        if any(part in SKIP_DIRS for part in path.relative_to(root).parts[:-1]):
            continue
        out.append(path)
    return out


def check_links(root):
    root = root.resolve()
    files = markdown_files(root)
    anchor_cache = {}
    problems = []
    checked = 0

    def anchors(path):
        key = str(path)
        if key not in anchor_cache:
            anchor_cache[key] = anchors_for(path)
        return anchor_cache[key]

    for md in files:
        text = md.read_text(encoding="utf-8")
        rel = md.relative_to(root).as_posix()
        for snippet, dest in targets_in(text):
            if not dest or dest.startswith("//") or SCHEME.match(dest):
                continue
            checked += 1
            target_part, sep, frag = dest.partition("#")
            target_part = target_part.split("?", 1)[0]
            target_part = urllib.parse.unquote(target_part)
            if target_part:
                target_path = (md.parent / target_part).resolve()
                try:
                    target_path.relative_to(root)
                except ValueError:
                    problems.append(f"{rel}: link leaves repository: {snippet}")
                    continue
                if not target_path.exists():
                    problems.append(f"{rel}: missing link target {target_part}")
                    continue
            else:
                target_path = md
            if sep and frag:
                frag_dec = urllib.parse.unquote(frag)
                if target_path.is_file() and target_path.suffix.lower() == ".md":
                    if frag_dec not in anchors(target_path):
                        problems.append(f"{rel}: missing anchor #{frag_dec} in {target_path.relative_to(root)}")

    docs_dir = root / "docs"
    docs_readme = docs_dir / "README.md"
    if docs_readme.exists():
        linked = set()
        for _snippet, dest in targets_in(docs_readme.read_text(encoding="utf-8")):
            p = (docs_readme.parent / dest.partition("#")[0]).resolve()
            linked.add(p)
        for page in sorted(docs_dir.glob("*.md")):
            if page.name != "README.md" and page.resolve() not in linked:
                problems.append(f"docs/README.md: missing index entry for docs/{page.name}")

    return checked, len(files), problems


def main():
    root = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT
    checked, file_count, problems = check_links(root)
    for problem in problems:
        print(problem, file=sys.stderr)
    print(f"checked {checked} relative links in {file_count} markdown files ({len(problems)} problems)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
