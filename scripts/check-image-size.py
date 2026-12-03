#!/usr/bin/env python3
import struct
import sys
from pathlib import Path

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
LIMIT_BYTES = 500 * 1024


def read_size(data: bytes) -> tuple[int, int]:
    if not data.startswith(PNG_SIGNATURE):
        raise SystemExit("not a PNG file")
    width, height = struct.unpack(">II", data[16:24])
    return width, height


def main() -> int:
    paths = [Path(arg) for arg in sys.argv[1:]]
    if not paths:
        raise SystemExit("usage: check-image-size.py FILE [FILE ...]")
    failures = 0
    for path in paths:
        data = path.read_bytes()
        width, height = read_size(data)
        size_kb = len(data) / 1024
        problem = ""
        if len(data) >= LIMIT_BYTES:
            problem = f"is {size_kb:.0f} KB, over the 500 KB limit"
        elif width == 0 or height == 0:
            problem = "has a zero dimension"
        if problem:
            print(f"{path} {problem}")
            failures += 1
        else:
            print(f"{path} {width}x{height} {size_kb:.0f} KB")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
