#!/usr/bin/env python3
import argparse
import html
import math
import sys
from dataclasses import dataclass, field
from pathlib import Path

# The diagrams use the same neutral palette as the app: no brand hue.
# CANVAS is the dark theme base, the glass values are its raised surface.
CANVAS = "#1E1E1E"
GRID_MINOR = "#262626"
GRID_MAJOR = "#313131"
GLASS_TOP = "#333333"
GLASS_BOTTOM = "#232323"
GLASS_BORDER = "#5A5A5A"
EDGE = "#B8B8B8"
TEXT = "#FFFFFF"
TEXT_DIM = "#D0D0D0"
TEXT_MUTED = "#9E9E9E"
PURE_WHITE = "#FFFFFF"

# The five layers take five slots of the categorical data palette, so the
# diagram is not inventing colours the application does not already own.
LAYER_COLORS = {
    "ui": "#6EA2F2",
    "service": "#F2A04D",
    "pipeline": "#4CC796",
    "storage": "#F07AA3",
    "audit": "#A58AF0",
}

FONT = "system-ui, -apple-system, Segoe UI, DejaVu Sans, Arial, sans-serif"
FONT_MONO = "ui-monospace, SFMono-Regular, Menlo, DejaVu Sans Mono, monospace"

TITLE_SIZE = 34
SUB_SIZE = 22
GROUP_SIZE = 24
CARD_TITLE = 28
CARD_BODY = 22
CARD_META = 20
LABEL_SIZE = 22
BADGE_SIZE = 20

MIN_FONT = 20
PAGE_W = 720
MARGIN = 40
CARD_PAD = 28
GROUP_PAD = 20
GROUP_HEAD = 64
CARD_GAP = 32
GROUP_GAP = 40
TOP_Y = 190

ASCII_ROW = [chr(code) for code in range(32, 127)] + ["·"]
SANS_UNITS = [
    318, 401, 460, 838, 636, 950, 780, 275, 390, 390, 500, 838, 318, 361, 318, 337,
    636, 636, 636, 636, 636, 636, 636, 636, 636, 636, 337, 337, 838, 838, 838, 531,
    1000, 684, 686, 698, 770, 632, 575, 775, 752, 295, 295, 656, 557, 863, 748, 787,
    603, 787, 695, 635, 611, 732, 684, 989, 685, 611, 685, 390, 337, 390, 838, 500,
    500, 613, 635, 550, 635, 615, 352, 635, 634, 278, 278, 579, 278, 974, 634, 612,
    635, 635, 411, 521, 392, 634, 592, 818, 592, 592, 525, 636, 337, 636, 838, 318,
]
BOLD_UNITS = [
    348, 456, 521, 838, 696, 1002, 872, 306, 457, 457, 523, 838, 380, 415, 380, 365,
    696, 696, 696, 696, 696, 696, 696, 696, 696, 696, 400, 400, 838, 838, 838, 580,
    1000, 774, 762, 734, 830, 683, 683, 821, 837, 372, 372, 775, 637, 995, 837, 850,
    733, 850, 770, 720, 682, 812, 774, 1103, 771, 724, 725, 457, 365, 457, 838, 500,
    500, 675, 716, 593, 716, 678, 435, 716, 712, 343, 343, 665, 343, 1042, 712, 687,
    716, 716, 493, 595, 478, 712, 652, 924, 645, 652, 582, 712, 365, 712, 838, 380,
]
SANS = dict(zip(ASCII_ROW, SANS_UNITS))
BOLD = dict(zip(ASCII_ROW, BOLD_UNITS))
MONO_UNIT = 602


def text_width(text: str, size: float, bold: bool = False, mono: bool = False) -> float:
    if mono:
        return len(text) * MONO_UNIT * size / 1000.0
    table = BOLD if bold else SANS
    total = 0.0
    for ch in text:
        total += table.get(ch, 636)
    return total * size / 1000.0


def wrap(text: str, max_px: float, size: float, mono: bool = False) -> list[str]:
    words = text.split()
    lines: list[str] = []
    current = ""
    for word in words:
        trial = f"{current} {word}".strip()
        if current and text_width(trial, size, mono=mono) > max_px:
            lines.append(current)
            current = word
        else:
            current = trial
    if current:
        lines.append(current)
    return lines or [""]


@dataclass
class Card:
    cid: str
    num: int
    title: str
    body: str
    color: str
    meta: str = ""


@dataclass
class Group:
    gid: str
    title: str
    cards: list[Card]
    color: str


@dataclass
class Page:
    pid: str
    svg: str
    title: str
    subtitle: str
    groups: list[Group]
    role: str = "detail"


@dataclass
class Placed:
    card: Card
    x: int
    y: int
    w: int
    h: int
    body_lines: list[str]
    meta_lines: list[str]


@dataclass
class Geometry:
    page: Page
    cards: list[Placed] = field(default_factory=list)
    groups: list[tuple[Group, int, int, int, int]] = field(default_factory=list)
    width: int = PAGE_W
    height: int = 0


def card_lines(card: Card, width: int) -> tuple[list[str], list[str]]:
    usable = width - 2 * CARD_PAD
    body = wrap(card.body, usable, CARD_BODY)
    meta = wrap(card.meta, usable, CARD_META, mono=True) if card.meta else []
    return body, meta


def card_height(card: Card, width: int) -> int:
    body, meta = card_lines(card, width)
    height = 24 + CARD_TITLE + 18
    height += len(body) * (CARD_BODY + 8)
    if meta:
        height += 10 + len(meta) * (CARD_META + 6)
    height += CARD_PAD
    return int(math.ceil(height / 10.0) * 10)


def layout(page: Page) -> Geometry:
    width_in = PAGE_W - 2 * MARGIN - 2 * GROUP_PAD
    geom = Geometry(page=page)
    y = TOP_Y
    for group in page.groups:
        gx = MARGIN
        gw = PAGE_W - 2 * MARGIN
        gy = y
        cy = y + GROUP_HEAD + 8
        for card in group.cards:
            height = card_height(card, width_in)
            body, meta = card_lines(card, width_in)
            geom.cards.append(
                Placed(card, MARGIN + GROUP_PAD, cy, width_in, height, body, meta)
            )
            cy += height + CARD_GAP
        gh = (cy - CARD_GAP + GROUP_PAD) - gy
        geom.groups.append((group, gx, gy, gw, gh))
        y = gy + gh + GROUP_GAP
    geom.height = y - GROUP_GAP + 90
    return geom


def squircle(x: float, y: float, w: float, h: float, r: float) -> str:
    r = min(r, w / 2.0, h / 2.0)
    c = r * 0.5523
    return (
        f"M {x + r:.1f} {y:.1f}L {x + w - r:.1f} {y:.1f}"
        f"C {x + w - r + c:.1f} {y:.1f} {x + w:.1f} {y + r - c:.1f} {x + w:.1f} {y + r:.1f}"
        f"L {x + w:.1f} {y + h - r:.1f}"
        f"C {x + w:.1f} {y + h - r + c:.1f} {x + w - r + c:.1f} {y + h:.1f} {x + w - r:.1f} {y + h:.1f}"
        f"L {x + r:.1f} {y + h:.1f}"
        f"C {x + r - c:.1f} {y + h:.1f} {x:.1f} {y + h - r + c:.1f} {x:.1f} {y + h - r:.1f}"
        f"L {x:.1f} {y + r:.1f}"
        f"C {x:.1f} {y + r - c:.1f} {x + r - c:.1f} {y:.1f} {x + r:.1f} {y:.1f}Z"
    )


def defs() -> list[str]:
    return [
        "<defs>",
        '<pattern id="minor" width="8" height="8" patternUnits="userSpaceOnUse">',
        f'<path d="M8 0H0V8" fill="none" stroke="{GRID_MINOR}" stroke-width="0.5"/>',
        "</pattern>",
        '<pattern id="major" width="40" height="40" patternUnits="userSpaceOnUse">',
        '<rect width="40" height="40" fill="url(#minor)"/>',
        f'<path d="M40 0H0V40" fill="none" stroke="{GRID_MAJOR}" stroke-width="0.8"/>',
        "</pattern>",
        '<linearGradient id="glass" x1="0" y1="0" x2="0" y2="1">',
        f'<stop offset="0" stop-color="{GLASS_TOP}"/>',
        f'<stop offset="1" stop-color="{GLASS_BOTTOM}"/>',
        "</linearGradient>",
        '<linearGradient id="rim" x1="0" y1="0" x2="1" y2="1">',
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.5"/>',
        '<stop offset="0.5" stop-color="#FFFFFF" stop-opacity="0.05"/>',
        '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0.2"/>',
        "</linearGradient>",
        '<filter id="soft" x="-10%" y="-10%" width="120%" height="125%">',
        '<feDropShadow dx="0" dy="6" stdDeviation="8" flood-color="#000000" flood-opacity="0.5"/>',
        "</filter>",
        "</defs>",
    ]


def render(geom: Geometry) -> str:
    page = geom.page
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{geom.width}" height="{geom.height}" '
        f'viewBox="0 0 {geom.width} {geom.height}" role="img" '
        f'aria-label="{html.escape(page.title)}">'
    ]
    out += defs()
    out.append(f'<rect width="{geom.width}" height="{geom.height}" fill="{CANVAS}"/>')
    out.append(f'<rect width="{geom.width}" height="{geom.height}" fill="url(#major)"/>')
    out.append(
        f'<text x="{MARGIN}" y="58" font-family="{FONT}" font-size="{TITLE_SIZE}" '
        f'font-weight="700" fill="{TEXT}">{html.escape(page.title)}</text>'
    )
    for i, line in enumerate(wrap(page.subtitle, PAGE_W - 2 * MARGIN, SUB_SIZE)):
        out.append(
            f'<text x="{MARGIN}" y="{96 + i * (SUB_SIZE + 8)}" font-family="{FONT}" '
            f'font-size="{SUB_SIZE}" fill="{TEXT_DIM}">{html.escape(line)}</text>'
        )

    for group, gx, gy, gw, gh in geom.groups:
        color = group.color
        path = squircle(gx, gy, gw, gh, 20)
        out.append(
            f'<path d="{path}" fill="url(#glass)" stroke="{GLASS_BORDER}" '
            f'stroke-width="1.2" filter="url(#soft)"/>'
        )
        out.append(
            f'<path d="{squircle(gx, gy, gw, GROUP_HEAD, 20)}" fill="{color}" fill-opacity="0.22"/>'
        )
        out.append(
            f'<path d="{squircle(gx, gy, gw, GROUP_HEAD, 20)}" fill="none" '
            f'stroke="{color}" stroke-width="1.2" stroke-opacity="0.7"/>'
        )
        out.append(
            f'<text x="{gx + 20}" y="{gy + 41}" font-family="{FONT}" font-size="{GROUP_SIZE}" '
            f'font-weight="700" fill="{TEXT}">{html.escape(group.title)}</text>'
        )

    for placed in geom.cards:
        card = placed.card
        x, y, w, h = placed.x, placed.y, placed.w, placed.h
        out.append(
            f'<path d="{squircle(x, y, w, h, 14)}" fill="url(#glass)" '
            f'stroke="{GLASS_BORDER}" stroke-width="1"/>'
        )
        out.append(
            f'<path d="{squircle(x, y, w, h, 14)}" fill="none" stroke="url(#rim)" stroke-width="1"/>'
        )
        out.append(
            f'<rect x="{x + 1}" y="{y + 1}" width="{w - 2}" height="4" rx="2" '
            f'fill="{card.color}" fill-opacity="0.9"/>'
        )
        out.append(
            f'<circle cx="{x + 34}" cy="{y + 44}" r="16" fill="{card.color}" fill-opacity="0.25" '
            f'stroke="{card.color}"/>'
        )
        out.append(
            f'<text x="{x + 34}" y="{y + 51}" text-anchor="middle" font-family="{FONT}" '
            f'font-size="{BADGE_SIZE}" font-weight="700" fill="{TEXT}">{card.num}</text>'
        )
        out.append(
            f'<text x="{x + 60}" y="{y + 52}" font-family="{FONT}" font-size="{CARD_TITLE}" '
            f'font-weight="700" fill="{TEXT}">{html.escape(card.title)}</text>'
        )
        ty = y + 44 + CARD_TITLE + 20
        for line in placed.body_lines:
            out.append(
                f'<text x="{x + CARD_PAD}" y="{ty}" font-family="{FONT}" '
                f'font-size="{CARD_BODY}" fill="{TEXT_DIM}">{html.escape(line)}</text>'
            )
            ty += CARD_BODY + 8
        if placed.meta_lines:
            ty += 6
            for line in placed.meta_lines:
                out.append(
                    f'<text x="{x + CARD_PAD}" y="{ty}" font-family="{FONT_MONO}" '
                    f'font-size="{CARD_META}" fill="{TEXT_MUTED}">{html.escape(line)}</text>'
                )
                ty += CARD_META + 6
    out.append("</svg>")
    return "\n".join(out) + "\n"


def pages() -> list[Page]:
    overview = Page(
        pid="overview",
        svg="architecture.svg",
        title="LogForge-SIEM layers",
        subtitle="Five layers, thirteen crates, one service boundary. Every front end calls the service layer; only the store writes SQLite.",
        role="overview",
        groups=[
            Group("layers", "Layers top to bottom", [
                Card("o1", 1, "Front ends", "GUI, terminal UI and CLI. Each one calls the service façade and never touches SQL.", LAYER_COLORS["ui"], "logforge gui · tui · <command>"),
                Card("o2", 2, "Service façade", "One lock per process. Owns the store, the correlation engine and the configuration.", LAYER_COLORS["service"], "LogforgeService"),
                Card("o3", 3, "Pipeline", "Intake queue, parsers, redaction, deduplication and six rule evaluators.", LAYER_COLORS["pipeline"], "ingest · parse · detect"),
                Card("o4", 4, "Store", "One SQLite file in WAL mode: migrations, FTS5 index, retention, backups.", LAYER_COLORS["storage"], "logforge-store"),
                Card("o5", 5, "Audit chain", "SHA-256 hash chain over every state change, verified on demand.", LAYER_COLORS["audit"], "logforge audit verify"),
            ], LAYER_COLORS["ui"]),
        ],
    )

    messages = Page(
        pid="messages",
        svg="flow.svg",
        title="One line through the pipeline",
        subtitle="One labelled demo SSH line, from the source file to Alert 1 and its audit entry.",
        groups=[
            Group("intake", "Intake and parsing", [
                Card("m1", 1, "Source reader", "The file reader takes the next raw line and places it on the bounded queue.", LAYER_COLORS["pipeline"], "source file → queue"),
                Card("m2", 2, "Queue", "8192 items by default. A full queue blocks the reader or drops the newest line.", LAYER_COLORS["pipeline"], "IntakeSender::submit"),
                Card("m3", 3, "Parser", "RFC 5424 in this case. The parser fills host, user, src_ip, action and outcome.", LAYER_COLORS["pipeline"], "parse::rfc5424"),
                Card("m4", 4, "Redactor", "Secrets and card numbers are replaced before anything reaches the database.", LAYER_COLORS["pipeline"], "redactor::scrub"),
            ], LAYER_COLORS["pipeline"]),
            Group("store", "Store and detection", [
                Card("m5", 5, "Writer", "The batch writer commits one transaction, then saves the byte offset.", LAYER_COLORS["storage"], "store::events::insert"),
                Card("m6", 6, "Detector", "Enabled rules run in time order and update their persisted windows.", LAYER_COLORS["pipeline"], "detect::evaluate"),
                Card("m7", 7, "Alert", "A threshold rule fires once: Alert #1 at high severity, linked to the event.", LAYER_COLORS["service"], "alert #1"),
                Card("m8", 8, "Audit", "The state change is appended to the hash chain.", LAYER_COLORS["audit"], "audit_log"),
            ], LAYER_COLORS["storage"]),
        ],
    )

    schema = Page(
        pid="schema",
        svg="data-model.svg",
        title="Tables and how they relate",
        subtitle="Thirty tables in one database. Twelve of them carry most of the joins.",
        groups=[
            Group("ingest", "Ingestion and parsing", [
                Card("s1", 1, "sources · source_offsets", "One row per configured input, one row per saved read position.", LAYER_COLORS["pipeline"], "FK: events.source_id"),
                Card("s2", 2, "parsers · field_mappings", "Built-in parser metadata and raw-to-schema field maps.", LAYER_COLORS["pipeline"], "FK: sources.parser"),
                Card("s3", 3, "assets · watchlists", "Offline enrichment inputs: owners, CIDR ranges, names to watch.", LAYER_COLORS["pipeline"], "join on host, src_ip"),
            ], LAYER_COLORS["pipeline"]),
            Group("events", "Events and rules", [
                Card("s4", 4, "events · events_fts", "Normalised rows plus the FTS5 index kept in step by triggers.", LAYER_COLORS["storage"], "FK: rules → alerts"),
                Card("s5", 5, "rules · rule_state", "Rule definitions, immutable versions, and open window state.", LAYER_COLORS["storage"], "persisted every batch"),
                Card("s6", 6, "retention_policies", "Per-group age, count and byte limits with a dry run.", LAYER_COLORS["storage"], "prunes expired rows"),
            ], LAYER_COLORS["storage"]),
            Group("cases", "Alerts, cases and audit", [
                Card("s7", 7, "alerts · alert_events", "Deduplicated alerts joined many-to-many with the events that fired them.", LAYER_COLORS["service"], "join: alert_events"),
                Card("s8", 8, "cases · case_alerts", "Cases with status history, notes, tasks and linked alerts.", LAYER_COLORS["service"], "join: case_alerts"),
                Card("s9", 9, "audit_log", "Append-only rows with previous hash and row hash.", LAYER_COLORS["audit"], "prev_hash · row_hash"),
            ], LAYER_COLORS["service"]),
        ],
    )

    alerts = Page(
        pid="alerts",
        svg="alert-states.svg",
        title="Alert states",
        subtitle="Four statuses, and the command that moves an alert from one to the next.",
        groups=[
            Group("lifecycle", "Lifecycle", [
                Card("a1", 1, "Fired", "A rule matched. The engine checks suppressions before creating anything.", LAYER_COLORS["service"], "FiredAlert"),
                Card("a2", 2, "new", "Stored with hit_count 1 and an unread notification.", LAYER_COLORS["ui"], "logforge alert list --status new"),
                Card("a3", 3, "acknowledged", "An analyst owns it. Notes and an assignee can be attached.", LAYER_COLORS["service"], "logforge alert ack 1"),
                Card("a4", 4, "linked_to_case", "The alert belongs to an investigation and appears on its timeline.", LAYER_COLORS["service"], "logforge alert link-case 1 --case-id 3"),
                Card("a5", 5, "closed", "Closed with a reason: resolved, false_positive or duplicate.", LAYER_COLORS["audit"], "logforge alert close 1 --reason resolved"),
            ], LAYER_COLORS["service"]),
        ],
    )

    rules = Page(
        pid="rules",
        svg="detection-rules.svg",
        title="Six rule types",
        subtitle="Each rule type keeps its own window state and survives a restart.",
        groups=[
            Group("kinds", "Evaluators", [
                Card("r1", 1, "threshold", "Count of matching events reaches the threshold inside the window.", LAYER_COLORS["pipeline"], "threshold · window_seconds"),
                Card("r2", 2, "sequence", "Ordered steps match the same group key in order.", LAYER_COLORS["pipeline"], "sequence · steps[]"),
                Card("r3", 3, "rate_change", "The short window runs faster than the baseline by a factor.", LAYER_COLORS["pipeline"], "rate_change · factor"),
                Card("r4", 4, "first_seen", "A value appears that was never seen for this scope.", LAYER_COLORS["pipeline"], "first_seen · value_field"),
                Card("r5", 5, "absence", "A group key goes quiet for longer than the allowed silence.", LAYER_COLORS["pipeline"], "absence · max_silence_seconds"),
                Card("r6", 6, "distinct_count", "One key reaches the threshold across distinct values.", LAYER_COLORS["pipeline"], "distinct_count · distinct_field"),
            ], LAYER_COLORS["pipeline"]),
            Group("state", "State and dispatch", [
                Card("r7", 7, "rule_state", "Open buckets, partial sequences and seen sets are written after each batch.", LAYER_COLORS["storage"], "state_json"),
                Card("r8", 8, "FiredAlert", "Every match becomes an alert, then continues through suppression.", LAYER_COLORS["service"], "→ alerts"),
            ], LAYER_COLORS["storage"]),
        ],
    )

    fronts = Page(
        pid="frontends",
        svg="front-ends.svg",
        title="Front ends and shared layers",
        subtitle="Three front ends, one design system, one service façade, one database file.",
        groups=[
            Group("fe", "Front ends", [
                Card("f1", 1, "Desktop GUI", "Screens drawn by the design system in a native window with keyboard and mouse.", LAYER_COLORS["ui"], "logforge gui"),
                Card("f2", 2, "Terminal UI", "Full-screen interface over crossterm, TrueColor or ANSI-16.", LAYER_COLORS["ui"], "logforge tui"),
                Card("f3", 3, "CLI", "Scriptable commands with table, JSON and CSV output.", LAYER_COLORS["ui"], "logforge <command>"),
            ], LAYER_COLORS["ui"]),
            Group("shared", "Shared layers", [
                Card("f4", 4, "Design system", "Tokens, squircle paths, motion maths, widgets and the navigation rail.", LAYER_COLORS["ui"], "logforge-ui"),
                Card("f5", 5, "Service façade", "The only object a front end may call. Owns one lock for the process.", LAYER_COLORS["service"], "LogforgeService"),
                Card("f6", 6, "SQLite WAL", "One file, one writer, readers see committed state immediately.", LAYER_COLORS["storage"], "logforge.db"),
            ], LAYER_COLORS["service"]),
        ],
    )

    ingest = Page(
        pid="ingest",
        svg="ingestion.svg",
        title="Ingestion and backpressure",
        subtitle="Producers, the bounded queue, both full-queue policies and the writer that saves offsets.",
        groups=[
            Group("prod", "Producers", [
                Card("i1", 1, "Producers", "File batch, tailer, directory watcher and loopback listeners feed one queue.", LAYER_COLORS["pipeline"], "off by default"),
                Card("i2", 2, "Bounded queue", "Fixed capacity from 1 to 1 000 000. Memory does not grow with input size.", LAYER_COLORS["pipeline"], "queue_capacity 8192"),
            ], LAYER_COLORS["pipeline"]),
            Group("policy", "When the queue is full", [
                Card("i3", 3, "block_reader", "The reader waits. Nothing is lost and the source stalls.", LAYER_COLORS["service"], "drop_policy block_reader"),
                Card("i4", 4, "drop_newest", "The newest line is dropped and the per-source counter rises.", LAYER_COLORS["service"], "drop_policy drop_newest"),
            ], LAYER_COLORS["service"]),
            Group("write", "Writer and offsets", [
                Card("i5", 5, "Batch writer", "Drains up to max_batch lines, commits one transaction, updates counters.", LAYER_COLORS["storage"], "drain_batch"),
                Card("i6", 6, "Saved offset", "The byte offset is stored after the commit, so a restart resumes cleanly.", LAYER_COLORS["storage"], "source_offsets"),
            ], LAYER_COLORS["storage"]),
        ],
    )
    return [overview, messages, schema, alerts, rules, fronts, ingest]


def validate(geoms: list[Geometry]) -> list[str]:
    problems: list[str] = []
    for geom in geoms:
        tag = geom.page.title
        seen: list[tuple[str, int, int, int, int]] = []
        for placed in geom.cards:
            x, y, w, h = placed.x, placed.y, placed.w, placed.h
            if x < 20 or y < 20 or x + w > geom.width - 20:
                problems.append(f"[{tag}] card {placed.card.cid} is outside the page margin")
            if y + h > geom.height - 40:
                problems.append(f"[{tag}] card {placed.card.cid} runs into the footer")
            for other, ox, oy, ow, oh in seen:
                if x < ox + ow and ox < x + w and y < oy + oh and oy < y + h:
                    problems.append(f"[{tag}] cards {placed.card.cid} and {other} overlap")
            seen.append((placed.card.cid, x, y, w, h))
            for line in placed.body_lines:
                if text_width(line, CARD_BODY) > w - 2 * CARD_PAD:
                    problems.append(
                        f"[{tag}] body text overflows in {placed.card.cid}: {line!r}"
                    )
            title_px = text_width(placed.card.title, CARD_TITLE, bold=True)
            if title_px > w - CARD_PAD - 70:
                problems.append(
                    f"[{tag}] title too wide in {placed.card.cid}: {placed.card.title!r}"
                )
            for line in placed.meta_lines:
                if text_width(line, CARD_META, mono=True) > w - 2 * CARD_PAD:
                    problems.append(f"[{tag}] meta text overflows in {placed.card.cid}")
            if placed.body_lines and text_width(
                max(placed.body_lines, key=lambda l: text_width(l, CARD_BODY)), CARD_BODY
            ) > w:
                problems.append(f"[{tag}] body has no room in {placed.card.cid}")
        for group, gx, gy, gw, gh in geom.groups:
            for placed in geom.cards:
                inside = (
                    gx <= placed.x
                    and placed.x + placed.w <= gx + gw
                    and gy <= placed.y
                    and placed.y + placed.h <= gy + gh
                )
                if not inside:
                    continue
                if placed.y < gy + GROUP_HEAD:
                    problems.append(
                        f"[{tag}] card {placed.card.cid} sits inside the {group.gid} title strip"
                    )
                if placed.x < gx + GROUP_PAD or placed.x + placed.w > gx + gw - GROUP_PAD:
                    problems.append(f"[{tag}] card {placed.card.cid} breaks the group padding")
            title_px = text_width(group.title, GROUP_SIZE, bold=True)
            if title_px > gw - 40:
                problems.append(f"[{tag}] group title too wide: {group.title!r}")
        for line in wrap(geom.page.subtitle, geom.width - 2 * MARGIN, SUB_SIZE):
            if text_width(line, SUB_SIZE) > geom.width - 2 * MARGIN:
                problems.append(f"[{tag}] subtitle line overflows")
        if text_width(geom.page.title, TITLE_SIZE, bold=True) > geom.width - 2 * MARGIN:
            problems.append(f"[{tag}] page title overflows the page")
        if geom.width > 760:
            problems.append(f"[{tag}] page is {geom.width}px wide, above the 760px ceiling")
        if len(geom.cards) < 5:
            problems.append(f"[{tag}] page has fewer than five cards")
        for size, name in (
            (TITLE_SIZE, "page title"),
            (SUB_SIZE, "subtitle"),
            (GROUP_SIZE, "group title"),
            (CARD_TITLE, "card title"),
            (CARD_BODY, "card body"),
            (CARD_META, "card meta"),
        ):
            if size < MIN_FONT:
                problems.append(f"[{tag}] {name} is {size} units, under the {MIN_FONT} floor")
    return problems


def drawio(geoms: list[Geometry]) -> str:
    import xml.etree.ElementTree as ET

    mxfile = ET.Element("mxfile", host="app.diagrams.net")
    for geom in geoms:
        page = geom.page
        diagram = ET.SubElement(
            mxfile, "diagram", id=page.pid, name=page.title
        )
        model = ET.SubElement(
            diagram,
            "mxGraphModel",
            dx="0",
            dy="0",
            grid="1",
            gridSize="8",
            guides="1",
            tooltips="1",
            connect="1",
            arrows="1",
            fold="1",
            page="1",
            pageScale="1",
            pageWidth=str(geom.width),
            pageHeight=str(geom.height),
            background=CANVAS,
            math="0",
            shadow="0",
        )
        root = ET.SubElement(model, "root")
        ET.SubElement(root, "mxCell", id="0")
        ET.SubElement(root, "mxCell", id="1", parent="0")
        for group, gx, gy, gw, gh in geom.groups:
            cell = ET.SubElement(
                root, "mxCell", id=group.gid, value=group.title, vertex="1", parent="1"
            )
            cell.set(
                "style",
                f"rounded=1;arcSize=8;absoluteArcSize=0;fillColor={GLASS_BOTTOM};"
                f"swimlaneFillColor={GLASS_BOTTOM};strokeColor={group.color};"
                f"fontColor={TEXT};fontSize={GROUP_SIZE};fontStyle=1;startSize={GROUP_HEAD};"
                f"html=1;",
            )
            ET.SubElement(
                cell, "mxGeometry", x=str(gx), y=str(gy), width=str(gw), height=str(gh)
            ).set("as", "geometry")
        for index, placed in enumerate(geom.cards):
            card = placed.card
            cell = ET.SubElement(
                root,
                "mxCell",
                id=f"{geom.page.pid}_c{index}",
                value=f"{card.num}  {card.title}\n{card.body}",
                vertex="1",
                parent="1",
            )
            cell.set(
                "style",
                f"rounded=1;arcSize=6;fillColor=#1C2637;strokeColor={card.color};"
                f"fontColor={TEXT};fontSize={CARD_BODY};align=left;verticalAlign=top;"
                f"spacing={CARD_PAD};html=1;whiteSpace=wrap;",
            )
            ET.SubElement(
                cell,
                "mxGeometry",
                x=str(placed.x),
                y=str(placed.y),
                width=str(placed.w),
                height=str(placed.h),
            ).set("as", "geometry")
    ET.indent(mxfile, space="  ")
    return ET.tostring(mxfile, encoding="unicode")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check-only", action="store_true")
    parser.add_argument("--export-svg-dir", type=Path, default=None)
    args = parser.parse_args()

    geoms = [layout(page) for page in pages()]
    problems = validate(geoms)
    for geom in geoms:
        print(
            f"{geom.page.title:32s} size={geom.width}x{geom.height} "
            f"cards={len(geom.cards)} groups={len(geom.groups)}"
        )
    if problems:
        for problem in problems:
            print(problem)
        raise SystemExit(f"layout check failed with {len(problems)} problem(s)")

    book = out_dir_drawio = Path(__file__).resolve().parent / "logforge-siem.drawio"
    book.write_text(drawio(geoms), encoding="utf-8")
    print(f"wrote {book.name} ({len(geoms)} pages)")

    out_dir = Path(__file__).resolve().parent.parent / "images"
    if args.export_svg_dir:
        out_dir = args.export_svg_dir
    rendered = {geom.page.svg: render(geom) for geom in geoms}
    if args.check_only:
        stale = []
        for name, content in rendered.items():
            path = out_dir / name
            if not path.exists():
                stale.append(f"missing {path}")
            elif path.read_text(encoding="utf-8") != content:
                stale.append(f"stale {path}")
        if stale:
            raise SystemExit("rendered diagrams out of date:\n  " + "\n  ".join(stale))
        print(f"verified {len(rendered)} diagrams")
        return 0
    out_dir.mkdir(parents=True, exist_ok=True)
    for name, content in rendered.items():
        (out_dir / name).write_text(content, encoding="utf-8")
    print(f"wrote {len(rendered)} diagrams to {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
