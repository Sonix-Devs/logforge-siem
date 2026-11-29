#!/usr/bin/env bash
set -euo pipefail

python3 - "$@" <<'PY'
import os
import re
import sys

WORKFLOW_SHA_TRAILER = re.compile(r'@[0-9a-f]{40}\s+#\s+\S+\s*$')


def scan_rust(path: str, code: str) -> list[tuple[int, str]]:
    hits = []
    i = 0
    n = len(code)
    line = 1
    while i < n:
        ch = code[i]
        if ch == '\n':
            line += 1
            i += 1
            continue
        if ch in ('r', 'b'):
            if ch == 'b' and i + 1 < n and code[i + 1] == 'r':
                j = i + 2
            elif ch == 'r':
                j = i + 1
            else:
                j = -1
            if j != -1:
                hashes = 0
                while j < n and code[j] == '#':
                    hashes += 1
                    j += 1
                if j < n and code[j] == '"':
                    j += 1
                    closing = '"' + ('#' * hashes)
                    end = code.find(closing, j)
                    if end != -1:
                        seg = code[i:end + len(closing)]
                        line += seg.count('\n')
                        i = end + len(closing)
                        continue
            if ch == 'b' and i + 1 < n and code[i + 1] == '"':
                j = i + 2
                while j < n:
                    if code[j] == '\\':
                        if j + 1 < n and code[j + 1] == '\n':
                            line += 1
                        j += 2
                    elif code[j] == '"':
                        j += 1
                        break
                    else:
                        if code[j] == '\n':
                            line += 1
                        j += 1
                i = j
                continue
            if ch == 'b' and i + 1 < n and code[i + 1] == "'":
                j = i + 2
                if j < n and code[j] == '\\':
                    j += 2
                else:
                    j += 1
                if j < n and code[j] == "'":
                    j += 1
                i = j
                continue
        if ch == '"':
            i += 1
            while i < n:
                if code[i] == '\\':
                    if i + 1 < n and code[i + 1] == '\n':
                        line += 1
                    i += 2
                elif code[i] == '"':
                    i += 1
                    break
                else:
                    if code[i] == '\n':
                        line += 1
                    i += 1
            continue
        if ch == "'":
            if i + 2 < n and code[i + 1] != '\\' and code[i + 2] == "'":
                i += 3
                continue
            if i + 1 < n and code[i + 1] == '\\':
                j = i + 2
                while j < n and code[j] != "'" and code[j] != '\n':
                    j += 1
                if j < n and code[j] == "'":
                    i = j + 1
                    continue
            i += 1
            continue
        if ch == '/' and i + 1 < n and code[i + 1] == '/':
            end = code.find('\n', i)
            snippet = code[i:] if end == -1 else code[i:end]
            hits.append((line, snippet.strip()))
            if end == -1:
                break
            i = end
            continue
        if ch == '/' and i + 1 < n and code[i + 1] == '*':
            hits.append((line, '/* ... */'))
            depth = 1
            i += 2
            while i < n and depth > 0:
                if code[i] == '\n':
                    line += 1
                if code[i] == '/' and i + 1 < n and code[i + 1] == '*':
                    depth += 1
                    i += 2
                elif code[i] == '*' and i + 1 < n and code[i + 1] == '/':
                    depth -= 1
                    i += 2
                else:
                    i += 1
            continue
        i += 1
    return hits


def scan_sql(code: str) -> list[tuple[int, str]]:
    hits = []
    i = 0
    n = len(code)
    line = 1
    while i < n:
        ch = code[i]
        if ch == '\n':
            line += 1
            i += 1
            continue
        if ch in ("'", '"'):
            q = ch
            i += 1
            while i < n:
                if code[i] == '\n':
                    line += 1
                if code[i] == q:
                    if i + 1 < n and code[i + 1] == q:
                        i += 2
                        continue
                    i += 1
                    break
                i += 1
            continue
        if ch == '-' and i + 1 < n and code[i + 1] == '-':
            end = code.find('\n', i)
            snippet = code[i:] if end == -1 else code[i:end]
            hits.append((line, snippet.strip()))
            if end == -1:
                break
            i = end
            continue
        if ch == '/' and i + 1 < n and code[i + 1] == '*':
            hits.append((line, '/* ... */'))
            end = code.find('*/', i + 2)
            if end == -1:
                break
            line += code[i:end + 2].count('\n')
            i = end + 2
            continue
        i += 1
    return hits


def unquoted_hash_index(line_text: str) -> int:
    in_single = False
    in_double = False
    i = 0
    n = len(line_text)
    while i < n:
        c = line_text[i]
        if c == '\\' and in_double:
            i += 2
            continue
        if c == "'" and not in_double:
            in_single = not in_single
        elif c == '"' and not in_single:
            in_double = not in_double
        elif c == '#' and not in_single and not in_double:
            if i == 0 or line_text[i - 1].isspace():
                return i
        i += 1
    return -1


def scan_hash_lines(rel_path: str, text: str) -> list[tuple[int, str]]:
    hits = []
    is_workflow = rel_path.replace('\\', '/').startswith('.github/workflows/')
    for idx, raw_line in enumerate(text.splitlines(), 1):
        if idx == 1 and raw_line.startswith('#!'):
            continue
        pos = unquoted_hash_index(raw_line)
        if pos != -1:
            if is_workflow and WORKFLOW_SHA_TRAILER.search(raw_line):
                continue
            hits.append((idx, raw_line[pos:].strip()))
    return hits


def check_file(rel_path: str) -> list[tuple[str, int, str]]:
    norm = rel_path.replace('\\', '/')
    if norm.startswith('./'):
        norm = norm[2:]
    base = os.path.basename(norm)
    if (
        norm.startswith('.git/')
        or norm.startswith('target/')
        or norm.startswith('examples/logs/')
        or norm.endswith('.md')
        or norm.endswith('.png')
        or norm.endswith('.jpg')
        or norm.endswith('.svg')
        or norm.endswith('.ico')
        or norm.endswith('.icns')
        or base in ('LICENSE', '.gitkeep')
    ):
        return []
    if norm == 'scripts/check-no-comments.sh':
        with open(rel_path, 'r', encoding='utf-8') as fh:
            first_lines = fh.read().splitlines()
        errs = []
        for idx, l in enumerate(first_lines, 1):
            if idx == 1 and l.startswith('#!'):
                continue
            if l.lstrip().startswith('#') and not l.lstrip().startswith('#!'):
                errs.append((norm, idx, l.strip()))
        return errs

    try:
        with open(rel_path, 'r', encoding='utf-8') as fh:
            content = fh.read()
    except UnicodeDecodeError:
        return []

    violations = []
    if norm.endswith('.rs'):
        for ln, snip in scan_rust(norm, content):
            violations.append((norm, ln, snip))
    elif norm.endswith('.sql'):
        for ln, snip in scan_sql(content):
            violations.append((norm, ln, snip))
    elif (
        norm.endswith(('.yml', '.yaml', '.toml', '.sh', '.py', '.desktop', '.ini', '.cfg'))
        or base in ('Makefile', '.editorconfig', '.gitignore', 'CODEOWNERS')
    ):
        for ln, snip in scan_hash_lines(norm, content):
            violations.append((norm, ln, snip))
    return violations


targets = sys.argv[1:]
all_violations = []
if targets:
    for t in targets:
        all_violations.extend(check_file(t))
else:
    for root, dirs, files in os.walk('.'):
        dirs[:] = [d for d in dirs if d not in ('.git', 'target', 'dist')]
        for f in sorted(files):
            all_violations.extend(check_file(os.path.join(root, f)))

if all_violations:
    for path, ln, snip in all_violations:
        print(f"{path}:{ln}: disallowed comment found: {snip}", file=sys.stderr)
    sys.exit(1)
PY
