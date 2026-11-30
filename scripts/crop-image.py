#!/usr/bin/env python3
import struct
import sys
import zlib
from pathlib import Path

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def read_chunks(data: bytes):
    if not data.startswith(PNG_SIGNATURE):
        raise SystemExit("not a PNG file")
    offset = len(PNG_SIGNATURE)
    while offset < len(data):
        (length,) = struct.unpack(">I", data[offset : offset + 4])
        kind = data[offset + 4 : offset + 8]
        payload = data[offset + 8 : offset + 8 + length]
        yield kind, payload
        offset += 12 + length


def paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def unfilter(raw: bytes, width: int, height: int, channels: int) -> list[bytearray]:
    stride = width * channels
    rows: list[bytearray] = []
    previous = bytearray(stride)
    offset = 0
    for _ in range(height):
        filter_type = raw[offset]
        offset += 1
        line = bytearray(raw[offset : offset + stride])
        offset += stride
        if filter_type == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 0xFF
        elif filter_type == 2:
            for i in range(stride):
                line[i] = (line[i] + previous[i]) & 0xFF
        elif filter_type == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + previous[i]) >> 1)) & 0xFF
        elif filter_type == 4:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                upper_left = previous[i - channels] if i >= channels else 0
                line[i] = (line[i] + paeth(left, previous[i], upper_left)) & 0xFF
        elif filter_type != 0:
            raise SystemExit(f"unsupported filter {filter_type}")
        rows.append(line)
        previous = line
    return rows


def chunk(kind: bytes, payload: bytes) -> bytes:
    body = kind + payload
    return struct.pack(">I", len(payload)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)


def write_png(path: Path, width: int, height: int, rows: list[bytearray]) -> None:
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    raw = b"".join(b"\x00" + bytes(row) for row in rows)
    data = (
        PNG_SIGNATURE
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )
    path.write_bytes(data)


def main() -> int:
    if len(sys.argv) != 7:
        raise SystemExit("usage: crop-image.py IN OUT_X OUT_Y WIDTH HEIGHT OUT")
    source = Path(sys.argv[1])
    x0, y0, crop_w, crop_h = (int(value) for value in sys.argv[2:6])
    destination = Path(sys.argv[6])

    chunks = list(read_chunks(source.read_bytes()))
    header = next(payload for kind, payload in chunks if kind == b"IHDR")
    width, height, depth, colour_type = struct.unpack(">IIBB", header[:10])
    if depth != 8 or colour_type != 6:
        raise SystemExit("expected an 8-bit RGBA PNG")
    compressed = b"".join(payload for kind, payload in chunks if kind == b"IDAT")
    rows = unfilter(zlib.decompress(compressed), width, height, 4)

    x1 = min(x0 + crop_w, width)
    y1 = min(y0 + crop_h, height)
    if x0 >= x1 or y0 >= y1:
        raise SystemExit("crop rectangle lies outside the image")
    cropped = [bytearray(row[x0 * 4 : x1 * 4]) for row in rows[y0:y1]]
    write_png(destination, x1 - x0, y1 - y0, cropped)
    print(f"{destination} {x1 - x0}x{y1 - y0}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
