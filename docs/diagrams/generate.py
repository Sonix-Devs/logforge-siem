#!/usr/bin/env python3
import argparse
from dataclasses import dataclass, field
from pathlib import Path
import html
import math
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

HEADER_STRIP_H = 40
LEGEND_BOX_W = 150
LEGEND_PITCH = 158
GROUP_PAD = 20
H_GUTTER = 80
V_GUTTER = 60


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
    group_id: str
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
    label_pos: tuple[int, int] | None = None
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
    svg_name: str
    title: str
    subtitle: str
    width: int
    height: int
    card_w: int
    card_h: int
    legend: list[LegendItem]
    containers: list[Container]
    cards: list[Card]
    edges: list[Edge]


def snap20(val: int, ctx: str = "") -> int:
    if val % 20 != 0:
        raise ValueError(f"Coordinate {val} is not on the 20 px grid ({ctx})")
    return val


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
SANS_WIDTHS = dict(zip(ASCII_ROW, SANS_UNITS))
BOLD_WIDTHS = dict(zip(ASCII_ROW, BOLD_UNITS))
MONO_UNIT = 602

FONT_TITLE = 11
FONT_DESC = 10
FONT_META = 9
FONT_LABEL = 10
FONT_GROUP = 11
FONT_LEGEND = 10
CARD_PAD_X = 26
CARD_TEXT_TOP = 60
CARD_DESC_STEP = 14
CARD_META_STEP = 13
CARD_META_GAP = 4
CARD_BOTTOM_PAD = 6
DESCENDER = 3.0


def text_width(text: str, size: float, bold: bool = False, mono: bool = False) -> float:
    if mono:
        return len(text) * MONO_UNIT * size / 1000.0
    table = BOLD_WIDTHS if bold else SANS_WIDTHS
    units = sum(table.get(ch, 1000) for ch in text)
    return units * size / 1000.0


def wrap_px(text: str, max_px: float, size: float, mono: bool = False) -> list[str]:
    words = text.split(" ")
    out: list[str] = []
    cur = ""
    for word in words:
        candidate = word if not cur else cur + " " + word
        if text_width(candidate, size, mono=mono) <= max_px:
            cur = candidate
            continue
        if cur:
            out.append(cur)
            cur = ""
        if text_width(word, size, mono=mono) <= max_px:
            cur = word
            continue
        chunk = ""
        for ch in word:
            if chunk and text_width(chunk + ch, size, mono=mono) > max_px:
                out.append(chunk)
                chunk = ch
            else:
                chunk += ch
        cur = chunk
    if cur:
        out.append(cur)
    return out or [""]


def wrapped_description_lines(card: Card) -> list[str]:
    usable_px = card.w - CARD_PAD_X - 4
    result: list[str] = []
    for raw in card.lines:
        result.extend(wrap_px(raw, usable_px, FONT_DESC))
    return result


def wrapped_meta_lines(card: Card) -> list[str]:
    if not card.meta:
        return []
    usable_px = card.w - CARD_PAD_X - 4
    return wrap_px(" · ".join(card.meta), usable_px, FONT_META, mono=True)


def estimate_card_metrics(card: Card) -> tuple[int, int, int]:
    desc_lines = wrapped_description_lines(card)
    meta_lines = wrapped_meta_lines(card)
    title_px = text_width(card.title, FONT_TITLE, bold=True)
    desc_px = max((text_width(line, FONT_DESC) for line in desc_lines), default=0.0)
    meta_px = max((text_width(line, FONT_META, mono=True) for line in meta_lines), default=0.0)
    needed_w = int(math.ceil(max(title_px, desc_px, meta_px) + CARD_PAD_X))
    last_baseline = CARD_TEXT_TOP + (len(desc_lines) - 1) * CARD_DESC_STEP
    if meta_lines:
        last_baseline += CARD_META_GAP + CARD_META_STEP + (len(meta_lines) - 1) * CARD_META_STEP
    needed_h = int(math.ceil(last_baseline + DESCENDER + CARD_BOTTOM_PAD))
    return len(desc_lines), needed_w, needed_h


def group_chip_width(cont: Container) -> int:
    return int(math.ceil(text_width(cont.title, FONT_GROUP, bold=True))) + 28


def card_html(card: Card) -> str:
    title_esc = html.escape(card.title)
    desc_lines = wrapped_description_lines(card)
    body_parts = [
        f'<div style="font-size:10px;line-height:1.35;color:{NEAR_BLACK};margin-top:4px;">'
        + "<br/>".join(html.escape(line) for line in desc_lines)
        + "</div>"
    ]
    if card.meta:
        meta_esc = " &middot; ".join(html.escape(m) for m in card.meta)
        body_parts.append(
            f'<div style="font-size:9px;line-height:1.3;color:{NEAR_BLACK};'
            f'margin-top:5px;font-family:monospace;">{meta_esc}</div>'
        )
    return (
        f'<div style="text-align:left;padding:0px;">'
        f'<div style="font-weight:700;font-size:11px;color:{NEAR_BLACK};">{title_esc}</div>'
        + "".join(body_parts)
        + "</div>"
    )


def edge_points(edge: Edge, card_map: dict[str, Card]) -> list[tuple[float, float]]:
    sc = card_map[edge.src]
    dc = card_map[edge.dst]
    sx = sc.x + sc.w * edge.exit_x
    sy = sc.y + sc.h * edge.exit_y
    dx = dc.x + dc.w * edge.entry_x
    dy = dc.y + dc.h * edge.entry_y
    pts = [(sx, sy)] + [(float(wx), float(wy)) for wx, wy in edge.waypoints] + [(dx, dy)]
    for i in range(len(pts) - 1):
        x1, y1 = pts[i]
        x2, y2 = pts[i + 1]
        if abs(x1 - x2) > 0.5 and abs(y1 - y2) > 0.5:
            raise ValueError(
                f"Non-orthogonal segment on edge '{edge.eid}': ({x1},{y1}) -> ({x2},{y2})"
            )
    return pts


def edge_length(pts: list[tuple[float, float]]) -> float:
    total = 0.0
    for i in range(len(pts) - 1):
        total += math.hypot(pts[i + 1][0] - pts[i][0], pts[i + 1][1] - pts[i][1])
    return total


def point_at_fraction(pts: list[tuple[float, float]], frac: float) -> tuple[float, float]:
    total = edge_length(pts)
    if total <= 1e-6:
        return pts[0]
    target = total * (0.5 + frac * 0.5)
    target = max(0.0, min(total, target))
    acc = 0.0
    for i in range(len(pts) - 1):
        seg = math.hypot(pts[i + 1][0] - pts[i][0], pts[i + 1][1] - pts[i][1])
        if acc + seg >= target and seg > 1e-6:
            t = (target - acc) / seg
            return (
                pts[i][0] + (pts[i + 1][0] - pts[i][0]) * t,
                pts[i][1] + (pts[i + 1][1] - pts[i][1]) * t,
            )
        acc += seg
    return pts[-1]


def closest_point_on_polyline(
    px: float, py: float, pts: list[tuple[float, float]]
) -> tuple[float, float, float]:
    best = (float("inf"), pts[0][0], pts[0][1])
    for i in range(len(pts) - 1):
        ax, ay = pts[i]
        bx, by = pts[i + 1]
        dx = bx - ax
        dy = by - ay
        if abs(dx) < 1e-9 and abs(dy) < 1e-9:
            cx, cy = ax, ay
        else:
            t = ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)
            t = max(0.0, min(1.0, t))
            cx, cy = ax + dx * t, ay + dy * t
        dist = math.hypot(px - cx, py - cy)
        if dist < best[0]:
            best = (dist, cx, cy)
    return best


def compute_label_geometry(
    edge: Edge, card_map: dict[str, Card]
) -> tuple[float, float, float, float, float, float, float] | None:
    if not edge.label:
        return None
    pts = edge_points(edge, card_map)
    lw = math.ceil(text_width(edge.label, FONT_LABEL)) + 12
    lh = 18.0
    if edge.label_pos is not None:
        _, cx, cy = closest_point_on_polyline(
            float(edge.label_pos[0]), float(edge.label_pos[1]), pts
        )
    else:
        cx, cy = point_at_fraction(pts, 0.0)
    mid_x, mid_y = point_at_fraction(pts, 0.0)
    off_x = round(cx - mid_x, 1)
    off_y = round(cy - mid_y, 1)
    rx = cx - lw / 2.0
    ry = cy - lh / 2.0
    return (rx, ry, lw, lh, 0.0, off_x, off_y)


def point_segment_distance(
    px: float, py: float, ax: float, ay: float, bx: float, by: float
) -> float:
    dx = bx - ax
    dy = by - ay
    if abs(dx) < 1e-9 and abs(dy) < 1e-9:
        return math.hypot(px - ax, py - ay)
    t = ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)
    t = max(0.0, min(1.0, t))
    return math.hypot(px - (ax + dx * t), py - (ay + dy * t))


def point_polyline_distance(
    px: float, py: float, pts: list[tuple[float, float]]
) -> float:
    best = float("inf")
    for i in range(len(pts) - 1):
        best = min(
            best,
            point_segment_distance(px, py, pts[i][0], pts[i][1], pts[i + 1][0], pts[i + 1][1]),
        )
    return best


def rects_overlap(
    ax: float, ay: float, aw: float, ah: float, bx: float, by: float, bw: float, bh: float
) -> bool:
    return not (ax + aw <= bx or bx + bw <= ax or ay + ah <= by or by + bh <= ay)


def segment_hits_rect(
    p1: tuple[float, float],
    p2: tuple[float, float],
    rx: float,
    ry: float,
    rw: float,
    rh: float,
) -> bool:
    steps = 48
    for idx in range(1, steps):
        t = idx / steps
        px = p1[0] + (p2[0] - p1[0]) * t
        py = p1[1] + (p2[1] - p1[1]) * t
        if rx + 1.0 < px < rx + rw - 1.0 and ry + 1.0 < py < ry + rh - 1.0:
            return True
    return False


def ortho_segments_cross(
    a1: tuple[float, float],
    a2: tuple[float, float],
    b1: tuple[float, float],
    b2: tuple[float, float],
) -> bool:
    a_horiz = abs(a1[1] - a2[1]) < 0.5
    b_horiz = abs(b1[1] - b2[1]) < 0.5
    if a_horiz == b_horiz:
        if a_horiz and abs(a1[1] - b1[1]) < 0.5:
            ax1, ax2 = sorted((a1[0], a2[0]))
            bx1, bx2 = sorted((b1[0], b2[0]))
            return min(ax2, bx2) - max(ax1, bx1) > 1.0
        if (not a_horiz) and abs(a1[0] - b1[0]) < 0.5:
            ay1, ay2 = sorted((a1[1], a2[1]))
            by1, by2 = sorted((b1[1], b2[1]))
            return min(ay2, by2) - max(ay1, by1) > 1.0
        return False
    if a_horiz:
        hx1, hx2 = sorted((a1[0], a2[0]))
        hy = a1[1]
        vx = b1[0]
        vy1, vy2 = sorted((b1[1], b2[1]))
    else:
        hx1, hx2 = sorted((b1[0], b2[0]))
        hy = b1[1]
        vx = a1[0]
        vy1, vy2 = sorted((a1[1], a2[1]))
    return (hx1 + 1.0 < vx < hx2 - 1.0) and (vy1 + 1.0 < hy < vy2 - 1.0)


def label_size(label: str) -> tuple[float, float]:
    return math.ceil(text_width(label, FONT_LABEL)) + 12, 18.0


def candidate_label_boxes(
    edge: Edge, card_map: dict[str, Card]
) -> list[tuple[float, float, float, float]]:
    pts = edge_points(edge, card_map)
    lw, lh = label_size(edge.label)
    boxes: list[tuple[float, float, float, float]] = []
    seen: set[tuple[int, int]] = set()
    for seg_i in range(len(pts) - 1):
        x1, y1 = pts[seg_i]
        x2, y2 = pts[seg_i + 1]
        seg_len = math.hypot(x2 - x1, y2 - y1)
        if seg_len < 24:
            continue
        steps = max(int(seg_len // 8), 2)
        if abs(x2 - x1) < 0.5:
            shifts = [(0.0, 0.0), (0.0, 16.0), (0.0, -16.0), (0.0, 24.0), (0.0, -24.0)]
        else:
            shifts = [(0.0, 0.0), (16.0, 0.0), (-16.0, 0.0), (24.0, 0.0), (-24.0, 0.0)]
        for step in range(1, steps):
            t = step / steps
            base_x = x1 + (x2 - x1) * t
            base_y = y1 + (y2 - y1) * t
            for shx, shy in shifts:
                cx = base_x + shx
                cy = base_y + shy
                key = (int(round(cx)), int(round(cy)))
                if key in seen:
                    continue
                seen.add(key)
                boxes.append((cx - lw / 2.0, cy - lh / 2.0, lw, lh))
    return boxes


def pick_label_box(
    edge: Edge,
    card_map: dict[str, Card],
    obstacles: list[tuple[float, float, float, float]],
    taken: list[tuple[float, float, float, float]],
    title_boxes: list[tuple[float, float, float, float]],
    other_edges: list[list[tuple[float, float]]],
    page_w: float,
    page_h: float,
) -> tuple[float, float, float, float] | None:
    best: tuple[float, float, float, float] | None = None
    best_score = float("inf")
    mid = point_at_fraction(edge_points(edge, card_map), 0.0)
    for box in candidate_label_boxes(edge, card_map):
        bx, by, bw, bh = box
        if bx < 12 or by < 12 or bx + bw > page_w - 12 or by + bh > page_h - 52:
            continue
        if any(rects_overlap(bx, by, bw, bh, ox, oy, ow, oh) for ox, oy, ow, oh in obstacles):
            continue
        if any(rects_overlap(bx, by, bw, bh, ox, oy, ow, oh) for ox, oy, ow, oh in title_boxes):
            continue
        if any(
            rects_overlap(bx, by, bw, bh, tx - 4, ty - 2, tw + 8, th + 4)
            for tx, ty, tw, th in taken
        ):
            continue
        covers = False
        for pts_b in other_edges:
            for i in range(len(pts_b) - 1):
                if segment_hits_rect(pts_b[i], pts_b[i + 1], bx, by, bw, bh):
                    covers = True
                    break
            if covers:
                break
        if covers:
            continue
        score = math.hypot(bx + bw / 2.0 - mid[0], by + bh / 2.0 - mid[1])
        score += 0.8 * (
            max(0.0, 56.0 - bx)
            + max(0.0, bx + bw - (page_w - 56.0))
            + max(0.0, 56.0 - by)
            + max(0.0, by + bh - (page_h - 56.0))
        )
        if score < best_score:
            best_score = score
            best = box
    return best


def solve_labels(page: PageSpec) -> None:
    card_map = {c.cid: c for c in page.cards}
    obstacles = [(c.x - 2, c.y - 2, c.w + 4, c.h + 4) for c in page.cards]
    title_boxes = [(c.x, c.y, group_chip_width(c), HEADER_STRIP_H - 6) for c in page.containers]
    all_edges = [(e.eid, edge_points(e, card_map)) for e in page.edges]
    taken: list[tuple[float, float, float, float]] = []
    for edge in page.edges:
        if not edge.label:
            continue
        others = [pts for eid, pts in all_edges if eid != edge.eid]
        box = pick_label_box(
            edge, card_map, obstacles, taken, title_boxes, others, page.width, page.height
        )
        if box is None:
            continue
        bx, by, bw, bh = box
        edge.label_pos = (int(round(bx + bw / 2.0)), int(round(by + bh / 2.0)))
        taken.append(box)


def validate_pages(pages: list[PageSpec], quiet: bool = False) -> list[str]:
    expected = [
        ("1 Architecture", "architecture.svg"),
        ("2 How it works", "flow.svg"),
        ("3 Data model", "data-model.svg"),
        ("4 Alert lifecycle", "alert-states.svg"),
        ("5 Detection rules", "detection-rules.svg"),
        ("6 Front ends", "front-ends.svg"),
        ("7 Ingestion and backpressure", "ingestion.svg"),
    ]
    actual = [(p.name, p.svg_name) for p in pages]
    if actual != expected:
        raise ValueError(f"Page list mismatch: {actual} != {expected}")

    for page in pages:
        solve_labels(page)

    report_lines: list[str] = []
    problems: list[str] = []
    banned_labels = {"data", "uses", "calls", "flow", "link"}

    for page in pages:
        tag = page.name
        snap20(page.width, f"{tag}.width")
        snap20(page.height, f"{tag}.height")
        snap20(page.card_w, f"{tag}.card_w")
        snap20(page.card_h, f"{tag}.card_h")

        if page.width > 1600:
            problems.append(f"[{tag}] page width {page.width}px exceeds the 1600px export cap")
        if not page.edges:
            problems.append(f"[{tag}] page has zero edges")
        if len(page.containers) < 2:
            problems.append(f"[{tag}] page needs at least two group frames")

        header_px = max(
            text_width(page.title, 18, bold=True), text_width(page.subtitle, 11)
        )
        if 40 + header_px > page.width - 40:
            problems.append(
                f"[{tag}] header text needs {int(header_px) + 80}px, page is {page.width}px"
            )
        legend_total = len(page.legend) * LEGEND_PITCH
        if header_px + 24 > page.width - 80 - legend_total:
            problems.append(
                f"[{tag}] header text collides with the legend strip "
                f"({int(header_px) + 24}px vs {page.width - 80 - legend_total}px free)"
            )
        for item in page.legend:
            need = text_width(item.label, FONT_LEGEND, bold=True)
            if need > LEGEND_BOX_W - 10:
                problems.append(
                    f"[{tag}] legend label '{item.label}' needs {int(need) + 10}px, "
                    f"box is {LEGEND_BOX_W}px"
                )
        footer_text = (
            f"LogForge-SIEM  |  Sonix Devs  |  {tag}  |  Local-first Rust SIEM over SQLite WAL"
        )
        if 40 + text_width(footer_text, 10) > page.width - 40:
            problems.append(f"[{tag}] footer text is wider than the page")
        footer_top = page.height - 46
        for cont in page.containers:
            if cont.y + cont.h > footer_top:
                problems.append(
                    f"[{tag}] group '{cont.cid}' reaches {cont.y + cont.h}px and touches the footer band"
                )
        for c in page.cards:
            if c.y + c.h > footer_top:
                problems.append(f"[{tag}] card '{c.cid}' reaches into the footer band")

        gold_count = sum(1 for c in page.cards if c.band_color.upper() == FOCUS_GOLD)
        if gold_count != 1:
            problems.append(f"[{tag}] focus gold must appear exactly once, found {gold_count}")

        cont_map: dict[str, Container] = {}
        for cont in page.containers:
            snap20(cont.x, f"{cont.cid}.x")
            snap20(cont.y, f"{cont.cid}.y")
            snap20(cont.w, f"{cont.cid}.w")
            snap20(cont.h, f"{cont.cid}.h")
            cont_map[cont.cid] = cont

        card_map: dict[str, Card] = {}
        for c in page.cards:
            snap20(c.x, f"{c.cid}.x")
            snap20(c.y, f"{c.cid}.y")
            snap20(c.w, f"{c.cid}.w")
            snap20(c.h, f"{c.cid}.h")
            if c.w != page.card_w or c.h != page.card_h:
                problems.append(
                    f"[{tag}] card '{c.cid}' size {c.w}x{c.h} differs from the fixed page size "
                    f"{page.card_w}x{page.card_h}"
                )
            if c.cid in card_map:
                problems.append(f"[{tag}] duplicate card id '{c.cid}'")
            if c.group_id not in cont_map:
                problems.append(f"[{tag}] card '{c.cid}' references missing group '{c.group_id}'")
                continue
            grp = cont_map[c.group_id]
            if (
                c.x < grp.x + GROUP_PAD
                or c.x + c.w > grp.x + grp.w - GROUP_PAD
                or c.y < grp.y + HEADER_STRIP_H + GROUP_PAD
                or c.y + c.h > grp.y + grp.h - GROUP_PAD
            ):
                problems.append(
                    f"[{tag}] card '{c.cid}' breaks the {GROUP_PAD}px group padding or the "
                    f"{HEADER_STRIP_H}px title strip in '{grp.cid}'"
                )
            desc_cnt, need_w, need_h = estimate_card_metrics(c)
            if desc_cnt > 3:
                problems.append(f"[{tag}] card '{c.cid}' wraps to {desc_cnt} description lines")
            if need_w > c.w or need_h > c.h:
                problems.append(
                    f"[{tag}] text overflow in '{c.cid}': needs {need_w}x{need_h}, "
                    f"card is {c.w}x{c.h}"
                )
            card_map[c.cid] = c

        cards_list = list(card_map.values())
        for i, a in enumerate(cards_list):
            for b in cards_list[i + 1:]:
                if rects_overlap(a.x, a.y, a.w, a.h, b.x, b.y, b.w, b.h):
                    problems.append(f"[{tag}] cards '{a.cid}' and '{b.cid}' overlap")
                if a.y == b.y:
                    gap = max(b.x - (a.x + a.w), a.x - (b.x + b.w))
                    if gap < H_GUTTER:
                        problems.append(
                            f"[{tag}] horizontal gap between '{a.cid}' and '{b.cid}' is "
                            f"{gap}px, below {H_GUTTER}px"
                        )
                if a.x == b.x:
                    gap = max(b.y - (a.y + a.h), a.y - (b.y + b.h))
                    if gap < V_GUTTER:
                        problems.append(
                            f"[{tag}] vertical gap between '{a.cid}' and '{b.cid}' is "
                            f"{gap}px, below {V_GUTTER}px"
                        )

        title_boxes: list[tuple[str, float, float, float, float]] = []
        for cont in page.containers:
            tw = group_chip_width(cont)
            title_boxes.append((cont.cid, cont.x, cont.y, tw, HEADER_STRIP_H - 6))
        for a in cards_list:
            for gid, tx, ty, tw, th in title_boxes:
                if rects_overlap(a.x, a.y, a.w, a.h, tx, ty, tw, th):
                    problems.append(f"[{tag}] card '{a.cid}' overlaps title strip '{gid}'")

        seen_ports: set[tuple[str, float, float]] = set()
        seen_labels: set[str] = set()
        label_rects: list[tuple[str, float, float, float, float]] = []
        edge_polylines: list[tuple[str, list[tuple[float, float]]]] = []

        for e in page.edges:
            if e.src not in card_map or e.dst not in card_map:
                problems.append(f"[{tag}] edge '{e.eid}' references a missing card")
                continue
            src_port = (e.src, round(e.exit_x, 3), round(e.exit_y, 3))
            dst_port = (e.dst, round(e.entry_x, 3), round(e.entry_y, 3))
            if src_port in seen_ports:
                problems.append(f"[{tag}] duplicate exit port {src_port}")
            if dst_port in seen_ports:
                problems.append(f"[{tag}] duplicate entry port {dst_port}")
            seen_ports.add(src_port)
            seen_ports.add(dst_port)

            pts = edge_points(e, card_map)
            edge_polylines.append((e.eid, pts))

            for seg_i in range(len(pts) - 1):
                for other in cards_list:
                    if other.cid in (e.src, e.dst):
                        continue
                    if segment_hits_rect(
                        pts[seg_i], pts[seg_i + 1], other.x, other.y, other.w, other.h
                    ):
                        problems.append(
                            f"[{tag}] edge '{e.eid}' ({e.src}->{e.dst}) runs through "
                            f"card '{other.cid}'"
                        )
                sc = card_map[e.src]
                dc = card_map[e.dst]
                if seg_i > 0 and segment_hits_rect(
                    pts[seg_i], pts[seg_i + 1], sc.x, sc.y, sc.w, sc.h
                ):
                    problems.append(f"[{tag}] edge '{e.eid}' re-enters its source '{sc.cid}'")
                if seg_i < len(pts) - 2 and segment_hits_rect(
                    pts[seg_i], pts[seg_i + 1], dc.x, dc.y, dc.w, dc.h
                ):
                    problems.append(f"[{tag}] edge '{e.eid}' crosses its target '{dc.cid}'")
                for gid, tx, ty, tw, th in title_boxes:
                    if segment_hits_rect(pts[seg_i], pts[seg_i + 1], tx, ty, tw, th):
                        problems.append(
                            f"[{tag}] edge '{e.eid}' runs over the title text of '{gid}'"
                        )

            if not e.label:
                continue
            if len(e.label) > 24:
                problems.append(
                    f"[{tag}] edge label '{e.label}' ({e.eid}) is {len(e.label)} chars, max 24"
                )
            norm = e.label.strip().lower()
            if norm in banned_labels:
                problems.append(f"[{tag}] edge '{e.eid}' uses the generic label '{e.label}'")
            if norm in seen_labels:
                problems.append(f"[{tag}] duplicate edge label '{e.label}' ({e.eid})")
            seen_labels.add(norm)
            if edge_length(pts) < 140.0 and e.label_pos is None:
                problems.append(
                    f"[{tag}] short edge '{e.eid}' needs an explicit label position"
                )
            geom = compute_label_geometry(e, card_map)
            assert geom is not None
            lx, ly, lw, lh, _, _, _ = geom
            label_cx = lx + lw / 2.0
            label_cy = ly + lh / 2.0
            if lx < 6 or ly < 6 or lx + lw > page.width - 6 or ly + lh > page.height - 6:
                problems.append(
                    f"[{tag}] label '{e.label}' ({e.eid}) is clipped by the page edge"
                )
            if point_polyline_distance(label_cx, label_cy, pts) > 26.0:
                problems.append(f"[{tag}] label '{e.label}' ({e.eid}) drifts off its edge")
            for c in cards_list:
                if rects_overlap(lx, ly, lw, lh, c.x - 2, c.y - 2, c.w + 4, c.h + 4):
                    problems.append(
                        f"[{tag}] label '{e.label}' ({e.eid}) overlaps card '{c.cid}'"
                    )
            for gid, tx, ty, tw, th in title_boxes:
                if rects_overlap(lx, ly, lw, lh, tx, ty, tw, th):
                    problems.append(
                        f"[{tag}] label '{e.label}' ({e.eid}) overlaps title strip '{gid}'"
                    )
            for prev_id, plx, ply, plw, plh in label_rects:
                if rects_overlap(lx, ly, lw, lh, plx - 4, ply - 2, plw + 8, plh + 4):
                    problems.append(
                        f"[{tag}] label '{e.label}' ({e.eid}) collides with label of '{prev_id}'"
                    )
            label_rects.append((e.eid, lx, ly, lw, lh))

        for eid_a, lx, ly, lw, lh in label_rects:
            for eid_b, pts_b in edge_polylines:
                if eid_a == eid_b:
                    continue
                for seg_i in range(len(pts_b) - 1):
                    if segment_hits_rect(
                        pts_b[seg_i], pts_b[seg_i + 1], lx, ly, lw, lh
                    ):
                        problems.append(
                            f"[{tag}] label of '{eid_a}' covers edge '{eid_b}'"
                        )
                        break

        crossings = 0
        for i in range(len(edge_polylines)):
            eid_a, pts_a = edge_polylines[i]
            for j in range(i + 1, len(edge_polylines)):
                eid_b, pts_b = edge_polylines[j]
                for sa in range(len(pts_a) - 1):
                    for sb in range(len(pts_b) - 1):
                        if ortho_segments_cross(
                            pts_a[sa], pts_a[sa + 1], pts_b[sb], pts_b[sb + 1]
                        ):
                            crossings += 1
                            problems.append(
                                f"[{tag}] edges '{eid_a}' and '{eid_b}' cross "
                                f"({crossings} on this page so far)"
                            )
        if crossings > 1:
            problems.append(
                f"[{tag}] page has {crossings} edge crossings, the hard maximum is 1"
            )

        summary = (
            f"{tag:28s} | size={page.width}x{page.height} | "
            f"cards={len(page.cards):2d} ({page.card_w}x{page.card_h}) | "
            f"edges={len(page.edges):2d} | labels={len(label_rects):2d} | crossings={crossings}"
        )
        report_lines.append(summary)
        if not quiet:
            print(summary)

    if problems:
        raise ValueError(
            "Layout check failed with "
            + str(len(problems))
            + " problem(s):\n  "
            + "\n  ".join(problems)
        )
    return report_lines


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


def add_edge(root: ET.Element, edge: Edge, card_map: dict[str, Card]) -> None:
    style = (
        "edgeStyle=orthogonalEdgeStyle;curved=1;rounded=0;orthogonalLoop=1;jettySize=auto;html=1;"
        f"exitX={edge.exit_x};exitY={edge.exit_y};exitDx=0;exitDy=0;"
        f"entryX={edge.entry_x};entryY={edge.entry_y};entryDx=0;entryDy=0;"
        f"strokeColor={edge.stroke};strokeWidth=1.8;endArrow=block;endFill=1;"
        f"fontColor={NEAR_BLACK};fontSize=10;labelBackgroundColor={CANVAS_WHITE};labelPadding=3;"
    )
    cell = ET.SubElement(
        root,
        "mxCell",
        {
            "id": edge.eid,
            "value": html.escape(edge.label) if edge.label else "",
            "style": style,
            "edge": "1",
            "parent": "1",
            "source": edge.src,
            "target": edge.dst,
        },
    )
    geom_attrib = {"relative": "1", "as": "geometry"}
    label_geom = compute_label_geometry(edge, card_map)
    if label_geom is not None:
        _, _, _, _, rel_x, off_x, off_y = label_geom
        geom_attrib["x"] = str(rel_x)
        geom_attrib["y"] = "0"
    geom = ET.SubElement(cell, "mxGeometry", geom_attrib)
    if edge.waypoints:
        arr = ET.SubElement(geom, "Array", {"as": "points"})
        for wx, wy in edge.waypoints:
            ET.SubElement(arr, "mxPoint", {"x": str(wx), "y": str(wy)})
    if label_geom is not None:
        _, _, _, _, _, off_x, off_y = label_geom
        ET.SubElement(
            geom,
            "mxPoint",
            {"x": str(int(round(off_x))), "y": str(int(round(off_y))), "as": "offset"},
        )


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
        card_map = {c.cid: c for c in page.cards}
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
            f'<div style="font-size:18px;font-weight:700;color:{NEAR_BLACK};">{html.escape(page.title)}</div>'
            f'<div style="font-size:11px;color:{NEAR_BLACK};margin-top:4px;">{html.escape(page.subtitle)}</div>'
            f"</div>"
        )
        add_vertex(
            root,
            f"{page.pid}_hdr",
            header_val,
            "text;html=1;strokeColor=none;fillColor=none;align=left;verticalAlign=top;spacing=0;",
            40,
            20,
            760,
            60,
        )

        lx = page.width - 40 - (len(page.legend) * LEGEND_PITCH)
        for idx, item in enumerate(page.legend):
            bx = lx + idx * LEGEND_PITCH
            add_vertex(
                root,
                f"{page.pid}_leg_{idx}",
                html.escape(item.label),
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=18;fillColor={item.color};"
                f"strokeColor={SOFT_BORDER};fontColor={item.text_color};fontStyle=1;fontSize=10;align=center;verticalAlign=middle;",
                bx,
                20,
                LEGEND_BOX_W,
                28,
            )

        for cont in page.containers:
            add_vertex(
                root,
                cont.cid,
                "",
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=4;fillColor={cont.fill};"
                f"strokeColor={cont.stroke};",
                cont.x,
                cont.y,
                cont.w,
                cont.h,
            )
            add_vertex(
                root,
                f"{cont.cid}_hdr",
                html.escape(cont.title),
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=10;fillColor={PURE_WHITE};"
                f"strokeColor={cont.stroke};fontColor={NEAR_BLACK};fontStyle=1;fontSize=11;"
                f"align=left;verticalAlign=middle;spacingLeft=14;pointerEvents=0;",
                0,
                0,
                group_chip_width(cont),
                36,
                parent=cont.cid,
            )

        for card in page.cards:
            add_vertex(
                root,
                card.cid,
                card_html(card),
                f"rounded=1;whiteSpace=wrap;html=1;arcSize=8;fillColor={PURE_WHITE};"
                f"strokeColor={SOFT_BORDER};strokeWidth=1.2;shadow=1;"
                f"align=left;verticalAlign=top;spacingTop=30;spacingLeft=14;spacingRight=12;spacingBottom=8;",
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
            add_edge(root, edge, card_map)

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


def render_page_svg(page: PageSpec) -> str:
    card_map = {c.cid: c for c in page.cards}
    parts: list[str] = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{page.width}" height="{page.height}" '
        f'viewBox="0 0 {page.width} {page.height}">',
        "<defs>",
        '<filter id="cardShadow" x="-4%" y="-4%" width="108%" height="112%">',
        '<feDropShadow dx="0" dy="2" stdDeviation="2.5" flood-color="#0B0F14" flood-opacity="0.10"/>',
        "</filter>",
        "</defs>",
        f'<rect x="0" y="0" width="{page.width}" height="{page.height}" fill="{CANVAS_WHITE}"/>',
        f'<text x="40" y="42" font-family="DejaVu Sans, Arial, sans-serif" font-size="18" '
        f'font-weight="700" fill="{NEAR_BLACK}">{html.escape(page.title)}</text>',
        f'<text x="40" y="62" font-family="DejaVu Sans, Arial, sans-serif" font-size="11" '
        f'fill="{NEAR_BLACK}">{html.escape(page.subtitle)}</text>',
    ]

    lx = page.width - 40 - (len(page.legend) * LEGEND_PITCH)
    for idx, item in enumerate(page.legend):
        bx = lx + idx * LEGEND_PITCH
        parts.append(
            f'<rect x="{bx}" y="20" width="{LEGEND_BOX_W}" height="28" rx="6" fill="{item.color}" '
            f'stroke="{SOFT_BORDER}"/>'
        )
        parts.append(
            f'<text x="{bx + LEGEND_BOX_W // 2}" y="38" text-anchor="middle" font-family="DejaVu Sans, Arial, sans-serif" '
            f'font-size="10" font-weight="700" fill="{item.text_color}">{html.escape(item.label)}</text>'
        )

    for cont in page.containers:
        parts.append(
            f'<rect x="{cont.x}" y="{cont.y}" width="{cont.w}" height="{cont.h}" rx="8" '
            f'fill="{cont.fill}" stroke="{cont.stroke}" stroke-width="1.2"/>'
        )
        parts.append(
            f'<rect x="{cont.x}" y="{cont.y}" width="{group_chip_width(cont)}" height="36" rx="8" '
            f'fill="{PURE_WHITE}" stroke="{cont.stroke}" stroke-width="1.2"/>'
        )
        parts.append(
            f'<text x="{cont.x + 14}" y="{cont.y + 22}" font-family="DejaVu Sans, Arial, sans-serif" '
            f'font-size="11" font-weight="700" fill="{NEAR_BLACK}">{html.escape(cont.title)}</text>'
        )

    for card in page.cards:
        parts.append(
            f'<rect x="{card.x}" y="{card.y}" width="{card.w}" height="{card.h}" rx="8" '
            f'fill="{PURE_WHITE}" stroke="{SOFT_BORDER}" stroke-width="1.2" filter="url(#cardShadow)"/>'
        )
        parts.append(
            f'<rect x="{card.x}" y="{card.y}" width="{card.w}" height="24" rx="6" fill="{card.band_color}"/>'
        )
        parts.append(
            f'<rect x="{card.x}" y="{card.y + 12}" width="{card.w}" height="12" fill="{card.band_color}"/>'
        )
        parts.append(
            f'<circle cx="{card.x + 19}" cy="{card.y + 12}" r="9" fill="{PURE_WHITE}" stroke="{card.band_color}"/>'
        )
        parts.append(
            f'<text x="{card.x + 19}" y="{card.y + 16}" text-anchor="middle" '
            f'font-family="DejaVu Sans, Arial, sans-serif" font-size="10" font-weight="700" '
            f'fill="{NEAR_BLACK}">{card.num}</text>'
        )
        parts.append(
            f'<text x="{card.x + 14}" y="{card.y + 44}" font-family="DejaVu Sans, Arial, sans-serif" '
            f'font-size="11" font-weight="700" fill="{NEAR_BLACK}">{html.escape(card.title)}</text>'
        )
        ty = card.y + 60
        for dline in wrapped_description_lines(card):
            parts.append(
                f'<text x="{card.x + 14}" y="{ty}" font-family="DejaVu Sans, Arial, sans-serif" '
                f'font-size="10" fill="{NEAR_BLACK}">{html.escape(dline)}</text>'
            )
            ty += 14
        if card.meta:
            ty += 4
            for mline in wrapped_meta_lines(card):
                parts.append(
                    f'<text x="{card.x + 14}" y="{ty}" font-family="DejaVu Sans Mono, monospace" '
                    f'font-size="9" fill="{NEAR_BLACK}">{html.escape(mline)}</text>'
                )
                ty += 13

    for edge in page.edges:
        pts = edge_points(edge, card_map)
        r_corner = 10.0
        d_cmds = [f"M {pts[0][0]:.1f} {pts[0][1]:.1f}"]
        for i in range(1, len(pts) - 1):
            p_prev = pts[i - 1]
            p_cur = pts[i]
            p_next = pts[i + 1]
            len1 = math.hypot(p_cur[0] - p_prev[0], p_cur[1] - p_prev[1])
            len2 = math.hypot(p_next[0] - p_cur[0], p_next[1] - p_cur[1])
            rc = min(r_corner, len1 / 2.5, len2 / 2.5)
            if rc > 1.0:
                u1x = (p_cur[0] - p_prev[0]) / len1
                u1y = (p_cur[1] - p_prev[1]) / len1
                u2x = (p_next[0] - p_cur[0]) / len2
                u2y = (p_next[1] - p_cur[1]) / len2
                s1x, s1y = p_cur[0] - u1x * rc, p_cur[1] - u1y * rc
                s2x, s2y = p_cur[0] + u2x * rc, p_cur[1] + u2y * rc
                d_cmds.append(f"L {s1x:.1f} {s1y:.1f}")
                d_cmds.append(f"Q {p_cur[0]:.1f} {p_cur[1]:.1f} {s2x:.1f} {s2y:.1f}")
            else:
                d_cmds.append(f"L {p_cur[0]:.1f} {p_cur[1]:.1f}")
        d_cmds.append(f"L {pts[-1][0]:.1f} {pts[-1][1]:.1f}")
        parts.append(
            f'<path d="{" ".join(d_cmds)}" fill="none" stroke="{edge.stroke}" stroke-width="1.8"/>'
        )
        p_tail = pts[-2]
        p_tip = pts[-1]
        seg_len = math.hypot(p_tip[0] - p_tail[0], p_tip[1] - p_tail[1]) or 1.0
        ux = (p_tip[0] - p_tail[0]) / seg_len
        uy = (p_tip[1] - p_tail[1]) / seg_len
        bx = p_tip[0] - ux * 8.0
        by = p_tip[1] - uy * 8.0
        nx, ny = -uy * 4.2, ux * 4.2
        parts.append(
            f'<polygon points="{p_tip[0]:.1f},{p_tip[1]:.1f} {bx + nx:.1f},{by + ny:.1f} '
            f'{bx - nx:.1f},{by - ny:.1f}" fill="{edge.stroke}"/>'
        )

    for edge in page.edges:
        geom = compute_label_geometry(edge, card_map)
        if geom is None:
            continue
        lx, ly, lw, lh, _, _, _ = geom
        parts.append(
            f'<rect x="{lx:.1f}" y="{ly:.1f}" width="{lw:.1f}" height="{lh:.1f}" rx="4" '
            f'fill="{CANVAS_WHITE}" stroke="{SOFT_BORDER}" stroke-width="0.8"/>'
        )
        parts.append(
            f'<text x="{lx + lw / 2.0:.1f}" y="{ly + 12.5:.1f}" text-anchor="middle" '
            f'font-family="DejaVu Sans, Arial, sans-serif" font-size="10" fill="{NEAR_BLACK}">'
            f"{html.escape(edge.label)}</text>"
        )

    footer_text = (
        f"LogForge-SIEM  |  Sonix Devs  |  {page.name}  |  Local-first Rust SIEM over SQLite WAL"
    )
    parts.append(
        f'<text x="40" y="{page.height - 22}" font-family="DejaVu Sans, Arial, sans-serif" '
        f'font-size="10" fill="{NEAR_BLACK}">{html.escape(footer_text)}</text>'
    )
    parts.append("</svg>")
    return "\n".join(parts) + "\n"


def define_pages() -> list[PageSpec]:
    p1 = PageSpec(
        pid="arch",
        name="1 Architecture",
        svg_name="architecture.svg",
        title="LogForge-SIEM Workspace Architecture",
        subtitle="Thirteen Rust crates with inward dependencies: three front ends call LogforgeService over one SQLite WAL file",
        width=1600,
        height=1200,
        card_w=280,
        card_h=120,
        legend=[
            LegendItem("Front Ends & UI", LAYER_UI),
            LegendItem("Focus: Service", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Intake & Detect", LAYER_PIPELINE),
            LegendItem("SQLite Storage", LAYER_STORAGE),
        ],
        containers=[
            Container("p1_c_ui", "Analyst Front Ends & Custom Design System", 40, 100, 1440, 220, TINT_UI),
            Container("p1_c_svc", "Coordination & Output Crates", 40, 380, 1440, 240, TINT_SERVICE),
            Container("p1_c_pipe", "Ingestion & Detection Crates", 40, 680, 1440, 200, TINT_PIPELINE),
            Container("p1_c_store", "Persistence & Shared Domain Foundation", 40, 940, 1440, 200, TINT_STORAGE),
        ],
        cards=[
            Card("p1_gui", "p1_c_ui", 1, "Desktop GUI (logforge-gui)",
                 ["Renders 14 screens in a winit + softbuffer window with keyboard and mouse input."],
                 60, 180, 280, 120, LAYER_UI, meta=["logforge gui", "GuiApp::render_frame"]),
            Card("p1_tui", "p1_c_ui", 2, "Terminal UI (logforge-tui)",
                 ["Full-screen crossterm interface supporting TrueColor, ANSI-16, and NO_COLOR."],
                 420, 180, 280, 120, LAYER_UI, meta=["logforge tui", "TuiApp"]),
            Card("p1_cli", "p1_c_ui", 3, "Command Line (logforge-cli)",
                 ["Dispatches subcommands with table, JSON, or CSV output and shell completions."],
                 780, 180, 280, 120, LAYER_UI, meta=["execute_cli", "--format table|json|csv"]),
            Card("p1_ui", "p1_c_ui", 4, "Design System (logforge-ui)",
                 ["Zero-toolkit 0RGB Canvas, WCAG 2.2 AA ThemeTokens, NavRailState, and 6 charts."],
                 1140, 180, 280, 120, LAYER_UI, meta=["Canvas", "ThemeTokens", "ui-gallery"]),
            Card("p1_rep", "p1_c_svc", 5, "Case Reports (logforge-report)",
                 ["Formats deterministic case timelines and alert summaries in 4 export formats."],
                 60, 460, 280, 120, LAYER_SERVICE, meta=["Markdown", "HTML", "JSON", "CSV"]),
            Card("p1_svc", "p1_c_svc", 6, "Service Layer (logforge-service)",
                 ["Single application boundary coordinating intake, search, rules, alerts, and cases."],
                 420, 460, 280, 120, FOCUS_GOLD, NEAR_BLACK,
                 meta=["LogforgeService", "ServiceState"]),
            Card("p1_not", "p1_c_svc", 7, "Local Notifier (logforge-notify)",
                 ["Enforces quiet hours, strips secrets from banner text, and manages autostart."],
                 780, 460, 280, 120, LAYER_SERVICE, meta=["sanitize_notification_text"]),
            Card("p1_ing", "p1_c_pipe", 8, "Intake Queue (logforge-ingest)",
                 ["Reads batch files, resumable file tails, directory globs, and loopback sockets."],
                 60, 740, 280, 120, LAYER_PIPELINE, meta=["bounded_intake_queue", "RawIntakeItem"]),
            Card("p1_par", "p1_c_pipe", 9, "Parsers & Redactor (logforge-parse)",
                 ["Runs 7 log parsers, normalizes UTC timestamps, scrubs secrets, and tags assets."],
                 420, 740, 280, 120, LAYER_PIPELINE, meta=["Redactor", "LocalEnricher"]),
            Card("p1_det", "p1_c_pipe", 10, "Correlation Engine (logforge-detect)",
                 ["Evaluates 6 stateful rule kinds with persisted windows and dry-run replay."],
                 780, 740, 280, 120, LAYER_PIPELINE, meta=["CorrelationEngine", "RulePack"]),
            Card("p1_qry", "p1_c_pipe", 11, "Query Compiler (logforge-query)",
                 ["Compiles search syntax into parameterized SQLite queries and rule predicates."],
                 1140, 740, 280, 120, LAYER_PIPELINE, meta=["compile_sql", "matches_event"]),
            Card("p1_sto", "p1_c_store", 12, "SQLite WAL Store (logforge-store)",
                 ["Owns all SQL across 30 tables, FTS5 triggers, retention, backups, and audit_log."],
                 420, 1000, 280, 120, LAYER_STORAGE, meta=["SqliteStore", "0001_initial.sql"]),
            Card("p1_cor", "p1_c_store", 13, "Domain & Errors (logforge-core)",
                 ["Defines NormalizedEvent, Alert, CaseRecord, AppConfig, Clock, and LogforgeError."],
                 1140, 1000, 280, 120, LAYER_STORAGE, meta=["NormalizedEvent", "AppConfig"]),
        ],
        edges=[
            Edge("p1_e1", "p1_ui", "p1_gui", "Canvas & ThemeTokens", 0.75, 0.0, 0.5, 0.0,
                 [(1350, 148), (200, 148)], label_pos=(700, 148)),
            Edge("p1_e2", "p1_ui", "p1_tui", "NAV_ITEMS & palettes", 0.25, 0.0, 0.5, 0.0,
                 [(1210, 162), (560, 162)], label_pos=(1040, 162)),
            Edge("p1_e4", "p1_tui", "p1_svc", "TUI commands", 0.5, 1.0, 0.5, 0.0,
                 label_pos=(560, 420)),
            Edge("p1_e3", "p1_gui", "p1_svc", "GUI mutations & queries", 0.5, 1.0, 0.25, 0.0,
                 [(200, 350), (490, 350)], label_pos=(335, 350)),
            Edge("p1_e5", "p1_cli", "p1_svc", "CLI subcommands", 0.5, 1.0, 0.75, 0.0,
                 [(920, 350), (630, 350)], label_pos=(775, 350)),
            Edge("p1_e6", "p1_svc", "p1_rep", "CaseRecord", 0.0, 0.5, 1.0, 0.5,
                 label_pos=(380, 520)),
            Edge("p1_e7", "p1_svc", "p1_not", "Notification", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(740, 520)),
            Edge("p1_e8", "p1_svc", "p1_ing", "Source & file paths", 0.3, 1.0, 0.5, 0.0,
                 [(504, 660), (340, 660), (340, 740)], label_pos=(422, 660)),
            Edge("p1_e9", "p1_svc", "p1_par", "raw log lines", 0.5, 1.0, 0.5, 0.0,
                 label_pos=(559, 710)),
            Edge("p1_e10", "p1_svc", "p1_det", "NormalizedEvent", 0.8, 1.0, 0.5, 0.0,
                 [(644, 660), (920, 660)], label_pos=(775, 660)),
            Edge("p1_e11", "p1_det", "p1_qry", "rule queries", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(1100, 800)),
            Edge("p1_e12", "p1_svc", "p1_sto", "WAL batch & search", 0.0, 1.0, 0.0, 0.5,
                 [(20, 580), (20, 1060)], label_pos=(20, 830)),
            Edge("p1_e13", "p1_qry", "p1_sto", "CompiledSql + params", 0.25, 1.0, 0.75, 0.0,
                 [(1210, 900), (630, 900)], label_pos=(920, 900)),
            Edge("p1_e14", "p1_sto", "p1_cor", "domain types", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(920, 1060)),
        ],
    )

    p2 = PageSpec(
        pid="flow",
        name="2 How it works",
        svg_name="flow.svg",
        title="How One Demo Log Line Becomes a Verified Alert",
        subtitle="Step-by-step trace of a synthetic [DEMO] SSH brute-force event from demo-linux-ssh to Alert #1",
        width=1600,
        height=980,
        card_w=260,
        card_h=140,
        legend=[
            LegendItem("Intake & Parse", LAYER_PIPELINE),
            LegendItem("SQLite WAL & FTS5", LAYER_STORAGE),
            LegendItem("Focus: Alert #1", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("High Severity", SEV_HIGH),
        ],
        containers=[
            Container("p2_c_top", "Stages 1-4: Intake, Secret Redaction & RFC 5424 Parsing (Demo Data)",
                      40, 100, 1520, 240, TINT_PIPELINE),
            Container("p2_c_mid", "Stages 5-8: Enrichment, Deduplication, Correlation & Alert Raising (Demo Data)",
                      40, 400, 1520, 240, TINT_STORAGE),
            Container("p2_c_bot", "Audit Chain & Quarantine",
                      40, 700, 1520, 220, TINT_AUDIT),
        ],
        cards=[
            Card("p2_s1", "p2_c_top", 1, "Demo Source Line",
                 ["[DEMO] <38>1 2026-06-01T11:27:40Z bastion01 sshd: Failed password for deploy from 198.51.100.214."],
                 60, 180, 260, 140, LAYER_PIPELINE, meta=["demo-linux-ssh", "is_demo = true"]),
            Card("p2_s2", "p2_c_top", 2, "Bounded Queue Item",
                 ["[DEMO] Queues RawIntakeItem (source_id=1, cap=8192) capped at 16384 UTF-8 bytes."],
                 460, 180, 260, 140, LAYER_PIPELINE, meta=["IntakeSender::submit"]),
            Card("p2_s3", "p2_c_top", 3, "Secret Redaction Scan",
                 ["[DEMO] Scrubs Bearer, password=, PEM, and Luhn card patterns before indexing."],
                 860, 180, 260, 140, LAYER_PIPELINE, meta=["Redactor::scrub_text"]),
            Card("p2_s4", "p2_c_top", 4, "RFC 5424 & UTC Parse",
                 ["[DEMO] Normalizes UTC ts, host=bastion01, user=deploy, src_ip, and outcome=failure."],
                 1260, 180, 260, 140, LAYER_PIPELINE, meta=["parse_rfc5424", "timestamp.rs"]),
            Card("p2_s5", "p2_c_mid", 5, "Offline Enrichment",
                 ["[DEMO] Tags fields_json with asset_role=jump_host and watchlist scanner CIDR values."],
                 1260, 480, 260, 140, LAYER_STORAGE, meta=["LocalEnricher", "assets"]),
            Card("p2_s6", "p2_c_mid", 6, "Dedup & FTS5 Insert",
                 ["[DEMO] Computes 60s SHA-256 dedup_hash, inserts events id=85, and syncs events_fts."],
                 860, 480, 260, 140, LAYER_STORAGE, meta=["events", "events_fts"]),
            Card("p2_s7", "p2_c_mid", 7, "Threshold Rule Match",
                 ["[DEMO] 5th SSH failure for src_ip=198.51.100.214 in 120s fires rule and updates rule_state."],
                 460, 480, 260, 140, SEV_HIGH, meta=["SSH Brute Force", "T1110"]),
            Card("p2_s8", "p2_c_mid", 8, "Alert #1 & Notification",
                 ["[DEMO] Inserts Alert #1 (status=new, high), links events [81..85], and queues notification."],
                 60, 480, 260, 140, FOCUS_GOLD, NEAR_BLACK, meta=["alerts", "alert_events"]),
            Card("p2_aud", "p2_c_bot", 9, "SHA-256 Audit Chain",
                 ["Appends row_hash = SHA-256(id|ts|actor|action|summary|prev_hash) to audit_log."],
                 60, 760, 260, 140, LAYER_AUDIT, meta=["audit_log", "audit verify"]),
            Card("p2_err", "p2_c_bot", 10, "Malformed Quarantine",
                 ["Unparsable lines store scrubbed text and parser error reason in malformed_events."],
                 1260, 760, 260, 140, LAYER_AUDIT, meta=["malformed_events", "error_count"]),
        ],
        edges=[
            Edge("p2_e1", "p2_s1", "p2_s2", "syslog line", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(390, 250)),
            Edge("p2_e2", "p2_s2", "p2_s3", "RawIntakeItem", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(790, 250)),
            Edge("p2_e3", "p2_s3", "p2_s4", "scrubbed text", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(1190, 250)),
            Edge("p2_e4", "p2_s4", "p2_s5", "NormalizedEvent", 0.5, 1.0, 0.5, 0.0,
                 label_pos=(1390, 400)),
            Edge("p2_e5", "p2_s5", "p2_s6", "enriched event", 0.0, 0.5, 1.0, 0.5,
                 label_pos=(1190, 550)),
            Edge("p2_e6", "p2_s6", "p2_s7", "event id=85", 0.0, 0.5, 1.0, 0.5,
                 label_pos=(790, 550)),
            Edge("p2_e7", "p2_s7", "p2_s8", "FiredAlert x5", 0.0, 0.5, 1.0, 0.5,
                 label_pos=(390, 550)),
            Edge("p2_e8", "p2_s8", "p2_aud", "audit entry", 0.95, 1.0, 0.5, 0.0,
                 [(307, 690), (390, 690), (390, 760)]),
            Edge("p2_e9", "p2_s4", "p2_err", "parse error", 1.0, 0.75, 1.0, 0.5,
                 [(1560, 285), (1560, 830)], label_pos=(1560, 557)),
        ],
    )

    p3 = PageSpec(
        pid="schema",
        name="3 Data model",
        svg_name="data-model.svg",
        title="SQLite WAL Database Schema (30 Application Tables)",
        subtitle="Single-file database (0001_initial.sql) with foreign keys, FTS5 full-text triggers, and hash-chained audit_log",
        width=1480,
        height=980,
        card_w=320,
        card_h=120,
        legend=[
            LegendItem("Intake & Schema", LAYER_PIPELINE),
            LegendItem("Focus: Events & FTS5", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Alerts & Cases", LAYER_UI),
            LegendItem("Ops & Audit", LAYER_AUDIT),
        ],
        containers=[
            Container("p3_c_in", "Sources & Parsers", 40, 100, 360, 800, TINT_PIPELINE),
            Container("p3_c_ev", "Event Store & Rules", 540, 100, 360, 800, TINT_STORAGE),
            Container("p3_c_ca", "Alerts, Cases & Audit", 1040, 100, 360, 800, TINT_UI),
        ],
        cards=[
            Card("p3_src", "p3_c_in", 1, "Sources & Offsets",
                 ["Tracks configured log inputs, rotation-safe byte offsets, and minute counters."],
                 60, 160, 320, 120, LAYER_PIPELINE, meta=["sources", "source_offsets", "ingest_stats"]),
            Card("p3_par", "p3_c_in", 2, "Parser Catalog & Mappings",
                 ["Stores 7 built-in parser definitions and custom raw-to-schema field mappings."],
                 60, 340, 320, 120, LAYER_PIPELINE, meta=["parsers", "field_mappings"]),
            Card("p3_enr", "p3_c_in", 3, "Offline Enrichment Tables",
                 ["Holds local host criticality, owners, and IP, CIDR, and user watchlists."],
                 60, 520, 320, 120, LAYER_PIPELINE, meta=["assets", "watchlists"]),
            Card("p3_mal", "p3_c_in", 4, "Quarantine & Saved Queries",
                 ["Stores scrubbed unparsable lines with error reasons and saved search queries."],
                 60, 700, 320, 120, LAYER_PIPELINE, meta=["malformed_events", "saved_queries"]),
            Card("p3_evt", "p3_c_ev", 5, "Events & FTS5 Index",
                 ["Normalized events with dedup_hash, duplicate_count, and trigger-synced events_fts."],
                 560, 160, 320, 120, FOCUS_GOLD, NEAR_BLACK, meta=["events", "events_fts"]),
            Card("p3_rul", "p3_c_ev", 7, "Detection Rules & State",
                 ["Stores correlation rules, immutable edit versions, rule_state, and suppressions."],
                 560, 520, 320, 120, LAYER_STORAGE, meta=["rules", "rule_versions", "rule_state"]),
            Card("p3_ret", "p3_c_ev", 6, "Retention & Dashboards",
                 ["Defines per-group age, count, and byte limits plus custom query dashboards."],
                 560, 340, 320, 120, LAYER_STORAGE, meta=["retention_policies", "dashboards"]),
            Card("p3_cfg", "p3_c_ev", 8, "Settings & Entity Colors",
                 ["Stores validated JSON AppConfig and persistent OKLCH entity color assignments."],
                 560, 700, 320, 120, LAYER_STORAGE, meta=["settings", "category_colors"]),
            Card("p3_alt", "p3_c_ca", 9, "Alerts & Linked Events",
                 ["Deduplicated alerts joined many-to-many with triggering events and triage notes."],
                 1060, 160, 320, 120, LAYER_UI, meta=["alerts", "alert_events", "alert_notes"]),
            Card("p3_cas", "p3_c_ca", 10, "Investigation Cases",
                 ["Groups related alerts with status history, analyst notes, and checklist tasks."],
                 1060, 340, 320, 120, LAYER_UI, meta=["cases", "case_alerts", "case_tasks"]),
            Card("p3_not", "p3_c_ca", 11, "Notifications & Rules",
                 ["Queues unread in-app and desktop notifications filtered by severity thresholds."],
                 1060, 520, 320, 120, LAYER_UI, meta=["notifications", "notification_rules"]),
            Card("p3_aud", "p3_c_ca", 12, "Tamper-Evident Audit Log",
                 ["Appends SHA-256 prev_hash and row_hash digests for every state-changing action."],
                 1060, 700, 320, 120, LAYER_AUDIT, meta=["audit_log", "verify_audit"]),
        ],
        edges=[
            Edge("p3_e1", "p3_src", "p3_evt", "events.source_id FK", 1.0, 0.35, 0.0, 0.35,
                 label_pos=(470, 202)),

            Edge("p3_e2", "p3_par", "p3_src", "sources.parser", 0.5, 0.0, 0.5, 1.0,
                 label_pos=(220, 310)),
            Edge("p3_e3", "p3_enr", "p3_evt", "fields_json tags", 1.0, 0.35, 0.0, 0.75,
                 [(450, 562), (450, 250)], label_pos=(450, 410)),
            Edge("p3_e4", "p3_src", "p3_mal", "", 0.0, 0.5, 0.0, 0.5,
                 [(20, 220), (20, 760)]),
            Edge("p3_e5", "p3_evt", "p3_alt", "alert_events join", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(970, 220)),
            Edge("p3_e6", "p3_rul", "p3_alt", "alerts.rule_id FK", 1.0, 0.5, 0.0, 0.7,
                 [(930, 580), (930, 244)]),
            Edge("p3_e7", "p3_ret", "p3_evt", "prunes expired rows", 0.5, 0.0, 0.5, 1.0),
            Edge("p3_e8", "p3_alt", "p3_cas", "case_alerts join", 0.5, 1.0, 0.5, 0.0,
                 label_pos=(1220, 310)),
            Edge("p3_e9", "p3_alt", "p3_not", "alert queued", 1.0, 0.5, 1.0, 0.5,
                 [(1440, 220), (1440, 580)], label_pos=(1440, 490)),
            Edge("p3_e10", "p3_cas", "p3_aud", "hash-chained mutations", 0.0, 0.8, 0.0, 0.5,
                 [(1020, 436), (1020, 760)], label_pos=(1020, 670)),
        ],
    )

    p4 = PageSpec(
        pid="alerts",
        name="4 Alert lifecycle",
        svg_name="alert-states.svg",
        title="Alert Lifecycle, Deduplication, and Case Escalation",
        subtitle="Transitions of AlertStatus in logforge-store from CorrelationEngine firing through closure and case export",
        width=1480,
        height=920,
        card_w=280,
        card_h=120,
        legend=[
            LegendItem("Correlation & Dedup", LAYER_PIPELINE),
            LegendItem("Focus: Status new", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Analyst Triage", LAYER_UI),
            LegendItem("Closed / Exported", LAYER_STORAGE),
        ],
        containers=[
            Container("p4_c_gen", "Rule Firing, Suppression Check & Deduplication",
                      40, 100, 1400, 200, TINT_PIPELINE),
            Container("p4_c_st", "AlertStatus State Machine & Case Timeline Export",
                      40, 360, 1400, 480, TINT_UI),
        ],
        cards=[
            Card("p4_fire", "p4_c_gen", 1, "Rule Match (FiredAlert)",
                 ["CorrelationEngine emits rule_id, group_key, severity, and matching event_ids."],
                 60, 160, 280, 120, LAYER_PIPELINE, meta=["evaluate_event", "rule_state"]),
            Card("p4_sup", "p4_c_gen", 2, "Suppression & Window Gate",
                 ["Checks suppressions table and merges matching open (rule_id, group_key) alerts."],
                 560, 160, 280, 120, LAYER_PIPELINE, meta=["is_suppressed", "raise_or_merge_alert"]),
            Card("p4_mrg", "p4_c_gen", 3, "Merged Into Open Alert",
                 ["Increments hit_count, updates last_seen_at, and links event_ids in alert_events."],
                 1060, 160, 280, 120, LAYER_PIPELINE, meta=["hit_count + 1", "alert_events"]),
            Card("p4_new", "p4_c_st", 4, "Status: new",
                 ["Inserts into alerts with status='new', hit_count=1, and unread notification."],
                 60, 420, 280, 120, FOCUS_GOLD, NEAR_BLACK, meta=["AlertStatus::New"]),
            Card("p4_ack", "p4_c_st", 5, "Status: acknowledged",
                 ["Analyst claims alert via CLI, TUI ('a'), or GUI ('a') and adds assignee or notes."],
                 420, 420, 280, 120, LAYER_UI, meta=["alert ack <id>", "alert assign"]),
            Card("p4_lnk", "p4_c_st", 6, "Status: linked_to_case",
                 ["Attaches alert to CaseRecord in case_alerts; events join the case timeline."],
                 780, 420, 280, 120, LAYER_UI, meta=["alert link-case", "CaseRecord"]),
            Card("p4_cls", "p4_c_st", 7, "Status: closed",
                 ["Records close_reason (resolved, false_positive, duplicate); next hit opens new."],
                 1140, 420, 280, 120, LAYER_STORAGE, meta=["alert close <id>", "--reason"]),
            Card("p4_exp", "p4_c_st", 8, "Case Timeline & Export",
                 ["Renders linked alerts, events, case_notes, and case_tasks to four formats."],
                 1140, 680, 280, 120, LAYER_STORAGE, meta=["case export <id>"]),
        ],
        edges=[
            Edge("p4_e1", "p4_fire", "p4_sup", "FiredAlert candidate", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(450, 220)),
            Edge("p4_e2", "p4_sup", "p4_mrg", "within suppression win", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(950, 220)),
            Edge("p4_e3", "p4_sup", "p4_new", "new (rule_id, group_key)", 0.5, 1.0, 0.5, 0.0,
                 [(700, 330), (380, 330), (380, 400), (200, 400)]),
            Edge("p4_e9", "p4_mrg", "p4_lnk", "case link", 0.3, 1.0, 0.95, 0.0,
                 [(1144, 320), (1144, 400), (1046, 400)]),
            Edge("p4_e4", "p4_new", "p4_ack", "alert ack", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(380, 480)),
            Edge("p4_e5", "p4_ack", "p4_lnk", "link-case", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(740, 480)),
            Edge("p4_e6", "p4_lnk", "p4_cls", "alert close", 1.0, 0.5, 0.0, 0.5,
                 label_pos=(1100, 480)),
            Edge("p4_e7", "p4_new", "p4_cls", "direct close + reason", 0.5, 1.0, 0.5, 1.0,
                 [(200, 570), (1280, 570)], label_pos=(560, 570)),
            Edge("p4_e8", "p4_new", "p4_exp", "timeline items", 0.25, 1.0, 0.75, 0.0,
                 [(130, 610), (1350, 610), (1350, 680)], label_pos=(1350, 630)),
        ],
    )

    p5 = PageSpec(
        pid="rules",
        name="5 Detection rules",
        svg_name="detection-rules.svg",
        title="Stateful Correlation Rule Engine (logforge-detect)",
        subtitle="Six correlation evaluators over NormalizedEvent streams with SQLite window persistence across restarts",
        width=1480,
        height=1080,
        card_w=340,
        card_h=120,
        legend=[
            LegendItem("Focus: Engine Core", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Six Rule Evaluators", LAYER_PIPELINE),
            LegendItem("SQLite Persistence", LAYER_STORAGE),
            LegendItem("Alert Output", SEV_CRITICAL),
        ],
        containers=[
            Container("p5_c_in", "Rule Packs & Evaluation", 40, 100, 1400, 240, TINT_SERVICE),
            Container("p5_c_k", "Six RuleKind Evaluators", 40, 380, 1400, 380, TINT_PIPELINE),
            Container("p5_c_out", "Checkpointing & Dispatch", 40, 800, 1400, 200, TINT_STORAGE),
        ],
        cards=[
            Card("p5_pack", "p5_c_in", 1, "Starter & Custom RulePacks",
                 ["8 bundled ATT&CK rules plus JSON pack validate, diff, import, and version history."],
                 80, 180, 340, 120, LAYER_SERVICE, meta=["starter rule pack", "rule import"]),
            Card("p5_eng", "p5_c_in", 2, "CorrelationEngine",
                 ["Compiles rule queries via logforge-query and evaluates events in timestamp order."],
                 500, 180, 340, 120, FOCUS_GOLD, NEAR_BLACK,
                 meta=["evaluate_event", "check_absences"]),
            Card("p5_dry", "p5_c_in", 3, "Historical Dry-Run Tester",
                 ["Replays stored events against a candidate rule without mutating alerts or state."],
                 960, 180, 340, 120, LAYER_SERVICE, meta=["dry_run_rule", "rule test <id>"]),
            Card("p5_k1", "p5_c_k", 4, "1. Threshold",
                 ["Fires at >= threshold matches per group_key in window_seconds with cooldown."],
                 80, 440, 340, 120, LAYER_PIPELINE, meta=["threshold", "window_seconds"]),
            Card("p5_k2", "p5_c_k", 5, "2. Ordered Sequence",
                 ["Advances per-key progress across 2+ ordered step queries within window_seconds."],
                 500, 440, 340, 120, LAYER_PIPELINE, meta=["steps: Vec<String>", "group_key"]),
            Card("p5_k3", "p5_c_k", 6, "3. Rate Change",
                 ["Fires when short_window_rate >= factor * baseline_window_rate and >= min_events."],
                 960, 440, 340, 120, LAYER_PIPELINE,
                 meta=["factor", "short_window_seconds"]),
            Card("p5_k4", "p5_c_k", 7, "4. First Seen",
                 ["Records observed value_field per scope_field and fires on unseen post-baseline value."],
                 80, 620, 340, 120, LAYER_PIPELINE, meta=["value_field", "scope_field"]),
            Card("p5_k5", "p5_c_k", 8, "5. Absence (Heartbeat)",
                 ["Tracks last timestamp per group_key and fires when silence > max_silence_seconds."],
                 500, 620, 340, 120, LAYER_PIPELINE, meta=["max_silence_seconds"]),
            Card("p5_k6", "p5_c_k", 9, "6. Distinct Count",
                 ["Fires when one group_key touches >= threshold distinct values in window_seconds."],
                 960, 620, 340, 120, LAYER_PIPELINE, meta=["distinct_field", "threshold"]),
            Card("p5_st", "p5_c_out", 10, "SQLite Window Persistence",
                 ["Saves open buckets, sequence progress, and seen sets to rule_state.json."],
                 80, 860, 340, 120, LAYER_STORAGE, meta=["PersistedRuleState", "rule_state"]),
            Card("p5_al", "p5_c_out", 11, "FiredAlert Dispatch",
                 ["Sends rule_id, severity, group_key, and matched event_ids to raise_or_merge_alert."],
                 960, 860, 340, 120, SEV_CRITICAL, meta=["FiredAlert", "alerts"]),
        ],
        edges=[
            Edge("p5_e1", "p5_pack", "p5_eng", "validated rules", 0.5, 0.0, 0.3, 0.0,
                 [(250, 150), (602, 150)]),
            Edge("p5_e2", "p5_eng", "p5_dry", "isolated replay", 0.9, 0.0, 0.3, 0.0,
                 [(806, 160), (1062, 160)]),
            Edge("p5_e3", "p5_eng", "p5_k1", "threshold eval", 0.1, 1.0, 0.0, 0.5,
                 [(534, 340), (20, 340), (20, 500), (80, 500)]),
            Edge("p5_e4", "p5_eng", "p5_k2", "sequence eval", 0.45, 1.0, 0.5, 0.0,
                 [(653, 340), (670, 340), (670, 440)]),
            Edge("p5_e5", "p5_eng", "p5_k3", "rate_change eval", 0.8, 1.0, 0.5, 0.0,
                 [(772, 330), (1130, 330), (1130, 440)]),
            Edge("p5_e6", "p5_eng", "p5_k4", "first_seen eval", 0.2, 1.0, 1.0, 0.5,
                 [(568, 360), (460, 360), (460, 680), (420, 680)]),
            Edge("p5_e9", "p5_k4", "p5_st", "export_states JSON", 0.5, 1.0, 0.5, 0.0,
                 [(250, 840), (250, 860)]),
            Edge("p5_e10", "p5_k5", "p5_al", "FiredAlert matches", 0.5, 1.0, 0.5, 0.0,
                 [(670, 800), (1130, 800), (1130, 860)]),
            Edge("p5_e11", "p5_k6", "p5_al", "distinct matches", 1.0, 0.5, 1.0, 0.35,
                 [(1440, 680), (1440, 902), (1300, 902)]),
        ],
    )

    p6 = PageSpec(
        pid="frontends",
        name="6 Front ends",
        svg_name="front-ends.svg",
        title="Three Synchronized Front Ends Over One Service Layer",
        subtitle="Capability parity across Desktop GUI, Terminal UI, and CLI sharing NAV_ITEMS, themes, and SQLite WAL",
        width=1360,
        height=960,
        card_w=340,
        card_h=140,
        legend=[
            LegendItem("Three Front Ends", LAYER_UI),
            LegendItem("Focus: Design System", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Shared Service", LAYER_SERVICE),
            LegendItem("SQLite WAL Sync", LAYER_STORAGE),
        ],
        containers=[
            Container("p6_c_fe", "Analyst Interfaces (CLI, TUI, GUI)", 40, 100, 1280, 220, TINT_UI),
            Container("p6_c_ui", "Shared Design System & Screens", 40, 380, 1280, 220, TINT_SERVICE),
            Container("p6_c_be", "Service Façade & SQLite WAL", 40, 660, 1280, 220, TINT_STORAGE),
        ],
        cards=[
            Card("p6_gui", "p6_c_fe", 1, "Desktop GUI (logforge gui)",
                 ["Custom pixel buffer via winit + softbuffer with file drop, pivots, and Ctrl+K palette."],
                 80, 160, 340, 140, LAYER_UI, meta=["GuiApp", "screens_intake.rs"]),
            Card("p6_tui", "p6_c_fe", 2, "Terminal UI (logforge tui)",
                 ["Full-screen crossterm interface with '/', 't', Ctrl+K, 'a'/'c' triage, and --monochrome."],
                 500, 160, 340, 140, LAYER_UI, meta=["TuiApp", "TrueColor / ANSI-16"]),
            Card("p6_cli", "p6_c_fe", 3, "Scriptable CLI (logforge <cmd>)",
                 ["Non-interactive subcommands with exit codes 0-6, table/json/csv, and completions."],
                 920, 160, 340, 140, LAYER_UI, meta=["execute_cli", "output.rs"]),
            Card("p6_ds", "p6_c_ui", 4, "UI Primitives (logforge-ui)",
                 ["ThemeTokens (Light, Dark, High Contrast + 5 palettes), DataTableState, and 6 charts."],
                 80, 440, 340, 140, FOCUS_GOLD, NEAR_BLACK,
                 meta=["Canvas", "NavRailState", "SeverityPalette"]),
            Card("p6_nav", "p6_c_ui", 5, "14 Shared Screens (NAV_ITEMS)",
                 ["Overview, Search, Saved Queries, Sources, Schema, Detections, Alerts, Cases, and Ops."],
                 920, 440, 340, 140, LAYER_SERVICE, meta=["NAV_ITEMS", "Alt+1..Alt+0"]),
            Card("p6_svc", "p6_c_be", 6, "LogforgeService Façade",
                 ["Exposes typed operations to GUI, TUI, and CLI and logs actor in audit_log."],
                 500, 720, 340, 140, LAYER_SERVICE, meta=["LogforgeService", "intake / detections"]),
            Card("p6_wal", "p6_c_be", 7, "Shared SQLite WAL File",
                 ["Concurrent WAL readers and serialized writer so changes appear across UIs < 2s."],
                 920, 720, 340, 140, LAYER_STORAGE, meta=["logforge.db", "PRAGMA journal_mode = WAL"]),
        ],
        edges=[
            Edge("p6_e1", "p6_ds", "p6_gui", "Canvas & widgets", 0.75, 0.0, 0.75, 1.0),
            Edge("p6_e2", "p6_ds", "p6_tui", "themes & palettes", 0.95, 0.0, 0.15, 1.0,
                 [(403, 350), (551, 350)]),
            Edge("p6_e3", "p6_nav", "p6_tui", "NAV_ITEMS routes", 0.1, 0.0, 0.85, 1.0,
                 [(954, 350), (789, 350)]),
            Edge("p6_e4", "p6_nav", "p6_cli", "capability parity", 0.5, 0.0, 0.5, 1.0),
            Edge("p6_e5", "p6_gui", "p6_svc", "GUI service calls", 0.0, 0.5, 0.0, 0.5,
                 [(20, 230), (20, 790)], label_pos=(250, 790)),
            Edge("p6_e6", "p6_tui", "p6_svc", "TUI service calls", 0.75, 1.0, 0.75, 0.0),
            Edge("p6_e7", "p6_cli", "p6_svc", "CLI service calls", 1.0, 0.5, 0.95, 0.0,
                 [(1300, 230), (1300, 700), (823, 700)]),
            Edge("p6_e8", "p6_svc", "p6_wal", "", 1.0, 0.5, 0.0, 0.5),
        ],
    )

    p7 = PageSpec(
        pid="ingest",
        name="7 Ingestion and backpressure",
        svg_name="ingestion.svg",
        title="Queue and Backpressure Policies",
        subtitle="Memory-bounded log acquisition in logforge-ingest with rotation-safe offsets and loopback-only sockets",
        width=1320,
        height=920,
        card_w=300,
        card_h=140,
        legend=[
            LegendItem("File & Loopback Inputs", LAYER_PIPELINE),
            LegendItem("Focus: Bounded Queue", FOCUS_GOLD, NEAR_BLACK),
            LegendItem("Drop Accounting", SEV_MEDIUM),
            LegendItem("Transactional Writer", LAYER_STORAGE),
        ],
        containers=[
            Container("p7_c_src", "Producers (Opt-In)", 40, 100, 340, 700, TINT_PIPELINE),
            Container("p7_c_q", "Queue & Policies", 420, 100, 340, 700, TINT_UI),
            Container("p7_c_con", "Writer & Health", 800, 100, 340, 700, TINT_STORAGE),
        ],
        cards=[
            Card("p7_fb", "p7_c_src", 1, "Batch File & Drag-and-Drop",
                 ["Streams log files line-by-line with UTF-8 recovery and 16 KB line truncation."],
                 60, 160, 300, 140, LAYER_PIPELINE, meta=["file batch", "ingest file <path>"]),
            Card("p7_ft", "p7_c_src", 2, "Resumable Tail & Dir Glob",
                 ["Tracks (source_id, file_key) byte offsets and resets to 0 on log rotation."],
                 60, 380, 300, 140, LAYER_PIPELINE, meta=["file_tail", "directory_watch"]),
            Card("p7_net", "p7_c_src", 3, "Opt-In Loopback Listeners",
                 ["TCP/UDP syslog (5514) and HTTP JSONL (8514); non-loopback IPs are rejected."],
                 60, 600, 300, 140, LAYER_PIPELINE,
                 meta=["validate_loopback_bind", "127.0.0.1 / ::1"]),
            Card("p7_q", "p7_c_q", 4, "Bounded Intake Queue",
                 ["Fixed-capacity sync_channel (default 8192, max 1,000,000) of RawIntakeItem."],
                 440, 160, 300, 140, FOCUS_GOLD, NEAR_BLACK,
                 meta=["bounded_intake_queue", "queue depth"]),
            Card("p7_blk", "p7_c_q", 5, "Policy A: block_reader",
                 ["Default policy: SyncSender sends back-pressure to the reader when full."],
                 440, 380, 300, 140, LAYER_SERVICE, meta=["DropPolicy::BlockReader", "zero line drop"]),
            Card("p7_drp", "p7_c_q", 6, "Policy B: drop_newest",
                 ["try_send drops excess lines when full and increments per-source drop counters."],
                 440, 600, 300, 140, SEV_MEDIUM,
                 meta=["DropPolicy::DropNewest", "TrySendError::Full"]),
            Card("p7_bat", "p7_c_con", 7, "Single-Pass Batch Writer",
                 ["Drains max_batch items, parses, redacts, enriches, then commits one WAL batch."],
                 820, 160, 300, 140, LAYER_STORAGE, meta=["drain_batch", "insert batch"]),
            Card("p7_off", "p7_c_con", 8, "Saved Byte Offsets",
                 ["Writes updated byte position to source_offsets after the WAL batch commits."],
                 820, 380, 300, 140, LAYER_STORAGE,
                 meta=["save_source_offset", "source_offsets"]),
            Card("p7_st", "p7_c_con", 9, "Ingest Stats & Health",
                 ["Updates accepted, duplicate, malformed, and dropped counters per 60s bucket."],
                 820, 600, 300, 140, LAYER_STORAGE, meta=["ingest_stats", "dropped_count"]),
        ],
        edges=[
            Edge("p7_e1", "p7_fb", "p7_q", "batch lines", 1.0, 0.3, 0.0, 0.3),
            Edge("p7_e2", "p7_ft", "p7_q", "tailed lines", 1.0, 0.3, 0.0, 0.6,
                 [(360, 422), (380, 422), (380, 244)]),
            Edge("p7_e3", "p7_net", "p7_q", "loopback lines", 1.0, 0.3, 0.0, 0.85,
                 [(360, 642), (400, 642), (400, 279)]),
            Edge("p7_e4", "p7_q", "p7_blk", "queue full (default)", 0.5, 1.0, 0.5, 0.0),
            Edge("p7_e5", "p7_q", "p7_drp", "queue full (drop)", 1.0, 0.8, 1.0, 0.65,
                 [(760, 272), (760, 691)]),
            Edge("p7_e6", "p7_q", "p7_bat", "drain_batch", 1.0, 0.5, 0.0, 0.5),
            Edge("p7_e7", "p7_bat", "p7_off", "committed offset", 0.5, 1.0, 0.5, 0.0),
            Edge("p7_e8", "p7_bat", "p7_st", "batch counters", 0.8, 1.0, 1.0, 0.3,
                 [(1060, 330), (1140, 330), (1140, 642)]),
            Edge("p7_e9", "p7_drp", "p7_st", "dropped_by_source", 0.5, 1.0, 0.5, 1.0,
                 [(590, 760), (970, 760)]),
            Edge("p7_e10", "p7_off", "p7_ft", "saved resume offset", 1.0, 0.5, 0.0, 0.5,
                 [(1140, 450), (1190, 450), (1190, 850), (20, 850), (20, 450)]),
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


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check-only", action="store_true")
    parser.add_argument("--export-svg-dir", type=Path, default=None)
    args = parser.parse_args()

    pages = define_pages()
    validate_pages(pages)
    tree = build_mxfile(pages)
    out_path = Path(__file__).resolve().parent / "logforge-siem.drawio"
    xml_str = ET.tostring(tree.getroot(), encoding="unicode")
    full_xml = '<?xml version="1.0" encoding="UTF-8"?>\n' + xml_str + "\n"
    verify_xml_roundtrip(full_xml.encode("utf-8"), pages)

    if args.check_only:
        if not out_path.exists():
            raise SystemExit(f"Missing {out_path}; run python3 docs/diagrams/generate.py")
        existing = out_path.read_text(encoding="utf-8")
        if existing != full_xml:
            raise SystemExit(f"{out_path} is out of date; regenerate with docs/diagrams/generate.py")
        print(f"Verified {out_path} ({len(pages)} pages)")
    else:
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(full_xml, encoding="utf-8")
        print(f"Wrote {out_path} ({len(pages)} pages)")

    rendered = {page.svg_name: render_page_svg(page) for page in pages}

    if args.export_svg_dir is not None:
        args.export_svg_dir.mkdir(parents=True, exist_ok=True)
        for name, svg in rendered.items():
            (args.export_svg_dir / name).write_text(svg, encoding="utf-8")
        print(f"Exported {len(pages)} SVG files to {args.export_svg_dir}")
        return 0

    svg_dir = out_path.parent.parent / "images"
    if args.check_only:
        problems = []
        for name, svg in rendered.items():
            svg_file = svg_dir / name
            if not svg_file.exists():
                problems.append(f"missing {svg_file}")
            elif svg_file.read_text(encoding="utf-8") != svg:
                problems.append(f"stale {svg_file}")
        if problems:
            raise SystemExit(
                "rendered diagrams are out of date:\n  "
                + "\n  ".join(problems)
                + "\nregenerate with python3 docs/diagrams/generate.py"
            )
        print(f"Verified {len(pages)} SVG files in {svg_dir}")
        return 0

    svg_dir.mkdir(parents=True, exist_ok=True)
    for name, svg in rendered.items():
        (svg_dir / name).write_text(svg, encoding="utf-8")
    print(f"Wrote {len(pages)} SVG files to {svg_dir}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
