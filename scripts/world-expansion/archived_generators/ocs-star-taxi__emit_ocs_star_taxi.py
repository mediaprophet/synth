# Emit denser OCS Star Taxi CAD (SPACE-01). Metres, +Z forward, +Y up, +X right.
# Stainless egg hull, thin wraparound canopy, conformal side glass, heat-tile belly, cabin, wheels.
import math
from pathlib import Path

OUT = Path(__file__).with_name("ocs-star-taxi.vibe")

HULL_SPARSE = [
    # z, rx, y_center, ry
    (2.08, 0.18, 0.72, 0.26),
    (1.78, 0.38, 0.74, 0.40),
    (1.42, 0.62, 0.76, 0.50),
    (1.08, 0.82, 0.78, 0.56),
    (0.68, 0.92, 0.80, 0.60),
    (0.22, 0.96, 0.80, 0.62),
    (-0.22, 0.94, 0.78, 0.60),
    (-0.68, 0.88, 0.76, 0.56),
    (-1.12, 0.74, 0.74, 0.50),
    (-1.52, 0.54, 0.70, 0.42),
    (-1.86, 0.34, 0.66, 0.32),
    (-2.10, 0.18, 0.64, 0.24),
]


def _lerp_hull(z: float) -> tuple[float, float, float, float]:
    if z >= HULL_SPARSE[0][0]:
        return HULL_SPARSE[0]
    if z <= HULL_SPARSE[-1][0]:
        return HULL_SPARSE[-1]
    for a, b in zip(HULL_SPARSE, HULL_SPARSE[1:]):
        if b[0] <= z <= a[0]:
            span = a[0] - b[0]
            t = 0.0 if span < 1e-9 else (a[0] - z) / span
            return (
                z,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
                a[3] + (b[3] - a[3]) * t,
            )
    return HULL_SPARSE[5]


HULL = [_lerp_hull(HULL_SPARSE[0][0] + (HULL_SPARSE[-1][0] - HULL_SPARSE[0][0]) * i / 23.0) for i in range(24)]
ELLIPSE_N = 36


def fmt(n: float) -> str:
    v = 0.0 if abs(n) < 5e-5 else n
    return f"{v:.4f}"


def pt(x: float, y: float, z: float) -> str:
    return f"[{fmt(x)},{fmt(y)},{fmt(z)}]"


def ring(pts: list[str]) -> str:
    return "[" + ",".join(pts) + "]"


def hull_at(z: float) -> tuple[float, float, float, float]:
    return _lerp_hull(z)


def ellipse_xy(rx: float, cy: float, ry: float, z: float, n: int = ELLIPSE_N) -> str:
    pts = []
    for i in range(n):
        th = -math.pi / 2.0 + i * 2.0 * math.pi / n
        pts.append(pt(rx * math.cos(th), cy + ry * math.sin(th), z))
    return ring(pts)


def rounded_box_ring(x0: float, x1: float, y: float, z0: float, z1: float, cr: float) -> str:
    xl, xr = min(x0, x1), max(x0, x1)
    zb, zf = min(z0, z1), max(z0, z1)
    c = min(cr, (xr - xl) * 0.35, (zf - zb) * 0.35)
    return ring(
        [
            pt(xl + c, y, zb),
            pt(xr - c, y, zb),
            pt(xr, y, zb + c),
            pt(xr, y, zf - c),
            pt(xr - c, y, zf),
            pt(xl + c, y, zf),
            pt(xl, y, zf - c),
            pt(xl, y, zb + c),
        ]
    )


def circle_yz(x: float, hy: float, hz: float, r: float, n: int = 16, flip_z: bool = False) -> str:
    pts = []
    for i in range(n):
        th = i * 2.0 * math.pi / n
        y = hy + r * math.cos(th)
        z = hz + r * math.sin(th) * (-1.0 if flip_z else 1.0)
        pts.append(pt(x, y, z))
    return ring(pts)


def clamp(v: float, lo: float, hi: float) -> float:
    return max(lo, min(hi, v))


def upper_shell_ring(rx: float, cy: float, ry: float, z: float, y_sill: float, t: float, n_arc: int) -> str:
    s = clamp((y_sill - cy) / max(ry, 1e-4), -0.92, 0.92)
    th_sill = math.asin(s)
    th_left = math.pi - th_sill
    th_right = th_sill
    rx_i = max(rx - t, 0.04)
    ry_i = max(ry - t, 0.04)
    pts: list[str] = []
    for i in range(n_arc):
        th = th_left + (th_right - th_left) * i / (n_arc - 1)
        pts.append(pt(rx * math.cos(th), cy + ry * math.sin(th), z))
    for i in range(n_arc):
        th = th_right + (th_left - th_right) * i / (n_arc - 1)
        pts.append(pt(rx_i * math.cos(th), cy + ry_i * math.sin(th), z))
    return ring(pts)


def lower_shell_ring(rx: float, cy: float, ry: float, z: float, y_sill: float, t: float, n_arc: int) -> str:
    s = clamp((y_sill - cy) / max(ry, 1e-4), -0.92, 0.92)
    th_sill = math.asin(s)
    th_start = math.pi - th_sill
    th_end = 2.0 * math.pi + th_sill
    rx_i = max(rx - t, 0.04)
    ry_i = max(ry - t, 0.04)
    pts: list[str] = []
    for i in range(n_arc):
        th = th_start + (th_end - th_start) * i / (n_arc - 1)
        pts.append(pt(rx * math.cos(th), cy + ry * math.sin(th), z))
    for i in range(n_arc):
        th = th_end + (th_start - th_end) * i / (n_arc - 1)
        pts.append(pt(rx_i * math.cos(th), cy + ry_i * math.sin(th), z))
    return ring(pts)


def side_glass_ring(rx: float, cy: float, ry: float, z: float, side: float, y0: float, y1: float, t: float, n: int) -> str:
    proud = 0.012
    outer: list[str] = []
    inner: list[str] = []
    for i in range(n):
        y = y0 + (y1 - y0) * i / (n - 1)
        s = clamp((y - cy) / max(ry, 1e-4), -0.96, 0.96)
        x = side * rx * math.sqrt(max(0.0, 1.0 - s * s))
        xo = x + side * proud
        xi = xo - side * t
        outer.append(pt(xo, y, z))
        inner.append(pt(xi, y, z))
    return ring(outer + list(reversed(inner)))


def loft(name: str, sections: list[str], interpolation: str, samples: int | None = None) -> str:
    counts = {sec.count("[") - 1 for sec in sections}
    if len(counts) != 1:
        raise SystemExit(f"{name} loft rings differ in point count: {counts}")
    body = ",".join(sections)
    extra = f',interpolation:"{interpolation}"'
    if samples is not None:
        extra += f",samples:{samples}"
    extra += ",caps:true"
    return f'let {name} = capability.invoke("hypermedia.manifold.loft", {{sections:[{body}]{extra}}});'


lines: list[str] = []
lines.append("// Webizen OCS Star Taxi — densified SPACE-01 CAD toward camp-parked and cockpit stills.")
lines.append("// Stainless egg hull, thin wraparound canopy, conformal side glass, heat-tile belly, two-seat cabin, Grok HUD.")
lines.append("// +Z forward, +Y up, +X right. DID did:q42:design:ocs_star_taxi. Metres.")
lines.append('requires [capability("capability.invoke")];')
lines.append("")

lines.append("// Stainless egg hull: 24 cubic stations, 36-point ellipses, Catmull-Clark once.")
lines.append(
    loft(
        "m_hull_body_raw",
        [ellipse_xy(rx, cy, ry, z, ELLIPSE_N) for z, rx, cy, ry in HULL],
        "cubic",
        8,
    )
)
lines.append(
    'let m_hull_body = capability.invoke("hypermedia.manifold.subdivide_catmull_clark", {mesh:m_hull_body_raw,levels:1,crease:0.12});'
)
lines.append("")

# Dark ceramic heat-tile belly as a lower shell following the hull.
heat_zs = [1.55, 1.05, 0.45, -0.15, -0.75, -1.30, -1.75, -2.00]
lines.append("// Dark ceramic heat-tile belly (lower hull wrap).")
lines.append(
    loft(
        "m_heat_shield",
        [
            lower_shell_ring(
                hull_at(z)[1] * 0.98,
                hull_at(z)[2],
                hull_at(z)[3] * 1.02,
                z,
                hull_at(z)[2] - 0.08,
                0.045,
                16,
            )
            for z in heat_zs
        ],
        "cubic",
        5,
    )
)
lines.append("")

# Tile plates following belly curvature (grout-readable, 4 x 5 with hex offset).
tile_zs = [1.15, 0.45, -0.25, -0.95]
tile_xs = [-0.56, -0.28, 0.00, 0.28, 0.56]
tile_i = 0
for row, tz in enumerate(tile_zs):
    x_shift = 0.10 if row % 2 else 0.0
    _, rx, cy, ry = hull_at(tz)
    for tx0 in tile_xs:
        tx = tx0 + x_shift
        if abs(tx) > rx * 0.78:
            continue
        s = clamp(abs(tx) / max(rx, 1e-4), 0.0, 0.92)
        yb = cy - ry * math.sqrt(max(0.0, 1.0 - s * s))
        name = f"m_heat_tile_{tile_i}"
        lines.append(
            loft(
                name,
                [
                    rounded_box_ring(tx - 0.12, tx + 0.12, yb - 0.012, tz - 0.22, tz + 0.22, 0.035),
                    rounded_box_ring(tx - 0.12, tx + 0.12, yb + 0.018, tz - 0.22, tz + 0.22, 0.035),
                ],
                "linear",
            )
        )
        tile_i += 1
n_tiles = tile_i
lines.append("")

# Wraparound canopy: thin upper shell on the hull, not a second egg.
canopy_zs = [1.68, 1.28, 0.82, 0.32, -0.12, -0.48, -0.78]
Y_SILL = 0.90
lines.append("// Wraparound dark canopy matching parked still (thin upper shell).")
lines.append(
    loft(
        "m_canopy_glass",
        [
            upper_shell_ring(
                hull_at(z)[1] * 0.97,
                hull_at(z)[2],
                hull_at(z)[3] + 0.03,
                z,
                Y_SILL,
                0.028,
                16,
            )
            for z in canopy_zs
        ],
        "cubic",
        5,
    )
)
lines.append("")

# Stainless canopy sill / beltline following hull at the glass cut.
lines.append(
    loft(
        "m_beltline",
        [
            ellipse_xy(hull_at(z)[1] * 1.01, Y_SILL, 0.035, z, 24)
            for z in [1.20, 0.20, -0.70, -1.40]
        ],
        "cubic",
        4,
    )
)

# Inner HUD glass on the windshield.
lines.append(
    loft(
        "m_hud_glass",
        [
            upper_shell_ring(
                hull_at(z)[1] * 0.72,
                hull_at(z)[2] + 0.08,
                hull_at(z)[3] * 0.55,
                z,
                1.00,
                0.016,
                10,
            )
            for z in [1.22, 1.02, 0.82]
        ],
        "cubic",
        3,
    )
)

# Headlight strip: thin nose band, not a cube.
hz = 2.05
_, hrx, hcy, hry = hull_at(hz)
lines.append(
    loft(
        "m_headlight_strip",
        [
            rounded_box_ring(-0.16, 0.16, 0.66, 2.04, 2.085, 0.012),
            rounded_box_ring(-0.16, 0.16, 0.72, 2.04, 2.085, 0.012),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_rear_lamp",
        [
            rounded_box_ring(-0.12, 0.12, 0.62, -2.08, -2.04, 0.01),
            rounded_box_ring(-0.12, 0.12, 0.68, -2.08, -2.04, 0.01),
        ],
        "linear",
    )
)

# Conformal side glass (two per side) following hull x(y).
def emit_side_glass(name: str, side: float, z0: float, z1: float, y0: float, y1: float) -> None:
    zm = 0.5 * (z0 + z1)
    lines.append(
        loft(
            name,
            [
                side_glass_ring(*hull_at(z0)[1:], z0, side, y0, y1, 0.018, 8),
                side_glass_ring(*hull_at(zm)[1:], zm, side, y0, y1, 0.018, 8),
                side_glass_ring(*hull_at(z1)[1:], z1, side, y0, y1, 0.018, 8),
            ],
            "cubic",
            3,
        )
    )


emit_side_glass("m_side_glass_fl", -1.0, 0.02, 0.52, 0.92, 1.26)
emit_side_glass("m_side_glass_rl", -1.0, -1.02, -0.38, 0.92, 1.22)
emit_side_glass("m_side_glass_fr", 1.0, 0.02, 0.52, 0.92, 1.26)
emit_side_glass("m_side_glass_rr", 1.0, -1.02, -0.38, 0.92, 1.22)

# Door handles
lines.append(
    loft(
        "m_handle_left",
        [
            rounded_box_ring(-0.99, -0.92, 0.70, 0.02, 0.16, 0.008),
            rounded_box_ring(-0.99, -0.92, 0.76, 0.02, 0.16, 0.008),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_handle_right",
        [
            rounded_box_ring(0.92, 0.99, 0.70, 0.02, 0.16, 0.008),
            rounded_box_ring(0.92, 0.99, 0.76, 0.02, 0.16, 0.008),
        ],
        "linear",
    )
)

# --- Cabin interior (cockpit still: two buckets, console, dash, HUD) ---
lines.append("")
lines.append("// Cabin: floor, two bucket seats, console, dash, HUD screen, yoke.")
lines.append(
    loft(
        "m_cabin_floor",
        [
            rounded_box_ring(-0.62, 0.62, 0.40, -0.70, 0.55, 0.06),
            rounded_box_ring(-0.62, 0.62, 0.44, -0.70, 0.55, 0.06),
        ],
        "linear",
    )
)


def seat_set(prefix: str, x0: float, x1: float) -> None:
    lines.append(
        loft(
            f"{prefix}_cushion",
            [
                rounded_box_ring(x0, x1, 0.44, -0.48, 0.22, 0.05),
                rounded_box_ring(x0 + 0.02, x1 - 0.02, 0.56, -0.46, 0.20, 0.05),
            ],
            "linear",
        )
    )
    lines.append(
        loft(
            f"{prefix}_back",
            [
                rounded_box_ring(x0 + 0.02, x1 - 0.02, 0.54, -0.58, -0.40, 0.04),
                rounded_box_ring(x0 + 0.04, x1 - 0.04, 1.04, -0.64, -0.46, 0.04),
            ],
            "linear",
        )
    )
    lines.append(
        loft(
            f"{prefix}_head",
            [
                rounded_box_ring(x0 + 0.08, x1 - 0.08, 1.02, -0.66, -0.50, 0.03),
                rounded_box_ring(x0 + 0.10, x1 - 0.10, 1.18, -0.66, -0.50, 0.03),
            ],
            "linear",
        )
    )
    lines.append(
        loft(
            f"{prefix}_bolster_in",
            [
                rounded_box_ring(x0 + 0.01, x0 + 0.07, 0.52, -0.40, 0.16, 0.02),
                rounded_box_ring(x0 + 0.01, x0 + 0.07, 0.70, -0.40, 0.16, 0.02),
            ],
            "linear",
        )
    )
    lines.append(
        loft(
            f"{prefix}_bolster_out",
            [
                rounded_box_ring(x1 - 0.07, x1 - 0.01, 0.52, -0.40, 0.16, 0.02),
                rounded_box_ring(x1 - 0.07, x1 - 0.01, 0.70, -0.40, 0.16, 0.02),
            ],
            "linear",
        )
    )


seat_set("m_seat_l", -0.58, -0.12)
seat_set("m_seat_r", 0.12, 0.58)

lines.append(
    loft(
        "m_console",
        [
            rounded_box_ring(-0.11, 0.11, 0.44, -0.50, 0.42, 0.03),
            rounded_box_ring(-0.10, 0.10, 0.64, -0.48, 0.40, 0.03),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_cup_l",
        [
            rounded_box_ring(-0.08, -0.02, 0.62, 0.08, 0.16, 0.012),
            rounded_box_ring(-0.08, -0.02, 0.70, 0.08, 0.16, 0.012),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_cup_r",
        [
            rounded_box_ring(0.02, 0.08, 0.62, 0.08, 0.16, 0.012),
            rounded_box_ring(0.02, 0.08, 0.70, 0.08, 0.16, 0.012),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_dash",
        [
            rounded_box_ring(-0.70, 0.70, 0.52, 0.42, 0.82, 0.06),
            rounded_box_ring(-0.64, 0.64, 0.88, 0.36, 0.72, 0.06),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_dash_screen",
        [
            rounded_box_ring(-0.16, 0.16, 0.64, 0.50, 0.62, 0.02),
            rounded_box_ring(-0.16, 0.16, 0.86, 0.50, 0.62, 0.02),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_yoke_column",
        [
            rounded_box_ring(-0.40, -0.32, 0.56, 0.28, 0.40, 0.02),
            rounded_box_ring(-0.38, -0.34, 0.78, 0.22, 0.32, 0.02),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_yoke_bar",
        [
            rounded_box_ring(-0.52, -0.20, 0.76, 0.18, 0.24, 0.015),
            rounded_box_ring(-0.52, -0.20, 0.82, 0.18, 0.24, 0.015),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_overhead",
        [
            rounded_box_ring(-0.46, 0.46, 1.36, -0.20, 0.50, 0.04),
            rounded_box_ring(-0.42, 0.42, 1.44, -0.16, 0.46, 0.04),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_door_card_l",
        [
            rounded_box_ring(-0.78, -0.62, 0.48, -0.20, 0.40, 0.04),
            rounded_box_ring(-0.78, -0.62, 0.86, -0.20, 0.40, 0.04),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_door_card_r",
        [
            rounded_box_ring(0.62, 0.78, 0.48, -0.20, 0.40, 0.04),
            rounded_box_ring(0.62, 0.78, 0.86, -0.20, 0.40, 0.04),
        ],
        "linear",
    )
)

# --- Wheels: 16-point tires + rims + hubs + stainless wells ---
lines.append("")
lines.append("// Retractable camp wheels: tire, rim, hub, well fairing.")


def wheel(prefix: str, x_outer: float, x_inner: float, hz: float) -> None:
    hy = 0.18
    r_tire = 0.162
    r_mid = 0.172
    r_rim = 0.108
    r_hub = 0.044
    n = 24
    flip = x_outer > 0
    xo, xi = x_outer, x_inner
    lines.append(
        loft(
            f"{prefix}_tire",
            [
                circle_yz(xo, hy, hz, r_tire, n, flip),
                circle_yz((xo + xi) * 0.5 - (0.02 if xo < 0 else -0.02), hy, hz, r_mid, n, flip),
                circle_yz((xo + xi) * 0.5 + (0.02 if xo < 0 else -0.02), hy, hz, r_mid, n, flip),
                circle_yz(xi, hy, hz, r_tire, n, flip),
            ],
            "cubic",
            5,
        )
    )
    lines.append(
        loft(
            f"{prefix}_rim",
            [
                circle_yz(xo + (0.02 if xo < 0 else -0.02), hy, hz, r_rim, n, flip),
                circle_yz(xi - (0.02 if xo < 0 else -0.02), hy, hz, r_rim, n, flip),
            ],
            "linear",
        )
    )
    lines.append(
        loft(
            f"{prefix}_hub",
            [
                circle_yz(xo + (0.04 if xo < 0 else -0.04), hy, hz, r_hub, 16, flip),
                circle_yz(xi - (0.04 if xo < 0 else -0.04), hy, hz, r_hub, 16, flip),
            ],
            "linear",
        )
    )


wheel("m_w_fl", -0.86, -0.70, 0.88)
wheel("m_w_fr", 0.86, 0.70, 0.88)
wheel("m_w_rl", -0.86, -0.70, -0.95)
wheel("m_w_rr", 0.86, 0.70, -0.95)

# --- Assembly ---
stainless = "[0.86,0.88,0.90,1.0]"
tile = "[0.18,0.18,0.20,1.0]"
glass = "[0.10,0.16,0.24,1.0]"
hud_col = "[0.12,0.28,0.34,1.0]"
lamp = "[0.96,0.94,0.86,1.0]"
rear_lamp = "[0.72,0.18,0.12,1.0]"
leather = "[0.12,0.12,0.14,1.0]"
leather_hi = "[0.18,0.18,0.20,1.0]"
floor_c = "[0.10,0.10,0.12,1.0]"
screen_c = "[0.06,0.10,0.14,1.0]"
tire_c = "[0.10,0.10,0.11,1.0]"
rim_c = "[0.62,0.64,0.66,1.0]"
hub_c = "[0.28,0.30,0.32,1.0]"
handle_c = "[0.55,0.56,0.58,1.0]"
console_c = "[0.22,0.23,0.25,1.0]"

parts = [
    ("hull_body", None, "m_hull_body", "made:BodyShell#hull_body", stainless, 0.16, 0.92),
    ("heat_shield", "hull_body", "m_heat_shield", "made:ThermalProtection#heat_shield", tile, 0.70, 0.28),
]
for i in range(n_tiles):
    parts.append(
        (
            f"heat_tile_{i}",
            "heat_shield",
            f"m_heat_tile_{i}",
            f"made:ThermalProtection#heat_tile_{i}",
            tile,
            0.78,
            0.22,
        )
    )
parts.extend(
    [
        ("canopy_glass", "hull_body", "m_canopy_glass", "made:Windshield#canopy_glass", glass, 0.08, 0.16),
        ("hud_glass", "canopy_glass", "m_hud_glass", "made:DiegeticHud#hud_glass", hud_col, 0.06, 0.12),
        ("headlight_strip", "hull_body", "m_headlight_strip", "made:Headlight#headlight_strip", lamp, 0.10, 0.08),
        ("rear_lamp", "hull_body", "m_rear_lamp", "made:TailLamp#rear_lamp", rear_lamp, 0.18, 0.12),
        ("beltline", "hull_body", "m_beltline", "made:BodyTrim#beltline", stainless, 0.18, 0.90),
        ("side_glass_fl", "hull_body", "m_side_glass_fl", "made:SideWindow#side_glass_fl", glass, 0.08, 0.16),
        ("side_glass_rl", "hull_body", "m_side_glass_rl", "made:SideWindow#side_glass_rl", glass, 0.08, 0.16),
        ("side_glass_fr", "hull_body", "m_side_glass_fr", "made:SideWindow#side_glass_fr", glass, 0.08, 0.16),
        ("side_glass_rr", "hull_body", "m_side_glass_rr", "made:SideWindow#side_glass_rr", glass, 0.08, 0.16),
        ("handle_left", "hull_body", "m_handle_left", "made:DoorHandle#handle_left", handle_c, 0.28, 0.70),
        ("handle_right", "hull_body", "m_handle_right", "made:DoorHandle#handle_right", handle_c, 0.28, 0.70),
        ("cabin_floor", "hull_body", "m_cabin_floor", "made:CabinFloor#cabin_floor", floor_c, 0.62, 0.08),
        ("seat_l_cushion", "hull_body", "m_seat_l_cushion", "made:CabinSeat#seat_l_cushion", leather, 0.55, 0.04),
        ("seat_l_back", "seat_l_cushion", "m_seat_l_back", "made:CabinSeat#seat_l_back", leather, 0.55, 0.04),
        ("seat_l_head", "seat_l_back", "m_seat_l_head", "made:CabinSeat#seat_l_head", leather_hi, 0.50, 0.04),
        ("seat_l_bolster_in", "seat_l_cushion", "m_seat_l_bolster_in", "made:CabinSeat#seat_l_bolster_in", leather_hi, 0.52, 0.04),
        ("seat_l_bolster_out", "seat_l_cushion", "m_seat_l_bolster_out", "made:CabinSeat#seat_l_bolster_out", leather_hi, 0.52, 0.04),
        ("seat_r_cushion", "hull_body", "m_seat_r_cushion", "made:CabinSeat#seat_r_cushion", leather, 0.55, 0.04),
        ("seat_r_back", "seat_r_cushion", "m_seat_r_back", "made:CabinSeat#seat_r_back", leather, 0.55, 0.04),
        ("seat_r_head", "seat_r_back", "m_seat_r_head", "made:CabinSeat#seat_r_head", leather_hi, 0.50, 0.04),
        ("seat_r_bolster_in", "seat_r_cushion", "m_seat_r_bolster_in", "made:CabinSeat#seat_r_bolster_in", leather_hi, 0.52, 0.04),
        ("seat_r_bolster_out", "seat_r_cushion", "m_seat_r_bolster_out", "made:CabinSeat#seat_r_bolster_out", leather_hi, 0.52, 0.04),
        ("console", "hull_body", "m_console", "made:CabinConsole#console", console_c, 0.40, 0.18),
        ("cup_l", "console", "m_cup_l", "made:CabinConsole#cup_l", console_c, 0.36, 0.20),
        ("cup_r", "console", "m_cup_r", "made:CabinConsole#cup_r", console_c, 0.36, 0.20),
        ("dash", "hull_body", "m_dash", "made:CabinDash#dash", console_c, 0.36, 0.22),
        ("dash_screen", "dash", "m_dash_screen", "made:DiegeticHud#dash_screen", screen_c, 0.12, 0.10),
        ("yoke_column", "dash", "m_yoke_column", "made:CabinYoke#yoke_column", console_c, 0.32, 0.28),
        ("yoke_bar", "yoke_column", "m_yoke_bar", "made:CabinYoke#yoke_bar", handle_c, 0.28, 0.55),
        ("overhead", "hull_body", "m_overhead", "made:CabinOverhead#overhead", console_c, 0.30, 0.20),
        ("door_card_l", "hull_body", "m_door_card_l", "made:CabinDoor#door_card_l", leather, 0.50, 0.06),
        ("door_card_r", "hull_body", "m_door_card_r", "made:CabinDoor#door_card_r", leather, 0.50, 0.06),
    ]
)
for tag in ("fl", "fr", "rl", "rr"):
    parts.append((f"w_{tag}_tire", "hull_body", f"m_w_{tag}_tire", f"made:WheelTire#w_{tag}_tire", tire_c, 0.86, 0.04))
    parts.append((f"w_{tag}_rim", f"w_{tag}_tire", f"m_w_{tag}_rim", f"made:WheelRim#w_{tag}_rim", rim_c, 0.28, 0.78))
    parts.append((f"w_{tag}_hub", f"w_{tag}_rim", f"m_w_{tag}_hub", f"made:WheelHub#w_{tag}_hub", hub_c, 0.32, 0.70))

part_objs = []
for key, parent, mesh, sid, color, rough, metal in parts:
    rec = f'{{key:"{key}"'
    if parent:
        rec += f',parent:"{parent}"'
    rec += f',mesh:{mesh},semantic_id:"{sid}",color:{color},roughness:{rough},metallic:{metal},shading:"smooth"}}'
    part_objs.append(rec)

lines.append("")
lines.append(
    'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {title:"Webizen OCS Star Taxi",parts:['
    + ",".join(part_objs)
    + "]});"
)

lines.append("")
lines.append(
    'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {side:512,seed:20180206,tint:[0.86,0.88,0.90],contrast:0.18,relief:0.003,bands:[18,3],band_strength:0.22,roughness:0.18,metallic:0.88});'
)
lines.append(
    'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {colour:surface_maps.colour,normal:surface_maps.normal,orm:surface_maps.orm});'
)
lines.append(
    'let pbr_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {mesh:assembly.mesh,topology:true,spatial_index:true,entity_iri:"https://webizen.au/scene/asset/ocs-star-taxi",camera_position:[4.2,2.0,4.6],camera_target:[0.0,0.78,0.0],camera_up:[0.0,1.0,0.0],camera_fov:38.0,camera_near:0.05});'
)
lines.append("")
lines.append(
    'let theme = capability.invoke("hypermedia.layout.bind_theme_scope", {scope:"module",mode:"holosonic-dark",accent:[235,158,46,255],corner_radius:8.0});'
)
lines.append(
    'let hud_layout = capability.invoke("hypermedia.layout.solve_box_tree", {width:1024.0,height:576.0,direction:"column",padding:24.0,gap:10.0,grid_columns:0,boxes:[{id:"regime",role:"badge",label:"REGIME  LocalEnu",state:"default",flex:0.6,min_size:32.0},{id:"usri",role:"header",label:"USRI  urn:omni:v1:physical:observable:standard:earth:wgs84",state:"default",flex:0.8,min_size:32.0},{id:"path",role:"card",label:"PATH  camp -> LEO -> Moon",state:"focus",flex:1.0,min_size:40.0},{id:"grok",role:"panel",label:"GROK  Charted. Heat-tile belly down. Enjoy the view.",state:"active",flex:1.2,min_size:48.0}]});'
)
lines.append(
    'let hud_sheet = capability.invoke("hypermedia.layout.render_ui_sheet", {layout:hud_layout,theme:theme,scale:1.0});'
)
lines.append(
    'let hud_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {image:hud_sheet});'
)
lines.append(
    'let hud_diegetic = capability.invoke("hypermedia.layout.project_diegetic_surface", {ui_image:hud_sheet,viewport_width:1024,viewport_height:576,yaw_deg:8.0,pitch_deg:-6.0,pick_screen_xy:[512.0,288.0]});'
)
lines.append("")
lines.append(
    'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {origin:[-2.2,-0.4,-2.2],voxel_size:0.55,grid_dims:[4,4,4],epoch_s:1732060800.0,sources:[{position:[0.0,1.05,1.05],e_amplitude:[8.0,14.0,6.0],wavelength_nm:590.0,phase:0.0,stokes:[0.22,0.08,0.0]},{position:[0.0,0.7,0.0],e_amplitude:[4.0,6.0,10.0],wavelength_nm:480.0,phase:0.7,stokes:[0.10,0.04,0.0]}],dipoles:[{position:[0.0,0.9,0.2],dipole_moment:[0.01,0.03,0.02],carrier_hz:2400000000.0,potential_v:12.0,label:"grok_copilot_carrier"}],constitutive:{epsilon_r:4.8,mu_r:1.02,conductivity_s_per_m:0.018,model:"made_world_star_taxi_cabin",label:"Cabin HUD and copilot telemetry EMF"}});'
)
lines.append(
    'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {emf:field_emf,axis:"z",slice_index:2,width:256,height:256,exposure:1.3});'
)
lines.append(
    'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {image:spectral_slice});'
)
lines.append("")
lines.append(
    'let mut asset = {files:[{key:"ocs-star-taxi.10d",resource:assembly.container_10d},{key:"ocs-star-taxi-pbr.10d",resource:pbr_10d},{key:"ocs-star-taxi-field.emf",resource:field_emf},{key:"surface-albedo.png",resource:surface_pbr_set.colour},{key:"surface-normal.png",resource:surface_pbr_set.normal},{key:"surface-orm.png",resource:surface_pbr_set.orm},{key:"hud-sheet.png",resource:hud_png},{key:"spectral-slice.png",resource:spectral_slice_png},{key:"turnaround.png",resource:assembly.turntable_png},{key:"blueprint.svg",resource:assembly.blueprint_svg}]};'
)
lines.append("")

text = "\n".join(lines) + "\n"
OUT.write_text(text, encoding="utf-8")
print(f"wrote {OUT} bytes={len(text.encode('utf-8'))} parts={len(parts)} tiles={n_tiles}")
