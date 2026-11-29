#!/usr/bin/env python3
from dataclasses import dataclass, field
from pathlib import Path
import html
import math
import shutil
import subprocess
import sys
import xml.etree.ElementTree as ET


BRAND_INK = "#1E3A8A"
FOCUS_GOLD = "#E0A526"
NEAR_BLACK = "#0B0F14"
PURE_WHITE = "#FFFFFF"
SOFT_BORDER = "#D0D7E6"
CANVAS_WHITE = "#FFFFFF"

LAYER_UI = "#1E3A8A"
LAYER_SERVICE = "#284B63"
LAYER_PIPELINE = "#115E67"
LAYER_STORAGE = "#1B5E3A"
LAYER_AUDIT = "#5B2C6F"

TINT_UI = "#F4F6FB"
TINT_SERVICE = "#F2F6F9"
TINT_PIPELINE = "#F1F8F8"
TINT_STORAGE = "#F2F8F5"
TINT_AUDIT = "#F8F4FA"

SEV_CRITICAL = "#B3261E"
SEV_HIGH = "#C2410C"
SEV_MEDIUM = "#A16207"
SEV_LOW = "#2F7D4F"
SEV_INFO = "#2B6CB0"


@dataclass
class Container:
    cid: str
    title: str
    x: int
    y: int
    w: int
    h: int
    fill: str
    stroke: str = SOFT_BORDER


@dataclass
class Card:
    cid: str
    num: int
    title: str
    lines: list[str]
    x: int
    y: int
    w: int
    h: int
    band_color: str
    band_text: str = PURE_WHITE
    meta: list[str] = field(default_factory=list)


@dataclass
class Edge:
    eid: str
    src: str
    dst: str
    label: str
    exit_x: float
    exit_y: float
    entry_x: float
    entry_y: float
    waypoints: list[tuple[int, int]] = field(default_factory=list)
    stroke: str = BRAND_INK


@dataclass
class LegendItem:
    label: str
    color: str
    text_color: str = PURE_WHITE


@dataclass
class PageSpec:
    pid: str
    name: str
    title: str
    subtitle: str
    width: int
    height: int
    legend: list[LegendItem]
    containers: list[Container]
    cards: list[Card]
    edges: list[Edge]


def snap20(val: int) -> int:
    if val % 20 != 0:
        raise ValueError(f"Coordinate {val} is not on the 20 px grid")
    return val


def card_html(card: Card) -> str:
    title_esc = html.escape(card.title)
    body_parts = [
        f'<div style="font-size:11px;line-height:1.35;color:{NEAR_BLACK};margin-top:4px;">'
        + "<br/>".join(html.escape(line) for line in card.lines)
        + "</div>"
    ]
    if card.meta:
        meta_joined = " &middot; ".join(html.escape(m) for m in card.meta)
        body_parts.append(
            f'<div style="font-size:10px;line-height:1.3;color:{NEAR_BLACK};'
            f'margin-top:6px;font-family:monospace;">{meta_joined}</div>'
        )
    return (
        f'<div style="text-align:left;padding:0px;">'
        f'<div style="font-weight:700;font-size:12px;color:{NEAR_BLACK};">{title_esc}</div>'
        + "".join(body_parts)
        + "</div>"
    )


def estimate_card_height(card: Card) -> int:
    usable_px = max(card.w - 28, 120)
    chars_per_line = max(usable_px // 6, 18)
    wrapped_lines = 0
    for line in card.lines:
        wrapped_lines += max(1, math.ceil(len(line) / chars_per_line))
    meta_lines = 0
    if card.meta:
        joined = " · ".join(card.meta)
        meta_lines = max(1, math.ceil(len(joined) / max(usable_px // 6, 18)))
    return 28 + 22 + (wrapped_lines * 16) + (meta_lines * 15) + 12


def rect_intersects(ax: float, ay: float, aw: float, ah: float, bx: float, by: float, bw: float, bh: float) -> bool:
    return not (ax + aw <= bx or bx + bw <= ax or ay + ah <= by or by + bh <= ay)


def segment_hits_rect(
    p1: tuple[float, float],
    p2: tuple[float, float],
    rx: float,
    ry: float,
    rw: float,
    rh: float,
) -> bool:
    steps = 32
    for idx in range(1, steps):
        t = idx / steps
        px = p1[0] + (p2[0] - p1[0]) * t
        py = p1[1] + (p2[1] - p1[1]) * t
        if rx + 2 < px < rx + rw - 2 and ry + 2 < py < ry + rh - 2:
            return True
    return False


def validate_pages(pages: list[PageSpec]) -> None:
    expected_names = [
        "1 Architecture",
        "2 How it works",
        "3 Data model",
        "4 Alert lifecycle",
        "5 Detection rules",
        "6 Front ends",
        "7 Ingestion and backpressure",
    ]
    actual_names = [p.name for p in pages]
    if actual_names != expected_names:
        raise ValueError(f"Page names mismatch: {actual_names} != {expected_names}")

    for page in pages:
        snap20(page.width)
        snap20(page.height)
        if not page.edges:
            raise ValueError(f"Page '{page.name}' must have at least one edge")

        gold_count = sum(1 for c in page.cards if c.band_color.upper() == FOCUS_GOLD)
        if gold_count != 1:
            raise ValueError(
                f"Page '{page.name}' must use focus gold {FOCUS_GOLD} once, found {gold_count}"
            )

        card_map: dict[str, Card] = {}
        for c in page.cards:
            snap20(c.x)
            snap20(c.y)
            snap20(c.w)
            snap20(c.h)
            if c.cid in card_map:
                raise ValueError(f"Duplicate card id '{c.cid}' on '{page.name}'")
            needed_h = estimate_card_height(c)
            if needed_h > c.h:
                raise ValueError(
                    f"Text overflow in card '{c.cid}' on '{page.name}': needs {needed_h}px, has {c.h}px"
                )
            card_map[c.cid] = c

        cards_list = list(card_map.values())
        for i, a in enumerate(cards_list):
            for b in cards_list[i + 1 :]:
                if rect_intersects(a.x - 10, a.y - 10, a.w + 20, a.h + 20, b.x, b.y, b.w, b.h):
                    raise ValueError(
                        f"Cards '{a.cid}' and '{b.cid}' overlap or lack gap on '{page.name}'"
                    )

        for cont in page.containers:
            snap20(cont.x)
            snap20(cont.y)
            snap20(cont.w)
            snap20(cont.h)

        banned_labels = {"data", "uses", "calls", "flow", "link", ""}
        midpoints: list[tuple[float, float]] = []
        for e in page.edges:
            if e.src not in card_map:
                raise ValueError(f"Edge '{e.eid}' on '{page.name}' has missing src '{e.src}'")
            if e.dst not in card_map:
                raise ValueError(f"Edge '{e.eid}' on '{page.name}' has missing dst '{e.dst}'")
            lbl_norm = e.label.strip().lower()
            if lbl_norm in banned_labels:
                raise ValueError(f"Edge '{e.eid}' on '{page.name}' has vague label '{e.label}'")

            sc = card_map[e.src]
            dc = card_map[e.dst]
            sx = sc.x + sc.w * e.exit_x
            sy = sc.y + sc.h * e.exit_y
            dx = dc.x + dc.w * e.entry_x
            dy = dc.y + dc.h * e.entry_y
            pts = [(sx, sy)] + [(float(wx), float(wy)) for wx, wy in e.waypoints] + [(dx, dy)]
            for seg_i in range(len(pts) - 1):
                for other in cards_list:
                    if other.cid in (e.src, e.dst):
                        continue
                    if segment_hits_rect(pts[seg_i], pts[seg_i + 1], other.x, other.y, other.w, other.h):
                        raise ValueError(
                            f"Edge '{e.eid}' ({e.src}->{e.dst}) crosses card '{other.cid}' on '{page.name}'"
                        )
            mid_idx = len(pts) // 2
            mx = (pts[mid_idx - 1][0] + pts[mid_idx][0]) / 2.0
            my = (pts[mid_idx - 1][1] + pts[mid_idx][1]) / 2.0
            for pmx, pmy in midpoints:
                if abs(mx - pmx) < 36 and abs(my - pmy) < 16:
                    raise ValueError(
                        f"Edge label midpoint collision on '{page.name}' near ({mx:.0f}, {my:.0f}) for '{e.eid}'"
                    )
            midpoints.append((mx, my))


def add_vertex(
    root: ET.Element,
    cid: str,
    value: str,
    style: str,
    x: int,
    y: int,
    w: int,
    h: int,
    parent: str = "1",
) -> None:
    cell = ET.SubElement(
        root,
        "mxCell",
        {
            "id": cid,
            "value": value,
            "style": style,
            "vertex": "1",
            "parent": parent,
        },
    )
    ET.SubElement(
        cell,
        "mxGeometry",
        {
            "x": str(x),
            "y": str(y),
            "width": str(w),
            "height": str(h),
            "as": "geometry",
        },
    )


def add_edge(root: ET.Element, edge: Edge) -> None:
    style = (
        "edgeStyle=orthogonalEdgeStyle;curved=1;rounded=0;orthogonalLoop=1;jettySize=auto;html=1;"
        f"exitX={edge.exit_x};exitY={edge.exit_y};exitDx=0;exitDy=0;"
        f"entryX={edge.entry_x};entryY={edge.entry_y};entryDx=0;entryDy=0;"
        f"strokeColor={edge.stroke};strokeWidth=1.8;endArrow=block;endFill=1;"
        f"fontColor={NEAR_BLACK};fontSize=10;labelBackgroundColor={PURE_WHITE};"
    )
    cell = ET.SubElement(
        root,
        "mxCell",
        {
            "id": edge.eid,
            "value": html.escape(edge.label),
            "style": style,
            "edge": "1",
            "parent": "1",
            "source": edge.src,
            "target": edge.dst,
        },
    )
    geom = ET.SubElement(cell, "mxGeometry", {"relative": "1", "as": "geometry"})
    if edge.waypoints:
        arr = ET.SubElement(geom, "Array", {"as": "points"})
        for wx, wy in edge.waypoints:
            ET.SubElement(arr, "mxPoint", {"x": str(wx), "y": str(wy)})


def build_mxfile(pages: list[PageSpec]) -> ET.ElementTree:
    mxfile = ET.Element(
        "mxfile",
        {
            "host": "app.diagrams.net",
            "type": "device",
            "compressed": "false",
            "version": "24.7.17",
        },
    )

    for page in pages:
        diag = ET.SubElement(mxfile, "diagram", {"id": page.pid, "name": page.name})
        graph = ET.SubElement(
            diag,
            "mxGraphModel",
            {
                "dx": str(page.width),
                "dy": str(page.height),
                "grid": "1",
                "gridSize": "20",
                "guides": "1",
                "tooltips": "1",
                "connect": "1",
                "arrows": "1",
                "fold": "1",
                "page": "1",
                "pageScale": "1",
                "pageWidth": str(page.width),
                "pageHeight": str(page.height),
                "background": CANVAS_WHITE,
                "math": "0",
                "shadow": "0",
            },
        )
        root = ET.SubElement(graph, "root")
        ET.SubElement(root, "mxCell", {"id": "0"})
        ET.SubElement(root, "mxCell", {"id": "1", "parent": "0"})

        header_val = (
            f'<div style="text-align:left;">'
            f'<div style="font-size:20px;font-weight:700;color:{NEAR_BLACK};">{html.escape(page.title)}</div>'
            f'<div style="font-size:12px;color:{NEAR_BLACK};margin-top:4px;">{html.escape(page.subtitle)}</div>'
            f"</div>"
        )
        add_vertex(
            root,
            f"{page.pid}_hdr",
            header_val,
            "text;html=1;strokeColor=none;fillColor=none;align=left;verticalAlign=top;spacing=0;",
            40,
            20,
            620,
            60,
        )

        lx = page.width - 40 - (len(page.legend) * 140)
        for idx, item in enumerate(page.legend):
            bx = lx + idx * 140
            add_vertex(
                root,
                f"{page.pid}_leg_{idx}",
                html.escape(item.label),
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=18;fillColor={item.color};"
                f"strokeColor={SOFT_BORDER};fontColor={item.text_color};fontStyle=1;fontSize=10;align=center;verticalAlign=middle;",
                bx,
                28,
                130,
                28,
            )

        for cont in page.containers:
            add_vertex(
                root,
                cont.cid,
                html.escape(cont.title),
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=4;fillColor={cont.fill};"
                f"strokeColor={cont.stroke};fontColor={NEAR_BLACK};fontStyle=1;fontSize=12;"
                f"verticalAlign=top;align=left;spacingLeft=14;spacingTop=8;",
                cont.x,
                cont.y,
                cont.w,
                cont.h,
            )

        for card in page.cards:
            add_vertex(
                root,
                card.cid,
                card_html(card),
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=8;fillColor={PURE_WHITE};"
                f"strokeColor={SOFT_BORDER};strokeWidth=1.2;shadow=1;"
                f"align=left;verticalAlign=top;spacingTop=32;spacingLeft=14;spacingRight=12;spacingBottom=8;",
                card.x,
                card.y,
                card.w,
                card.h,
            )
            add_vertex(
                root,
                f"{card.cid}_band",
                "",
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=20;fillColor={card.band_color};"
                f"strokeColor=none;pointerEvents=0;",
                0,
                0,
                card.w,
                24,
                parent=card.cid,
            )
            add_vertex(
                root,
                f"{card.cid}_badge",
                str(card.num),
                f"ellipse;whiteSpace=wrap;html=1;aspect=fixed;fillColor={PURE_WHITE};"
                f"strokeColor={card.band_color};fontColor={NEAR_BLACK};fontStyle=1;fontSize=10;"
                f"align=center;verticalAlign=middle;pointerEvents=0;",
                10,
                3,
                18,
                18,
                parent=card.cid,
            )

        for edge in page.edges:
            add_edge(root, edge)

        footer_text = (
            f"LogForge-SIEM  |  Sonix Devs  |  {page.name}  |  Local-first Rust SIEM over SQLite WAL"
        )
        add_vertex(
            root,
            f"{page.pid}_ftr",
            html.escape(footer_text),
            f"text;html=1;strokeColor=none;fillColor=none;align=left;verticalAlign=middle;"
            f"fontColor={NEAR_BLACK};fontSize=10;",
            40,
            page.height - 40,
            page.width - 80,
            24,
        )

    ET.indent(mxfile, space="  ")
    return ET.ElementTree(mxfile)


def define_pages() -> list[PageSpec]:
    p1 = PageSpec(
        pid="arch",
        name="1 Architecture",
        title="LogForge-SIEM Workspace Architecture",
        subtitle="Thirteen Rust crates with inward dependencies: three front ends call LogforgeService over one SQLite WAL file",
        width=1280,
        height=1040,
        legend=[
            LegendItem("Front Ends & UI", LAYER_UI),
            LegendItem("Focus: Service", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Intake & Detect", LAYER_PIPELINE),
            LegendItem("SQLite Storage", LAYER_STORAGE),
        ],
        containers=[
            Container("p1_c_ui", "Analyst Front Ends & Custom Design System", 40, 100, 1200, 200, TINT_UI),
            Container("p1_c_svc", "Application Coordination & Output Crates", 40, 340, 1200, 200, TINT_SERVICE),
            Container("p1_c_pipe", "Ingestion, Normalization, Query & Correlation Crates", 40, 580, 1200, 200, TINT_PIPELINE),
            Container("p1_c_store", "Persistence & Shared Domain Foundation", 40, 820, 1200, 160, TINT_STORAGE),
        ],
        cards=[
            Card(
                "p1_gui",
                1,
                "Desktop GUI (logforge-gui)",
                ["Renders 14 screens in a winit + softbuffer window with keyboard and mouse navigation."],
                60,
                140,
                260,
                140,
                LAYER_UI,
                meta=["logforge gui", "GuiApp::render_frame"],
            ),
            Card(
                "p1_tui",
                2,
                "Terminal UI (logforge-tui)",
                ["Full-screen crossterm interface supporting TrueColor, ANSI-16, and NO_COLOR."],
                360,
                140,
                260,
                140,
                LAYER_UI,
                meta=["logforge tui", "TuiApp"],
            ),
            Card(
                "p1_cli",
                3,
                "Command Line (logforge-cli)",
                ["Executes subcommands with table, JSON, or CSV output, shell completions, and manpage."],
                660,
                140,
                260,
                140,
                LAYER_UI,
                meta=["execute_cli", "--format table|json|csv"],
            ),
            Card(
                "p1_ui",
                4,
                "Design System (logforge-ui)",
                ["Zero-toolkit 0RGB Canvas, WCAG 2.2 AA ThemeTokens, NavRailState, tables, and 6 charts."],
                960,
                140,
                260,
                140,
                LAYER_UI,
                meta=["Canvas", "ThemeTokens", "ui-gallery"],
            ),
            Card(
                "p1_svc",
                5,
                "Service Layer (logforge-service)",
                ["Single application boundary coordinating intake, search, rules, alerts, cases, and audit."],
                360,
                380,
                320,
                140,
                FOCUS_GOLD,
                NEAR_BLACK,
                meta=["LogforgeService", "Arc<Mutex<ServiceState>>"],
            ),
            Card(
                "p1_rep",
                6,
                "Case Reports (logforge-report)",
                ["Renders deterministic investigation timelines and alert summaries in 4 export formats."],
                60,
                380,
                260,
                140,
                LAYER_SERVICE,
                meta=["Markdown", "HTML", "JSON", "CSV"],
            ),
            Card(
                "p1_not",
                7,
                "Local Notifier (logforge-notify)",
                ["Enforces quiet hours, strips secrets from banner text, and manages user autostart files."],
                720,
                380,
                280,
                140,
                LAYER_SERVICE,
                meta=["sanitize_notification_text", "notifier run"],
            ),
            Card(
                "p1_ing",
                8,
                "Intake Queue (logforge-ingest)",
                ["Reads batch files, resumable file tails, directory globs, and loopback sockets."],
                60,
                620,
                260,
                140,
                LAYER_PIPELINE,
                meta=["bounded_intake_queue", "RawIntakeItem"],
            ),
            Card(
                "p1_par",
                9,
                "Parsers & Redactor (logforge-parse)",
                ["Runs 7 log parsers, normalizes UTC timestamps, scrubs secrets, and tags local assets."],
                360,
                620,
                260,
                140,
                LAYER_PIPELINE,
                meta=["Redactor", "LocalEnricher"],
            ),
            Card(
                "p1_det",
                10,
                "Correlation Engine (logforge-detect)",
                ["Evaluates 6 stateful rule types with restart-safe window state and dry-run testing."],
                660,
                620,
                260,
                140,
                LAYER_PIPELINE,
                meta=["CorrelationEngine", "RulePack"],
            ),
            Card(
                "p1_qry",
                11,
                "Query Compiler (logforge-query)",
                ["Parses search syntax into ASTs for parameterized SQLite queries and in-memory rules."],
                960,
                620,
                260,
                140,
                LAYER_PIPELINE,
                meta=["compile_sql", "matches_event"],
            ),
            Card(
                "p1_sto",
                12,
                "SQLite WAL Store (logforge-store)",
                ["Owns all SQL across 30 tables, FTS5 index, retention pruning, backups, and audit_log."],
                200,
                840,
                420,
                120,
                LAYER_STORAGE,
                meta=["SqliteStore", "0001_initial.sql"],
            ),
            Card(
                "p1_cor",
                13,
                "Domain & Errors (logforge-core)",
                ["Defines NormalizedEvent, Alert, CaseRecord, AppConfig, Clock, and LogforgeError."],
                680,
                840,
                420,
                120,
                LAYER_STORAGE,
                meta=["NormalizedEvent", "AppConfig"],
            ),
        ],
        edges=[
            Edge("p1_e1", "p1_ui", "p1_gui", "Canvas & ThemeTokens", 0.0, 0.25, 1.0, 0.25, [(940, 175), (940, 116), (340, 116), (340, 175)]),
            Edge("p1_e2", "p1_ui", "p1_tui", "NAV_ITEMS & palettes", 0.0, 0.5, 1.0, 0.25, [(930, 210), (930, 124), (640, 124), (640, 175)]),
            Edge("p1_e3", "p1_gui", "p1_svc", "service method calls", 0.5, 1.0, 0.2, 0.0),
            Edge("p1_e4", "p1_tui", "p1_svc", "service method calls", 0.5, 1.0, 0.45, 0.0),
            Edge("p1_e5", "p1_cli", "p1_svc", "service method calls", 0.35, 1.0, 0.8, 0.0),
            Edge("p1_e6", "p1_svc", "p1_rep", "CaseRecord & timeline", 0.0, 0.5, 1.0, 0.5),
            Edge("p1_e7", "p1_svc", "p1_not", "Notification records", 1.0, 0.5, 0.0, 0.5),
            Edge("p1_e8", "p1_svc", "p1_ing", "Source & file paths", 0.2, 1.0, 0.5, 0.0),
            Edge("p1_e9", "p1_svc", "p1_par", "raw log lines", 0.4, 1.0, 0.5, 0.0),
            Edge("p1_e10", "p1_svc", "p1_det", "NormalizedEvent stream", 0.7, 1.0, 0.5, 0.0),
            Edge("p1_e11", "p1_det", "p1_qry", "step & filter expressions", 1.0, 0.5, 0.0, 0.5),
            Edge("p1_e12", "p1_qry", "p1_sto", "CompiledSql & SqlParam", 0.5, 1.0, 0.9, 0.0, [(1090, 800), (578, 800)]),
            Edge("p1_e13", "p1_svc", "p1_sto", "transactional writes & reads", 0.55, 1.0, 0.45, 0.0, [(536, 560), (340, 560), (340, 800), (389, 800)]),
            Edge("p1_e14", "p1_sto", "p1_cor", "shared domain structs", 1.0, 0.5, 0.0, 0.5),
        ],
    )

    p2 = PageSpec(
        pid="flow",
        name="2 How it works",
        title="How One Demo Log Line Becomes a Verified Alert",
        subtitle="Step-by-step trace of a synthetic [DEMO] SSH brute-force event from demo-linux-ssh to Alert #1",
        width=1280,
        height=900,
        legend=[
            LegendItem("Intake & Parse", LAYER_PIPELINE),
            LegendItem("SQLite WAL & FTS5", LAYER_STORAGE),
            LegendItem("Focus: Alert Raised", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("High Severity", SEV_HIGH),
        ],
        containers=[
            Container("p2_c_top", "Stages 1-4: Intake, Parsing, Secret Redaction & Normalization (Labeled Demo Data)", 40, 100, 1200, 240, TINT_PIPELINE),
            Container("p2_c_mid", "Stages 5-8: Enrichment, Deduplication, Correlation & Alert Raising (Labeled Demo Data)", 40, 380, 1200, 240, TINT_STORAGE),
            Container("p2_c_err", "Parallel Integrity & Error Paths", 40, 660, 1200, 180, TINT_AUDIT),
        ],
        cards=[
            Card(
                "p2_s1",
                1,
                "Demo Source Line",
                [
                    "[DEMO] source: demo-linux-ssh (rfc5424)",
                    "<38>1 2026-06-01T11:27:40Z bastion01 sshd 4412 - - Failed password for deploy from 198.51.100.214 port 49104 ssh2",
                ],
                60,
                140,
                260,
                180,
                LAYER_PIPELINE,
                meta=["demo.rs", "is_demo = true"],
            ),
            Card(
                "p2_s2",
                2,
                "Bounded Queue Item",
                [
                    "[DEMO] RawIntakeItem queued:",
                    "source_id=1, queue_capacity=8192, policy=block_reader, UTF-8 capped at 16384 B.",
                ],
                360,
                140,
                260,
                180,
                LAYER_PIPELINE,
                meta=["IntakeSender::submit"],
            ),
            Card(
                "p2_s3",
                3,
                "Secret Redaction Scan",
                [
                    "[DEMO] Redactor inspects raw text:",
                    "Bearer/password/PEM/Luhn patterns checked; password= hunter2 -> [REDACTED:SECRET].",
                ],
                660,
                140,
                260,
                180,
                LAYER_PIPELINE,
                meta=["Redactor::scrub_text"],
            ),
            Card(
                "p2_s4",
                4,
                "RFC 5424 & UTC Parse",
                [
                    "[DEMO] Parsed NormalizedEvent:",
                    "event_ts=2026-06-01T11:27:40Z, host=bastion01, user=deploy, src_ip=198.51.100.214, action=ssh_login, outcome=failure.",
                ],
                960,
                140,
                260,
                180,
                LAYER_PIPELINE,
                meta=["parse_rfc5424", "timestamp.rs"],
            ),
            Card(
                "p2_s5",
                5,
                "Offline Enrichment",
                [
                    "[DEMO] LocalEnricher tags fields_json:",
                    "asset_role=\"jump_host\", criticality=\"high\", watchlist=\"known_scanner_cidr\".",
                ],
                960,
                420,
                260,
                180,
                LAYER_STORAGE,
                meta=["assets", "watchlists"],
            ),
            Card(
                "p2_s6",
                6,
                "Dedup & FTS5 Insert",
                [
                    "[DEMO] 60s bucket SHA-256 hash stored:",
                    "INSERT INTO events (id=85, is_demo=1); trigger updates events_fts full-text index.",
                ],
                660,
                420,
                260,
                180,
                LAYER_STORAGE,
                meta=["events", "events_fts"],
            ),
            Card(
                "p2_s7",
                7,
                "Threshold Rule Match",
                [
                    "[DEMO] SSH Brute Force by Source IP:",
                    "5th failure for group_key src_ip=198.51.100.214 inside 120s window; saved to rule_state.",
                ],
                360,
                420,
                260,
                180,
                SEV_HIGH,
                meta=["CorrelationEngine", "T1110"],
            ),
            Card(
                "p2_s8",
                8,
                "Alert #1 & Notification",
                [
                    "[DEMO] Alert #1 (status=new, severity=high):",
                    "Linked to event_ids [81..85] in alert_events and queued in notifications.",
                ],
                60,
                420,
                260,
                180,
                FOCUS_GOLD,
                NEAR_BLACK,
                meta=["alerts", "alert_events"],
            ),
            Card(
                "p2_err",
                9,
                "Malformed Line Quarantine",
                [
                    "If a line fails parsing, scrubbed text and failure reason insert into malformed_events without stopping intake.",
                ],
                660,
                700,
                560,
                120,
                LAYER_AUDIT,
                meta=["malformed_events", "error_count + 1"],
            ),
            Card(
                "p2_aud",
                10,
                "SHA-256 Audit Chain",
                [
                    "Batch ingest and alert creation append row_hash = SHA-256(id|ts|actor|action|summary|prev_hash) to audit_log.",
                ],
                60,
                700,
                560,
                120,
                LAYER_AUDIT,
                meta=["audit_log", "logforge audit verify"],
            ),
        ],
        edges=[
            Edge("p2_e1", "p2_s1", "p2_s2", "UTF-8 syslog line", 1.0, 0.5, 0.0, 0.5),
            Edge("p2_e2", "p2_s2", "p2_s3", "bounded RawIntakeItem", 1.0, 0.5, 0.0, 0.5),
            Edge("p2_e3", "p2_s3", "p2_s4", "scrubbed line text", 1.0, 0.5, 0.0, 0.5),
            Edge("p2_e4", "p2_s4", "p2_s5", "UTC NormalizedEvent", 0.5, 1.0, 0.5, 0.0),
            Edge("p2_e5", "p2_s5", "p2_s6", "enriched event batch", 0.0, 0.5, 1.0, 0.5),
            Edge("p2_e6", "p2_s6", "p2_s7", "inserted event id=85", 0.0, 0.5, 1.0, 0.5),
            Edge("p2_e7", "p2_s7", "p2_s8", "FiredAlert (5 hits)", 0.0, 0.5, 1.0, 0.5, stroke=SEV_HIGH),
            Edge("p2_e8", "p2_s4", "p2_err", "parse error + scrubbed snippet", 1.0, 0.8, 1.0, 0.5, [(1260, 284), (1260, 760)]),
            Edge("p2_e9", "p2_s8", "p2_aud", "alert & ingest audit entries", 0.5, 1.0, 0.35, 0.0),
        ],
    )

    p3 = PageSpec(
        pid="schema",
        name="3 Data model",
        title="SQLite WAL Database Schema (30 Application Tables)",
        subtitle="Single-file database (0001_initial.sql) with foreign keys, FTS5 full-text triggers, and hash-chained audit_log",
        width=1280,
        height=920,
        legend=[
            LegendItem("Intake & Schema", LAYER_PIPELINE),
            LegendItem("Focus: Events & FTS5", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Rules, Alerts & Cases", LAYER_UI),
            LegendItem("Ops & Audit", LAYER_AUDIT),
        ],
        containers=[
            Container("p3_c_in", "Sources, Parsers & Enrichment Tables", 40, 100, 360, 760, TINT_PIPELINE),
            Container("p3_c_ev", "Core Event Store & Detection Tables", 440, 100, 400, 760, TINT_STORAGE),
            Container("p3_c_ca", "Alert Queue, Case Management & Operations", 880, 100, 360, 760, TINT_UI),
        ],
        cards=[
            Card(
                "p3_src",
                1,
                "Sources & Offsets",
                ["Tracks configured log inputs, byte offsets for rotation-safe tailing, and minute counters."],
                60,
                140,
                320,
                140,
                LAYER_PIPELINE,
                meta=["sources", "source_offsets", "ingest_stats"],
            ),
            Card(
                "p3_par",
                2,
                "Parser Catalog & Mappings",
                ["Stores the 7 built-in parser definitions and custom raw-attribute to schema field rules."],
                60,
                320,
                320,
                140,
                LAYER_PIPELINE,
                meta=["parsers", "field_mappings"],
            ),
            Card(
                "p3_enr",
                3,
                "Offline Enrichment Tables",
                ["Holds local host criticality/owners and IP/CIDR/user allow, deny, and watchlists."],
                60,
                500,
                320,
                140,
                LAYER_PIPELINE,
                meta=["assets", "watchlists"],
            ),
            Card(
                "p3_mal",
                4,
                "Quarantine & Saved Queries",
                ["Stores scrubbed unparseable lines with error reasons and analyst saved search queries."],
                60,
                680,
                320,
                140,
                LAYER_PIPELINE,
                meta=["malformed_events", "saved_queries"],
            ),
            Card(
                "p3_evt",
                5,
                "Events & FTS5 Index",
                ["Normalized events table with dedup_hash, duplicate_count, and trigger-synced events_fts."],
                460,
                140,
                360,
                160,
                FOCUS_GOLD,
                NEAR_BLACK,
                meta=["events", "events_fts", "idx_events_ts_epoch"],
            ),
            Card(
                "p3_rul",
                6,
                "Detection Rules & State",
                ["Stores correlation rules, immutable edit history, persisted windows, and suppressions."],
                460,
                360,
                360,
                160,
                LAYER_STORAGE,
                meta=["rules", "rule_versions", "rule_state", "suppressions"],
            ),
            Card(
                "p3_ret",
                7,
                "Retention & Dashboards",
                ["Defines per-group age/count/byte limits and custom multi-panel query dashboards."],
                460,
                560,
                360,
                140,
                LAYER_STORAGE,
                meta=["retention_policies", "dashboards", "dashboard_panels"],
            ),
            Card(
                "p3_aud",
                8,
                "Audit, Settings & Colors",
                ["Stores validated JSON AppConfig, persistent entity colors, and SHA-256 audit_log."],
                460,
                720,
                360,
                120,
                LAYER_AUDIT,
                meta=["audit_log", "settings", "category_colors"],
            ),
            Card(
                "p3_alt",
                9,
                "Alerts & Linked Events",
                ["Deduplicated alert records joined many-to-many with triggering events and triage notes."],
                900,
                140,
                320,
                160,
                LAYER_UI,
                meta=["alerts", "alert_events", "alert_notes"],
            ),
            Card(
                "p3_cas",
                10,
                "Investigation Cases",
                ["Groups related alerts with status history, analyst notes, and checklist tasks."],
                900,
                360,
                320,
                160,
                LAYER_UI,
                meta=["cases", "case_alerts", "case_notes", "case_tasks"],
            ),
            Card(
                "p3_not",
                11,
                "Notifications & Rules",
                ["Queues unread in-app and desktop notifications filtered by severity and quiet hours."],
                900,
                580,
                320,
                140,
                LAYER_AUDIT,
                meta=["notifications", "notification_rules"],
            ),
        ],
        edges=[
            Edge("p3_e1", "p3_src", "p3_evt", "FK events.source_id -> sources.id", 1.0, 0.5, 0.0, 0.35),
            Edge("p3_e2", "p3_par", "p3_src", "sources.parser & field_mappings", 0.5, 0.0, 0.5, 1.0),
            Edge("p3_e3", "p3_enr", "p3_evt", "enriches events.fields_json", 1.0, 0.35, 0.0, 0.75, [(410, 549), (410, 260)]),
            Edge("p3_e4", "p3_src", "p3_mal", "FK malformed_events.source_id", 0.0, 0.5, 0.0, 0.5, [(20, 210), (20, 750)]),
            Edge("p3_e5", "p3_evt", "p3_alt", "alert_events.event_id", 1.0, 0.5, 0.0, 0.5),
            Edge("p3_e6", "p3_rul", "p3_alt", "FK alerts.rule_id -> rules.id", 1.0, 0.35, 0.0, 0.8, [(860, 416), (860, 268)]),
            Edge("p3_e7", "p3_alt", "p3_cas", "case_alerts (alert_id, case_id)", 0.5, 1.0, 0.5, 0.0),
            Edge("p3_e8", "p3_alt", "p3_not", "new alert notification", 1.0, 0.5, 1.0, 0.5, [(1260, 220), (1260, 650)]),
            Edge("p3_e9", "p3_ret", "p3_evt", "prunes expired event_ids", 0.0, 0.5, 0.2, 1.0, [(430, 630), (430, 320), (532, 320)]),
            Edge("p3_e10", "p3_cas", "p3_aud", "case & alert mutations logged", 0.0, 0.85, 1.0, 0.5, [(850, 496), (850, 780)]),
        ],
    )

    p4 = PageSpec(
        pid="alerts",
        name="4 Alert lifecycle",
        title="Alert Lifecycle, Deduplication, and Case Escalation",
        subtitle="Transitions of AlertStatus in logforge-store from CorrelationEngine firing through closure and case export",
        width=1280,
        height=860,
        legend=[
            LegendItem("Correlation & Dedup", LAYER_PIPELINE),
            LegendItem("Focus: New Alert", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Analyst Triage", LAYER_UI),
            LegendItem("Closed / Exported", LAYER_STORAGE),
        ],
        containers=[
            Container("p4_c_gen", "Rule Firing, Suppression Check & Deduplication", 40, 100, 1200, 220, TINT_PIPELINE),
            Container("p4_c_st", "AlertStatus State Machine & Case Investigation", 40, 360, 1200, 420, TINT_UI),
        ],
        cards=[
            Card(
                "p4_fire",
                1,
                "Rule Match (FiredAlert)",
                ["CorrelationEngine emits rule_id, group_key, severity, and matching event_ids."],
                60,
                140,
                340,
                140,
                LAYER_PIPELINE,
                meta=["evaluate_event", "rule_state"],
            ),
            Card(
                "p4_sup",
                2,
                "Suppression & Window Gate",
                ["Checks active suppressions table; if an open alert shares (rule_id, group_key) inside suppression_seconds, merges."],
                460,
                140,
                360,
                140,
                LAYER_PIPELINE,
                meta=["is_suppressed", "raise_or_merge_alert"],
            ),
            Card(
                "p4_mrg",
                3,
                "Merged Into Open Alert",
                ["Increments hit_count, updates last_seen_at, and links new event_ids in alert_events."],
                880,
                140,
                340,
                140,
                LAYER_PIPELINE,
                meta=["hit_count + 1", "alert_events"],
            ),
            Card(
                "p4_new",
                4,
                "Status: new",
                ["Inserted into alerts with status='new', hit_count=1, and unread badge queued in notifications."],
                60,
                420,
                260,
                140,
                FOCUS_GOLD,
                NEAR_BLACK,
                meta=["AlertStatus::New", "alert list --status new"],
            ),
            Card(
                "p4_ack",
                5,
                "Status: acknowledged",
                ["Analyst claims alert via CLI, TUI ('a'), or GUI ('a') and optionally sets assignee or notes."],
                380,
                420,
                260,
                140,
                LAYER_UI,
                meta=["alert ack <id>", "alert assign", "alert note"],
            ),
            Card(
                "p4_lnk",
                6,
                "Status: linked_to_case",
                ["Alert attaches to a CaseRecord in case_alerts; its events join the chronological case timeline."],
                700,
                420,
                260,
                140,
                LAYER_UI,
                meta=["alert link-case", "CaseRecord"],
            ),
            Card(
                "p4_cls",
                7,
                "Status: closed",
                ["Closed with mandatory reason (resolved, false_positive, duplicate); future hits open a fresh alert."],
                1000,
                420,
                220,
                160,
                LAYER_STORAGE,
                meta=["alert close <id> --reason"],
            ),
            Card(
                "p4_exp",
                8,
                "Case Timeline & Export",
                ["Combines linked alerts, matched events, case_notes, and case_tasks into deterministic reports."],
                700,
                620,
                520,
                120,
                LAYER_STORAGE,
                meta=["case export <id> --report-format markdown|html|json|csv"],
            ),
        ],
        edges=[
            Edge("p4_e1", "p4_fire", "p4_sup", "FiredAlert candidate", 1.0, 0.5, 0.0, 0.5),
            Edge("p4_e2", "p4_sup", "p4_mrg", "within suppression_seconds", 1.0, 0.5, 0.0, 0.5),
            Edge("p4_e3", "p4_sup", "p4_new", "no active match -> INSERT", 0.25, 1.0, 0.5, 0.0, [(550, 340), (190, 340)]),
            Edge("p4_e4", "p4_new", "p4_ack", "acknowledge_alerts", 1.0, 0.5, 0.0, 0.5),
            Edge("p4_e5", "p4_ack", "p4_lnk", "link_alert_to_case", 1.0, 0.5, 0.0, 0.5),
            Edge("p4_e6", "p4_lnk", "p4_cls", "close_alerts + reason", 1.0, 0.5, 0.0, 0.45),
            Edge("p4_e7", "p4_new", "p4_cls", "direct close with reason", 0.5, 1.0, 0.25, 1.0, [(190, 600), (660, 600), (660, 592), (1055, 592)]),
            Edge("p4_e8", "p4_lnk", "p4_exp", "events, notes & tasks", 0.5, 1.0, 0.3, 0.0),
        ],
    )

    p5 = PageSpec(
        pid="rules",
        name="5 Detection rules",
        title="Stateful Correlation Rule Engine (logforge-detect)",
        subtitle="Six correlation evaluators over NormalizedEvent streams with SQLite window persistence across restarts",
        width=1280,
        height=960,
        legend=[
            LegendItem("Focus: Engine Core", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Six Rule Evaluators", LAYER_PIPELINE),
            LegendItem("SQLite Persistence", LAYER_STORAGE),
            LegendItem("Alert Output", SEV_CRITICAL),
        ],
        containers=[
            Container("p5_c_in", "Event Stream, Rule Packs & Central Evaluator", 40, 100, 1200, 180, TINT_SERVICE),
            Container("p5_c_k", "Six Stateful RuleKind Variants (src/detect/src/engine.rs)", 40, 320, 1200, 380, TINT_PIPELINE),
            Container("p5_c_out", "Window Checkpointing, Dry-Run Testing & Alert Raising", 40, 740, 1200, 160, TINT_STORAGE),
        ],
        cards=[
            Card(
                "p5_pack",
                1,
                "Starter & Custom RulePacks",
                ["8 bundled ATT&CK-mapped rules plus JSON pack validate, diff, import, and version history."],
                60,
                140,
                340,
                120,
                LAYER_SERVICE,
                meta=["starter_rule_pack", "rule import --dry-run"],
            ),
            Card(
                "p5_eng",
                2,
                "CorrelationEngine",
                ["Compiles rule queries via logforge-query and evaluates each NormalizedEvent in timestamp order."],
                460,
                140,
                360,
                120,
                FOCUS_GOLD,
                NEAR_BLACK,
                meta=["evaluate_event", "check_absences"],
            ),
            Card(
                "p5_dry",
                3,
                "Historical Dry-Run Tester",
                ["Replays stored events against a candidate rule without creating alerts or mutating state."],
                880,
                140,
                340,
                120,
                LAYER_SERVICE,
                meta=["dry_run_rule", "logforge rule test <id>"],
            ),
            Card(
                "p5_k1",
                4,
                "1. Threshold",
                ["Counts matching events per group_key inside window_seconds; enforces cooldown until window expires."],
                60,
                360,
                360,
                140,
                LAYER_PIPELINE,
                meta=["threshold", "group_key", "window_seconds"],
            ),
            Card(
                "p5_k2",
                5,
                "2. Ordered Sequence",
                ["Advances per-key state across 2+ ordered step queries within window_seconds."],
                460,
                360,
                360,
                140,
                LAYER_PIPELINE,
                meta=["steps: Vec<String>", "group_key"],
            ),
            Card(
                "p5_k3",
                6,
                "3. Rate Change",
                ["Fires when short_window_seconds rate >= factor * baseline_window_seconds rate and >= min_events."],
                860,
                360,
                360,
                140,
                LAYER_PIPELINE,
                meta=["factor", "short_window", "baseline_window"],
            ),
            Card(
                "p5_k4",
                7,
                "4. First Seen",
                ["Tracks observed value_field per scope_field and fires when a new value appears post-baseline."],
                60,
                540,
                360,
                140,
                LAYER_PIPELINE,
                meta=["value_field", "scope_field"],
            ),
            Card(
                "p5_k5",
                8,
                "5. Absence (Heartbeat)",
                ["Records last timestamp per group_key and fires when silence exceeds max_silence_seconds."],
                460,
                540,
                360,
                140,
                LAYER_PIPELINE,
                meta=["max_silence_seconds", "check_absences"],
            ),
            Card(
                "p5_k6",
                9,
                "6. Distinct Count",
                ["Fires when one group_key touches >= threshold distinct values of distinct_field in window."],
                860,
                540,
                360,
                140,
                LAYER_PIPELINE,
                meta=["distinct_field", "threshold"],
            ),
            Card(
                "p5_st",
                10,
                "SQLite Window Persistence",
                ["Serializes open buckets, sequence steps, and seen sets to rule_state.state_json on each batch."],
                120,
                760,
                460,
                120,
                LAYER_STORAGE,
                meta=["PersistedRuleState", "rule_state"],
            ),
            Card(
                "p5_al",
                11,
                "FiredAlert Dispatch",
                ["Passes rule_id, severity, group_key, and matched event_ids to raise_or_merge_alert."],
                700,
                760,
                460,
                120,
                SEV_CRITICAL,
                meta=["FiredAlert", "alerts"],
            ),
        ],
        edges=[
            Edge("p5_e1", "p5_pack", "p5_eng", "validated DetectionRule list", 1.0, 0.5, 0.0, 0.5),
            Edge("p5_e2", "p5_eng", "p5_dry", "isolated rule replay", 1.0, 0.5, 0.0, 0.5),
            Edge("p5_e3", "p5_eng", "p5_k1", "threshold dispatch", 0.2, 1.0, 0.5, 0.0, [(532, 300), (240, 300)]),
            Edge("p5_e4", "p5_eng", "p5_k2", "sequence dispatch", 0.5, 1.0, 0.5, 0.0),
            Edge("p5_e5", "p5_eng", "p5_k3", "rate_change dispatch", 0.8, 1.0, 0.5, 0.0, [(748, 300), (1040, 300)]),
            Edge("p5_e6", "p5_eng", "p5_k4", "first_seen dispatch", 0.1, 1.0, 0.0, 0.5, [(496, 290), (20, 290), (20, 610)]),
            Edge("p5_e7", "p5_eng", "p5_k5", "absence dispatch", 0.15, 1.0, 0.0, 0.5, [(514, 310), (440, 310), (440, 610)]),
            Edge("p5_e8", "p5_eng", "p5_k6", "distinct_count dispatch", 0.9, 1.0, 1.0, 0.5, [(784, 290), (1260, 290), (1260, 610)]),
            Edge("p5_e9", "p5_k4", "p5_st", "export_states JSON", 0.5, 1.0, 0.25, 0.0),
            Edge("p5_e10", "p5_k1", "p5_al", "threshold FiredAlert", 0.0, 0.5, 0.15, 0.0, [(32, 430), (32, 720), (769, 720)], stroke=SEV_CRITICAL),
            Edge("p5_e11", "p5_k2", "p5_al", "sequence FiredAlert", 1.0, 0.5, 0.35, 0.0, [(840, 430), (840, 710), (861, 710)], stroke=SEV_CRITICAL),
            Edge("p5_e12", "p5_k5", "p5_al", "absence FiredAlert", 0.7, 1.0, 0.55, 0.0, stroke=SEV_CRITICAL),
            Edge("p5_e13", "p5_k6", "p5_al", "distinct_count FiredAlert", 0.5, 1.0, 0.85, 0.0, stroke=SEV_CRITICAL),
            Edge("p5_e14", "p5_k3", "p5_al", "rate_change FiredAlert", 1.0, 0.7, 1.0, 0.5, [(1248, 458), (1248, 820)], stroke=SEV_CRITICAL),
        ],
    )

    p6 = PageSpec(
        pid="frontends",
        name="6 Front ends",
        title="Three Synchronized Front Ends Over One Service Layer",
        subtitle="Capability parity across Desktop GUI, Terminal UI, and CLI sharing NAV_ITEMS, themes, and SQLite WAL",
        width=1280,
        height=900,
        legend=[
            LegendItem("Three Front Ends", LAYER_UI),
            LegendItem("Focus: Design System", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Shared Service", LAYER_SERVICE),
            LegendItem("SQLite WAL Sync", LAYER_STORAGE),
        ],
        containers=[
            Container("p6_c_fe", "Analyst Interfaces (Parity Enforced by CLI / TUI / GUI Capability Matrix)", 40, 100, 1200, 220, TINT_UI),
            Container("p6_c_ui", "Shared Design System & 14 Navigation Screens (logforge-ui)", 40, 360, 1200, 220, TINT_SERVICE),
            Container("p6_c_be", "Unified Service Boundary & Concurrent SQLite WAL File", 40, 620, 1200, 220, TINT_STORAGE),
        ],
        cards=[
            Card(
                "p6_gui",
                1,
                "Desktop GUI (logforge gui)",
                [
                    "Custom pixel buffer rendered via winit + softbuffer.",
                    "Supports file drag-and-drop, facet pivots, undo ('z'), and palette (Ctrl+K).",
                ],
                60,
                140,
                360,
                160,
                LAYER_UI,
                meta=["GuiApp", "screens_intake.rs", "screens_ops.rs"],
            ),
            Card(
                "p6_tui",
                2,
                "Terminal UI (logforge tui)",
                [
                    "Full-screen crossterm session for SSH and local terminals.",
                    "Supports '/', '[', Ctrl+K, 'a'/'c' alert triage, and --monochrome.",
                ],
                460,
                140,
                360,
                160,
                LAYER_UI,
                meta=["TuiApp", "TrueColor / ANSI-16 / NO_COLOR"],
            ),
            Card(
                "p6_cli",
                3,
                "Scriptable CLI (logforge <cmd>)",
                [
                    "Non-interactive subcommands with exit codes 0..6.",
                    "Emits --format table, json, or csv plus shell completions and ROFF manpage.",
                ],
                860,
                140,
                360,
                160,
                LAYER_UI,
                meta=["execute_cli", "args.rs", "output.rs"],
            ),
            Card(
                "p6_ds",
                4,
                "Custom UI Primitives (logforge-ui)",
                [
                    "ThemeTokens (Light, Dark, High Contrast + 5 palettes), OKLCH category colors,",
                    "collapsible NavRailState (248px/64px), DataTableState, and 6 chart renderers.",
                ],
                60,
                400,
                560,
                160,
                FOCUS_GOLD,
                NEAR_BLACK,
                meta=["Canvas", "NavRailState", "SeverityPalette"],
            ),
            Card(
                "p6_nav",
                5,
                "14 Shared Screens (NAV_ITEMS)",
                [
                    "Overview, Search, Saved Queries, Sources, Schema, Detections, Alerts,",
                    "Cases, Dashboards, Retention, Notifications, Audit, Settings, About.",
                ],
                660,
                400,
                560,
                160,
                LAYER_SERVICE,
                meta=["NAV_ITEMS", "Alt+1..Alt+0, Ctrl+,, F1"],
            ),
            Card(
                "p6_svc",
                6,
                "LogforgeService Façade",
                [
                    "Exposes identical typed methods to GUI, TUI, and CLI without leaking SQL;",
                    "validates inputs and records actor ('gui', 'tui', 'cli') in audit_log.",
                ],
                60,
                660,
                560,
                140,
                LAYER_SERVICE,
                meta=["src/service/src/{intake,detections,admin}.rs"],
            ),
            Card(
                "p6_wal",
                7,
                "Shared SQLite WAL Database",
                [
                    "Concurrent readers and serialized writer over logforge.db (-wal / -shm);",
                    "mutations from any front end become visible to the others immediately.",
                ],
                660,
                660,
                560,
                140,
                LAYER_STORAGE,
                meta=["PRAGMA journal_mode = WAL", "--db / LOGFORGE_DB"],
            ),
        ],
        edges=[
            Edge("p6_e1", "p6_ds", "p6_gui", "Canvas, widgets & charts", 0.35, 0.0, 0.5, 1.0),
            Edge("p6_e2", "p6_ds", "p6_tui", "ThemeTokens & palettes", 0.75, 0.0, 0.3, 1.0),
            Edge("p6_e3", "p6_nav", "p6_gui", "14 screen definitions", 0.2, 0.0, 0.85, 1.0, [(772, 340), (366, 340)]),
            Edge("p6_e4", "p6_nav", "p6_tui", "14 screen definitions", 0.4, 0.0, 0.7, 1.0),
            Edge("p6_e5", "p6_nav", "p6_cli", "capability parity", 0.8, 0.0, 0.5, 1.0),
            Edge("p6_e6", "p6_gui", "p6_svc", "LogforgeService calls", 0.0, 0.5, 0.0, 0.5, [(20, 220), (20, 730)]),
            Edge("p6_e7", "p6_tui", "p6_svc", "LogforgeService calls", 0.5, 1.0, 0.7, 0.0, [(640, 320), (640, 600), (452, 600)]),
            Edge("p6_e8", "p6_cli", "p6_svc", "LogforgeService calls", 1.0, 0.5, 0.9, 0.0, [(1260, 220), (1260, 600), (564, 600)]),
            Edge("p6_e9", "p6_svc", "p6_wal", "WAL transactions & FTS5 queries", 1.0, 0.5, 0.0, 0.5),
        ],
    )

    p7 = PageSpec(
        pid="ingest",
        name="7 Ingestion and backpressure",
        title="Ingestion Sources, Bounded Queue, and Backpressure Policies",
        subtitle="Memory-bounded log acquisition in logforge-ingest with rotation-safe offsets and loopback-only sockets",
        width=1280,
        height=900,
        legend=[
            LegendItem("File & Loopback Inputs", LAYER_PIPELINE),
            LegendItem("Focus: Bounded Queue", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Drop / Block Accounting", SEV_MEDIUM),
            LegendItem("Transactional Consumer", LAYER_STORAGE),
        ],
        containers=[
            Container("p7_c_src", "Six SourceKind Producers (Network Listeners Disabled by Default)", 40, 100, 380, 740, TINT_PIPELINE),
            Container("p7_c_q", "Bounded Sync Channel & Backpressure Policy", 460, 100, 380, 740, TINT_SERVICE),
            Container("p7_c_con", "Batch Consumer, Offsets & Health Metrics", 880, 100, 360, 740, TINT_STORAGE),
        ],
        cards=[
            Card(
                "p7_fb",
                1,
                "Batch File & Drag-and-Drop",
                ["Streams log files line-by-line with UTF-8 lossy recovery and 16 KB line truncation."],
                60,
                140,
                340,
                140,
                LAYER_PIPELINE,
                meta=["file_batch", "ingest file <path>"],
            ),
            Card(
                "p7_ft",
                2,
                "Resumable Tail & Dir Glob",
                ["Tracks (source_id, file_key) byte offsets; resets offset to 0 when file shrinks on rotation."],
                60,
                320,
                340,
                160,
                LAYER_PIPELINE,
                meta=["file_tail", "directory_watch", "--resume"],
            ),
            Card(
                "p7_net",
                3,
                "Opt-In Loopback Listeners",
                ["TCP syslog (5514), UDP syslog (5514), HTTP JSONL (8514); non-loopback IPs rejected."],
                60,
                520,
                340,
                160,
                LAYER_PIPELINE,
                meta=["validate_loopback_bind", "127.0.0.1 / ::1"],
            ),
            Card(
                "p7_q",
                4,
                "Bounded Intake Queue",
                ["Fixed-capacity sync_channel (default 8192, range 1..1,000,000) holding RawIntakeItem."],
                480,
                160,
                340,
                160,
                FOCUS_GOLD,
                NEAR_BLACK,
                meta=["bounded_intake_queue", "queue_depth()"],
            ),
            Card(
                "p7_blk",
                5,
                "Policy A: block_reader (Default)",
                ["SyncSender::send parks the producer when full so batch files lose zero lines."],
                480,
                380,
                340,
                160,
                LAYER_SERVICE,
                meta=["DropPolicy::BlockReader"],
            ),
            Card(
                "p7_drp",
                6,
                "Policy B: drop_newest",
                ["try_send drops excess lines when full and increments exact per-source dropped_by_source."],
                480,
                580,
                340,
                160,
                SEV_MEDIUM,
                meta=["DropPolicy::DropNewest", "TrySendError::Full"],
            ),
            Card(
                "p7_bat",
                7,
                "Single-Pass Batch Writer",
                ["Drains up to max_batch items, parses/redacts/enriches, and commits one WAL transaction."],
                900,
                160,
                320,
                180,
                LAYER_STORAGE,
                meta=["IntakeReceiver::drain_batch", "insert_batch"],
            ),
            Card(
                "p7_off",
                8,
                "Saved Byte Offsets",
                ["Persists new byte position to source_offsets only after the event batch commits."],
                900,
                400,
                320,
                160,
                LAYER_STORAGE,
                meta=["save_source_offset", "source_offsets"],
            ),
            Card(
                "p7_st",
                9,
                "Ingest Stats & Source Health",
                ["Records accepted, duplicate, malformed, and dropped counts per 60s bucket and source."],
                900,
                620,
                320,
                160,
                LAYER_STORAGE,
                meta=["ingest_stats", "sources.dropped_count"],
            ),
        ],
        edges=[
            Edge("p7_e1", "p7_fb", "p7_q", "RawIntakeItem", 1.0, 0.5, 0.0, 0.35),
            Edge("p7_e2", "p7_ft", "p7_q", "RawIntakeItem + offset", 1.0, 0.35, 0.0, 0.65, [(440, 376), (440, 264)]),
            Edge("p7_e3", "p7_net", "p7_q", "loopback RawIntakeItem", 1.0, 0.5, 0.0, 0.85, [(430, 600), (430, 296)]),
            Edge("p7_e4", "p7_q", "p7_blk", "when full + block_reader", 0.3, 1.0, 0.3, 0.0),
            Edge("p7_e5", "p7_q", "p7_drp", "when full + drop_newest", 0.0, 0.9, 0.0, 0.5, [(468, 304), (468, 660)]),
            Edge("p7_e6", "p7_q", "p7_bat", "drain_batch(max_batch)", 1.0, 0.5, 0.0, 0.45),
            Edge("p7_e7", "p7_bat", "p7_off", "committed byte offset", 0.5, 1.0, 0.5, 0.0),
            Edge("p7_e8", "p7_bat", "p7_st", "accepted / dup / malformed", 1.0, 0.5, 1.0, 0.35, [(1250, 250), (1250, 676)]),
            Edge("p7_e9", "p7_drp", "p7_st", "drain_dropped_counts()", 1.0, 0.65, 0.0, 0.5),
            Edge("p7_e10", "p7_off", "p7_ft", "resume offset on restart", 0.0, 0.5, 1.0, 0.8, [(860, 480), (860, 780), (420, 780), (420, 448)]),
        ],
    )

    return [p1, p2, p3, p4, p5, p6, p7]


def verify_xml_roundtrip(xml_bytes: bytes, pages: list[PageSpec]) -> None:
    parsed = ET.fromstring(xml_bytes)
    if parsed.tag != "mxfile" or parsed.attrib.get("compressed") != "false":
        raise ValueError("Root mxfile element must have compressed='false'")
    diagrams = parsed.findall("diagram")
    if len(diagrams) != len(pages):
        raise ValueError(f"Expected {len(pages)} diagram pages, found {len(diagrams)}")

    for diag in diagrams:
        dname = diag.attrib.get("name", "")
        cells = diag.findall(".//mxCell")
        vertex_ids = {c.attrib["id"] for c in cells if c.attrib.get("vertex") == "1"}
        edges = [c for c in cells if c.attrib.get("edge") == "1"]
        if not edges:
            raise ValueError(f"XML page '{dname}' has zero edges")
        for edge in edges:
            src = edge.attrib.get("source", "")
            dst = edge.attrib.get("target", "")
            if src not in vertex_ids or dst not in vertex_ids:
                raise ValueError(f"XML edge on '{dname}' points to missing vertex: {src} -> {dst}")


def maybe_export_with_drawio_cli(drawio_path: Path, pages: list[PageSpec]) -> None:
    cli = shutil.which("drawio") or shutil.which("draw.io")
    if not cli:
        return
    out_dir = drawio_path.parent / "preview"
    out_dir.mkdir(parents=True, exist_ok=True)
    for idx in range(len(pages)):
        out_png = out_dir / f"page-{idx + 1}.png"
        subprocess.run(
            [cli, "--export", "--format", "png", "--page-index", str(idx), "-o", str(out_png), str(drawio_path)],
            check=True,
        )


def main() -> int:
    pages = define_pages()
    validate_pages(pages)
    tree = build_mxfile(pages)
    out_path = Path(__file__).resolve().parent / "logforge-siem.drawio"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    xml_str = ET.tostring(tree.getroot(), encoding="unicode")
    full_xml = '<?xml version="1.0" encoding="UTF-8"?>\n' + xml_str + "\n"
    verify_xml_roundtrip(full_xml.encode("utf-8"), pages)
    out_path.write_text(full_xml, encoding="utf-8")
    maybe_export_with_drawio_cli(out_path, pages)
    print(f"Wrote {out_path} ({len(pages)} pages validated)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
