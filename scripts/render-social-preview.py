#!/usr/bin/env python3
import re
import struct
import sys
import zlib
from pathlib import Path

WIDTH = 1280
HEIGHT = 640
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"

SANS = {
    " ": ["00000"] * 7,
    "A": ["01110", "10001", "10001", "11111", "10001", "10001", "10001"],
    "B": ["11110", "10001", "10001", "11110", "10001", "10001", "11110"],
    "C": ["01110", "10001", "10000", "10000", "10000", "10001", "01110"],
    "D": ["11110", "10001", "10001", "10001", "10001", "10001", "11110"],
    "E": ["11111", "10000", "10000", "11110", "10000", "10000", "11111"],
    "F": ["11111", "10000", "10000", "11110", "10000", "10000", "10000"],
    "G": ["01110", "10001", "10000", "10111", "10001", "10001", "01111"],
    "H": ["10001", "10001", "10001", "11111", "10001", "10001", "10001"],
    "I": ["11111", "00100", "00100", "00100", "00100", "00100", "11111"],
    "J": ["00111", "00010", "00010", "00010", "10010", "10010", "01100"],
    "K": ["10001", "10010", "10100", "11000", "10100", "10010", "10001"],
    "L": ["10000", "10000", "10000", "10000", "10000", "10000", "11111"],
    "M": ["10001", "11011", "10101", "10101", "10001", "10001", "10001"],
    "N": ["10001", "11001", "10101", "10011", "10001", "10001", "10001"],
    "O": ["01110", "10001", "10001", "10001", "10001", "10001", "01110"],
    "P": ["11110", "10001", "10001", "11110", "10000", "10000", "10000"],
    "Q": ["01110", "10001", "10001", "10001", "10101", "10010", "01101"],
    "R": ["11110", "10001", "10001", "11110", "10100", "10010", "10001"],
    "S": ["01111", "10000", "10000", "01110", "00001", "00001", "11110"],
    "T": ["11111", "00100", "00100", "00100", "00100", "00100", "00100"],
    "U": ["10001", "10001", "10001", "10001", "10001", "10001", "01110"],
    "V": ["10001", "10001", "10001", "10001", "10001", "01010", "00100"],
    "W": ["10001", "10001", "10001", "10101", "10101", "11011", "10001"],
    "X": ["10001", "10001", "01010", "00100", "01010", "10001", "10001"],
    "Y": ["10001", "10001", "01010", "00100", "00100", "00100", "00100"],
    "Z": ["11111", "00001", "00010", "00100", "01000", "10000", "11111"],
    "0": ["01110", "10001", "10011", "10101", "11001", "10001", "01110"],
    "1": ["00100", "01100", "00100", "00100", "00100", "00100", "01110"],
    "2": ["01110", "10001", "00001", "00010", "00100", "01000", "11111"],
    "3": ["11111", "00010", "00100", "00010", "00001", "10001", "01110"],
    "4": ["00010", "00110", "01010", "10010", "11111", "00010", "00010"],
    "5": ["11111", "10000", "11110", "00001", "00001", "10001", "01110"],
    "6": ["00110", "01000", "10000", "11110", "10001", "10001", "01110"],
    "7": ["11111", "00001", "00010", "00100", "01000", "01000", "01000"],
    "8": ["01110", "10001", "10001", "01110", "10001", "10001", "01110"],
    "9": ["01110", "10001", "10001", "01111", "00001", "00010", "01100"],
    "-": ["00000", "00000", "00000", "11111", "00000", "00000", "00000"],
    ".": ["00000", "00000", "00000", "00000", "00000", "00110", "00110"],
    ",": ["00000", "00000", "00000", "00000", "00110", "00110", "00100"],
    ":": ["00000", "00110", "00110", "00000", "00110", "00110", "00000"],
    "/": ["00001", "00010", "00010", "00100", "01000", "01000", "10000"],
    ">": ["01000", "00100", "00010", "00001", "00010", "00100", "01000"],
    "=": ["00000", "11111", "00000", "11111", "00000", "00000", "00000"],
}

BACKGROUND = (0x1E, 0x1E, 0x1E)
PANEL = (0x25, 0x25, 0x26)
BORDER = (0x3C, 0x3C, 0x3C)
TEXT = (0xFF, 0xFF, 0xFF)
MUTED = (0xB8, 0xB8, 0xB8)
MARK = (0x2D, 0x2D, 0x2D)
ACCENT = (0xF2, 0xA0, 0x4D)

def tokens(path):
    return re.findall(r"[A-Za-z]|-?\d+(?:\.\d+)?", path)


def flatten(path, step):
    parts = tokens(path)
    points = []
    start = None
    cursor = (0.0, 0.0)
    index = 0
    command = None
    while index < len(parts):
        token = parts[index]
        if token.isalpha():
            command = token
            index += 1
            if command == "Z":
                if start is not None:
                    points.append(start)
                    cursor = start
                command = None
            continue
        if command is None:
            index += 1
            continue
        if command in ("M", "L"):
            cursor = (float(parts[index]), float(parts[index + 1]))
            index += 2
            if command == "M":
                start = cursor
                command = "L"
            points.append(cursor)
        elif command == "H":
            cursor = (float(parts[index]), cursor[1])
            index += 1
            points.append(cursor)
        elif command == "V":
            cursor = (cursor[0], float(parts[index]))
            index += 1
            points.append(cursor)
        elif command == "C":
            x1, y1, x2, y2, x3, y3 = (float(v) for v in parts[index : index + 6])
            index += 6
            for step_index in range(1, 13):
                t = step_index / 12.0
                inv = 1.0 - t
                x = inv**3 * cursor[0] + 3 * inv * inv * t * x1 + 3 * inv * t * t * x2 + t**3 * x3
                y = inv**3 * cursor[1] + 3 * inv * inv * t * y1 + 3 * inv * t * t * y2 + t**3 * y3
                points.append((x, y))
            cursor = (x3, y3)
        elif command == "Q":
            x1, y1, x2, y2 = (float(v) for v in parts[index : index + 4])
            index += 4
            for step_index in range(1, 13):
                t = step_index / 12.0
                inv = 1.0 - t
                x = inv * inv * cursor[0] + 2 * inv * t * x1 + t * t * x2
                y = inv * inv * cursor[1] + 2 * inv * t * y1 + t * t * y2
                points.append((x, y))
            cursor = (x2, y2)
        else:
            index += 1
    return points


def mark_paths():
    svg = Path("assets/icon/logforge-siem-mark.svg").read_text()
    return [flatten(path, 0.08) for path in re.findall(r'd="([^"]*)"', svg)]


def blend(base, top, alpha):
    return tuple(
        int(round(base[i] * (1.0 - alpha) + top[i] * alpha)) for i in range(3)
    )


class Surface:
    def __init__(self, width, height, colour):
        self.width = width
        self.height = height
        self.rows = [bytearray(colour * width) for _ in range(height)]

    def set(self, x, y, colour):
        if 0 <= x < self.width and 0 <= y < self.height:
            offset = x * 3
            row = self.rows[y]
            row[offset : offset + 3] = bytes(colour)

    def fill(self, x0, y0, w, h, colour):
        for y in range(max(0, y0), min(self.height, y0 + h)):
            row = self.rows[y]
            start = max(0, x0) * 3
            end = min(self.width, x0 + w) * 3
            row[start:end] = bytes(colour) * ((end - start) // 3)

    def fill_round_rect(self, x0, y0, w, h, radius, colour):
        for dy in range(h):
            inset = 0
            if dy < radius:
                inset = radius - (radius * radius - (radius - dy) ** 2) ** 0.5
            elif dy >= h - radius:
                dist = dy - (h - radius - 1)
                inset = radius - (radius * radius - dist * dist) ** 0.5
            inset = int(round(inset))
            self.fill(x0 + inset, y0 + dy, w - inset * 2, 1, colour)

    def stroke_round_rect(self, x0, y0, w, h, radius, colour):
        self.fill_round_rect(x0, y0, w, h, radius, colour)
        self.fill_round_rect(x0 + 1, y0 + 1, w - 2, h - 2, max(0, radius - 1), BACKGROUND)

    def fill_polygon(self, points, colour):
        if len(points) < 3:
            return
        low = min(p[1] for p in points)
        high = max(p[1] for p in points)
        for y in range(max(0, int(low)), min(self.height, int(high) + 1)):
            crossings = []
            for index in range(len(points)):
                ax, ay = points[index - 1]
                bx, by = points[index]
                if (ay <= y < by) or (by <= y < ay):
                    crossings.append(ax + (y - ay) * (bx - ax) / (by - ay))
            crossings.sort()
            for pair in range(0, len(crossings) - 1, 2):
                left = max(0, int(crossings[pair]))
                right = min(self.width, int(crossings[pair + 1]) + 1)
                if right > left:
                    self.fill(left, y, right - left, 1, colour)

    def text(self, x, y, value, colour, scale):
        cursor = x
        for character in value.upper():
            glyph = SANS.get(character, SANS[" "])
            for row_index, bits in enumerate(glyph):
                for col_index in range(5):
                    if bits[col_index] == "1":
                        self.fill(
                            cursor + col_index * scale,
                            y + row_index * scale,
                            scale,
                            scale,
                            colour,
                        )
            cursor += 6 * scale

    def gradient(self, x0, y0, w, h, top, bottom):
        for dy in range(h):
            mix = dy / max(1, h - 1)
            colour = blend(top, bottom, mix)
            self.fill(x0, y0 + dy, w, 1, colour)

    def to_png(self):
        raw = bytearray()
        for row in self.rows:
            raw.append(0)
            for x in range(self.width):
                raw.extend(row[x * 3 : x * 3 + 3])
                raw.append(0xFF)
        return png_bytes(self.width, self.height, bytes(raw))


def chunk(kind, payload):
    body = kind + payload
    return struct.pack(">I", len(payload)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)


def png_bytes(width, height, rgba):
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return (
        PNG_SIGNATURE
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(rgba, 9))
        + chunk(b"IEND", b"")
    )


def draw_mark(surface, x0, y0, w, h, colour):
    points = [point for polygon in mark_paths() for point in polygon]
    if not points:
        return
    low_x = min(p[0] for p in points)
    high_x = max(p[0] for p in points)
    low_y = min(p[1] for p in points)
    high_y = max(p[1] for p in points)
    span_x = high_x - low_x or 1.0
    span_y = high_y - low_y or 1.0
    scale = min(w / span_x, h / span_y) * 0.82
    offset_x = x0 + (w - span_x * scale) / 2.0
    offset_y = y0 + (h - span_y * scale) / 2.0
    for polygon in mark_paths():
        mapped = [
            (offset_x + (px - low_x) * scale, offset_y + (py - low_y) * scale)
            for px, py in polygon
        ]
        surface.fill_polygon(mapped, colour)


def main() -> int:
    if len(sys.argv) != 2:
        raise SystemExit("usage: render-social-preview.py OUT.png")
    destination = Path(sys.argv[1])
    surface = Surface(WIDTH, HEIGHT, BACKGROUND)

    surface.gradient(0, 0, WIDTH, HEIGHT, (0x2A, 0x2A, 0x2A), BACKGROUND)
    surface.fill_round_rect(96, 96, 1088, 448, 28, PANEL)
    surface.stroke_round_rect(96, 96, 1088, 448, 28, BORDER)
    surface.fill(96, 96, 1088, 6, BORDER)
    surface.fill(96, 96, 220, 6, TEXT)

    surface.fill_round_rect(136, 144, 72, 72, 16, MARK)
    draw_mark(surface, 136, 144, 72, 72, TEXT)
    surface.text(224, 156, "LOGFORGE-SIEM", TEXT, 4)
    surface.text(228, 206, "EVERY EVENT, ONE PLACE", MUTED, 2)
    surface.text(
        136,
        288,
        "SEARCH ONE MILLION EVENTS",
        TEXT,
        3,
    )
    surface.text(
        136,
        336,
        "WITHOUT LEAVING THE TERMINAL",
        TEXT,
        3,
    )
    surface.text(
        136,
        404,
        "CLI, TUI AND DESKTOP - LOCAL SQLITE FTS5",
        MUTED,
        2,
    )
    surface.text(
        136,
        436,
        "CORRELATION RULES - CASES - REDACTION",
        MUTED,
        2,
    )

    surface.fill_round_rect(720, 168, 420, 300, 20, BACKGROUND)
    surface.stroke_round_rect(720, 168, 420, 300, 20, BORDER)
    lines = [
        ("SEVERITY >= HIGH", ACCENT),
        ("AND HOST:BASTION01", TEXT),
        ("", TEXT),
        ("12:04:11  SSHD   FAILED PASSWORD", MUTED),
        ("12:04:12  SSHD   FAILED PASSWORD", MUTED),
        ("12:04:13  SSHD   FAILED PASSWORD", MUTED),
        ("12:04:19  DB01   CONNECTION OK", MUTED),
        ("12:05:02  WEB02  GET /API 200", MUTED),
    ]
    for index, (line, colour) in enumerate(lines):
        if line:
            surface.text(752, 200 + index * 30, line, colour, 2)

    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(surface.to_png())
    print(f"{destination} {WIDTH}x{HEIGHT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
