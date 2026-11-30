#!/usr/bin/env python3
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IMAGES = ROOT / "docs" / "images"
NAMES = [
    "architecture",
    "flow",
    "data-model",
    "alert-states",
    "detection-rules",
    "front-ends",
    "ingestion",
]
MIN_FONT = 20
WIDTH_CEILING = 760


def check(name: str) -> list[str]:
    path = IMAGES / f"{name}.svg"
    if not path.exists():
        return [f"missing {path.relative_to(ROOT)}"]
    text = path.read_text(encoding="utf-8")
    problems = []
    if "foreignObject" in text:
        problems.append(f"{name}: uses foreignObject, which GitHub strips")
    for marker in ("http://", "https://", "<image"):
        for line in text.splitlines():
            if marker in line and "xmlns" not in line:
                problems.append(f"{name}: external reference {marker}")
                break
    try:
        root = ET.fromstring(text)
    except ET.ParseError as error:
        return [f"{name}: not valid XML ({error})"]
    if root.tag != "{http://www.w3.org/2000/svg}svg":
        problems.append(f"{name}: root element is not svg")
    width = int(float(root.get("width", "0")))
    if width > WIDTH_CEILING:
        problems.append(f"{name}: {width} wide, above the {WIDTH_CEILING} ceiling")
    fonts = [
        float(node.get("font-size", "0"))
        for node in root.iter("{http://www.w3.org/2000/svg}text")
    ]
    if not fonts:
        problems.append(f"{name}: no text elements")
    for size in fonts:
        if size < MIN_FONT:
            problems.append(f"{name}: text at {size} units, under the {MIN_FONT} floor")
            break
    if "<text" not in text:
        problems.append(f"{name}: text is not kept as text")
    return problems


def main() -> int:
    problems = []
    for name in NAMES:
        problems.extend(check(name))
    for line in problems:
        print(line, file=sys.stderr)
    print(f"checked {len(NAMES)} rendered diagrams")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
