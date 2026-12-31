#!/usr/bin/env python3
"""TR-02 sculpted coachwork: Peugeot 306 Cabriolet and Subaru Liberty BG wagon.

16..24 point superellipse stations, cubic loft samples 2..3, 15..25% end collars.
dist/<slug>.10d is the multi-material assembly container. dist/<slug>-pbr.10d keeps
the sealed SKL2 / EONT / HOLO / UV01 / MAT4 chain. Previews are rendered from the
assembly container, not the flat-tint pbr twin.
"""
from __future__ import annotations

import argparse
import math
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import organic_loft_kit as kit  # noqa: E402
import verify_refinement_quality as vq  # noqa: E402

SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
POIESIS = Path(r"C:\github\poiesis")
RUNS = Path(r"C:\github\synth\target-prod\runs")

PAINT_RED = (0.62, 0.045, 0.05)
PAINT_RED_DEEP = (0.42, 0.025, 0.035)
PAINT_WHITE = (0.95, 0.96, 0.97)
BLACK = (0.06, 0.06, 0.07)
TYRE = (0.05, 0.05, 0.055)
RIM = (0.80, 0.82, 0.86)
CALIPER = (0.78, 0.10, 0.08)
GLASS = (0.45, 0.78, 0.90)
GLASS_TINT = (0.10, 0.28, 0.36)
LAMP = (0.98, 0.96, 0.78)
AMBER = (0.96, 0.52, 0.08)
TAIL = (0.86, 0.05, 0.04)
SEAT = (0.10, 0.09, 0.08)
LEATHER = (0.16, 0.08, 0.06)
DASH = (0.09, 0.09, 0.10)
FABRIC = (0.20, 0.035, 0.04)
CHROME = (0.74, 0.76, 0.78)
CARGO = (0.42, 0.30, 0.18)
GRILLE = (0.07, 0.07, 0.08)


def sections_of(rows, k=20, exponent=2.8, collar=0.20):
    """rows: (x, y, z, half_x, half_normal). Width follows +X, height the section normal."""
    parsed = []
    for row in rows:
        if len(row) == 4:
            z, y, half_x, half_n = row
            parsed.append((0.0, y, z, half_x, half_n))
        elif len(row) == 5:
            parsed.append(row)
        else:
            raise ValueError(f"station needs 4 or 5 numbers, got {len(row)}")
    pts = [(row[0], row[1], row[2]) for row in parsed]
    count = len(pts)
    out = []
    prev_normal = None
    for i, row in enumerate(parsed):
        center = pts[i]
        half_x, half_n = row[3], row[4]
        if i == 0:
            tangent = kit.sub(pts[1], pts[0])
        elif i == count - 1:
            tangent = kit.sub(pts[-1], pts[-2])
        else:
            tangent = kit.sub(pts[i + 1], pts[i - 1])
        tangent = kit.norm(tangent)
        lat = kit.sub((1.0, 0.0, 0.0), kit.mul(tangent, kit.dot((1.0, 0.0, 0.0), tangent)))
        if kit.dot(lat, lat) < 1e-8:
            lat = (0.0, 0.0, 1.0)
        binormal = kit.norm(lat)
        up = kit.sub((0.0, 1.0, 0.0), kit.mul(tangent, kit.dot((0.0, 1.0, 0.0), tangent)))
        up = kit.sub(up, kit.mul(binormal, kit.dot(up, binormal)))
        if kit.dot(up, up) < 1e-8:
            up = kit.cross(binormal, tangent)
        normal = kit.norm(up)
        if prev_normal is not None and kit.dot(normal, prev_normal) < 0.0:
            normal = kit.mul(normal, -1.0)
            binormal = kit.mul(binormal, -1.0)
        prev_normal = normal
        rx, ry = half_n, half_x
        if i in (0, count - 1):
            rx, ry = kit.with_collar(rx, ry, collar)
        out.append(kit.superellipse_ring(center, normal, binormal, rx, ry, k, exponent=exponent))
    return out


def arch_lip(center, radius, tube=0.028, k=16):
    """Upper wheel-arch lip. Stays above the tyre crown and clear of y=0."""
    cx, cy, cz = center
    rows = []
    steps = 5
    for i in range(steps):
        theta = math.pi * (0.18 + 0.64 * i / (steps - 1))
        y = cy + radius * math.sin(theta)
        z = cz + radius * math.cos(theta)
        rows.append((cx, y, z, tube * 1.15, tube * 0.85))
    return sections_of(rows, k=k, exponent=2.2, collar=0.18)


def estimate_tris(sections, samples):
    rings = len(sections)
    arity = len(sections[0])
    dense = (rings - 1) * samples + 1 if rings >= 3 else rings
    return (dense - 1) * arity * 2 + 2 * arity


class Car:
    def __init__(self, slug, title, paint):
        self.slug = slug
        self.title = title
        self.paint = paint
        self.em = kit.OrganicEmitter(slug, title)
        self.em.lines.insert(2, 'let dom_ax_1 = "poiesis:hasPlantingSocket poiesis:hasStockingSocket";')
        self.em.lines.insert(3, "")
        self.expected = 0
        self.lowest = {}

    def add(self, key, sections, semantic, color, rough=0.35, metal=0.12, parent="body", samples=2):
        self.expected += estimate_tris(sections, samples)
        ys = [p[1] for ring in sections for p in ring]
        self.lowest[key] = min(ys)
        self.em.add_sections(kit.LoftPart(
            key=key,
            sections=sections,
            semantic_id=semantic,
            color=list(color),
            roughness=rough,
            metallic=metal,
            parent=parent,
            samples=samples,
        ))

    def shell(self, key, rows, semantic, color, rough=0.28, metal=0.16, parent="body", samples=3, k=20, exponent=2.8):
        self.add(key, sections_of(rows, k=k, exponent=exponent, collar=0.20), semantic, color, rough, metal, parent, samples)

    def tube(self, key, pts, r0, r1, semantic, color, rough=0.4, metal=0.2, parent="body", samples=2, k=16):
        self.add(key, kit.tube_sections(pts, r0, r1, k=k), semantic, color, rough, metal, parent, samples)


def wheel_pack(car: Car, tag: str, center, outer: float, parent: str):
    """Rounded tyre, 5-spoke alloy, red caliper. Contact patch at y=0."""
    minor = outer * 0.29
    major = outer - minor
    cx, cy, cz = center
    cy = outer
    hub = (cx, cy, cz)
    tyre = kit.torus_sections(hub, (1.0, 0.0, 0.0), major, minor, major_k=16, minor_k=10)
    car.add(f"tyre_{tag}", tyre, f"made:WheelTire#tyre_{tag}", TYRE, 0.9, 0.02, parent, 2)
    rim_major = major * 0.62
    rim = kit.torus_sections(hub, (1.0, 0.0, 0.0), rim_major, max(0.012, minor * 0.28), major_k=16, minor_k=10)
    car.add(f"rim_{tag}", rim, f"made:WheelRim#rim_{tag}", RIM, 0.28, 0.84, f"tyre_{tag}", 2)
    for index in range(5):
        ang = 2.0 * math.pi * index / 5.0
        inner_p = (cx, cy + math.cos(ang) * rim_major * 0.28, cz + math.sin(ang) * rim_major * 0.28)
        outer_p = (cx, cy + math.cos(ang) * rim_major * 0.92, cz + math.sin(ang) * rim_major * 0.92)
        spoke = kit.loft_sections(
            [(inner_p, 0.014, 0.010), (outer_p, 0.012, 0.008)],
            k=16, kind="superellipse", frame="lateral", exponent=2.2,
        )
        car.add(
            f"spoke_{tag}_{index}", spoke, f"made:WheelRim#spoke_{tag}_{index}",
            RIM, 0.26, 0.86, f"rim_{tag}", 2,
        )
    car.add(
        f"caliper_{tag}",
        sections_of([
            (cx, cy + 0.02, cz + 0.01, 0.040, 0.028),
            (cx, cy + 0.055, cz + 0.030, 0.048, 0.032),
            (cx, cy + 0.030, cz + 0.055, 0.036, 0.024),
        ], k=16, exponent=2.4, collar=0.18),
        f"made:BrakeCaliper#caliper_{tag}", CALIPER, 0.34, 0.62, f"rim_{tag}", 2,
    )
    car.add(
        f"arch_{tag}",
        arch_lip(hub, outer + 0.02, tube=0.026, k=16),
        f"made:Fender#arch_{tag}", car.paint, 0.30, 0.14, parent, 2,
    )


def cabin(car: Car, axle_z: float, belt: float, paint_glass):
    """RHD bolstered buckets, toroidal wheel, dash binnacle, gearstick."""
    for side, name, x in ((1, "driver", 0.34), (-1, "passenger", -0.34)):
        oz = axle_z * 0.15
        car.shell(
            f"seat_{name}",
            [
                (x, 0.36, oz + 0.22, 0.22, 0.045),
                (x, 0.40, oz + 0.02, 0.24, 0.048),
                (x, 0.44, oz - 0.14, 0.22, 0.040),
                (x, 0.50, oz - 0.20, 0.18, 0.034),
            ],
            f"made:CabinSeat#seat_{name}", SEAT, 0.78, 0.02, "body", 2, k=18, exponent=2.4,
        )
        car.shell(
            f"back_{name}",
            [
                (x, 0.50, oz - 0.20, 0.20, 0.04),
                (x, 0.68, oz - 0.24, 0.21, 0.045),
                (x, 0.86, oz - 0.20, 0.17, 0.038),
                (x * 0.96, belt + 0.02, oz - 0.14, 0.13, 0.028),
            ],
            f"made:CabinSeat#back_{name}", SEAT, 0.76, 0.02, f"seat_{name}", 2, k=18, exponent=2.4,
        )
        _ = (LEATHER, belt)
    car.shell(
        "dash",
        [
            (0.0, belt - 0.02, axle_z * 0.50, 0.55, 0.04),
            (0.0, belt + 0.01, axle_z * 0.60, 0.60, 0.05),
            (0.0, belt - 0.01, axle_z * 0.72, 0.52, 0.035),
        ],
        "made:Dashboard#dash", DASH, 0.55, 0.08, "body", 2, k=18, exponent=2.6,
    )
    car.shell(
        "binnacle",
        [
            (0.34, belt + 0.06, axle_z * 0.58, 0.09, 0.04),
            (0.34, belt + 0.10, axle_z * 0.64, 0.11, 0.05),
            (0.34, belt + 0.08, axle_z * 0.70, 0.07, 0.03),
        ],
        "made:Dashboard#binnacle", DASH, 0.4, 0.2, "dash", 2, k=16, exponent=2.4,
    )
    wheel_c = (0.36, belt + 0.08, axle_z * 0.48)
    car.add(
        "steer_wheel",
        kit.steering_wheel_sections(wheel_c, radius=0.17, tube_r=0.014),
        "made:SteeringWheel#steer_wheel", DASH, 0.42, 0.18, "binnacle", 2,
    )
    for index, spoke in enumerate(_steer_spokes(wheel_c, 0.030, 0.170)):
        car.add(
            f"steer_spoke_{index}", spoke, f"made:SteeringWheel#steer_spoke_{index}",
            DASH, 0.4, 0.22, "steer_wheel", 2,
        )
    stick_z = axle_z * 0.58
    car.tube(
        "gearstick",
        [(0.10, belt - 0.02, stick_z), (0.11, belt + 0.08, stick_z - 0.02), (0.12, belt + 0.16, stick_z - 0.03)],
        0.016, 0.012, "made:Gearstick#gearstick", DASH, 0.45, 0.3, "dash", 2,
    )
    car.shell(
        "gear_knob",
        [
            (0.12, belt + 0.15, stick_z - 0.03, 0.018, 0.016),
            (0.12, belt + 0.185, stick_z - 0.03, 0.024, 0.022),
            (0.12, belt + 0.210, stick_z - 0.03, 0.016, 0.014),
        ],
        "made:Gearstick#knob", LEATHER, 0.55, 0.05, "gearstick", 2, k=16, exponent=2.2,
    )
    _ = paint_glass


def _steer_spokes(center, inner, outer):
    axis = kit.norm((0.0, 0.15, 1.0))
    basis_b = kit.norm(kit.cross(axis, (1.0, 0.0, 0.0)))
    basis_n = kit.norm(kit.cross(basis_b, axis))
    spokes = []
    for index in range(3):
        ang = 2.0 * math.pi * index / 3.0
        def _at(radius: float, ang: float = ang) -> tuple:
            return tuple(
                center[j] + basis_n[j] * math.cos(ang) * radius + basis_b[j] * math.sin(ang) * radius
                for j in range(3)
            )
        a, b = _at(inner), _at(outer)
        mid = tuple((a[j] + b[j]) * 0.5 for j in range(3))
        spokes.append(kit.loft_sections(
            [(a, 0.012, 0.008), (mid, 0.010, 0.007), (b, 0.008, 0.005)],
            k=16, kind="superellipse", frame="lateral", exponent=2.2,
        ))
    return spokes


def lamps_and_grille(car: Car, z_nose: float, y: float, paint_lamps=True, lamp_x: float = 0.52):
    for side, name in ((-1, "l"), (1, "r")):
        x = side * lamp_x
        car.shell(
            f"lamp_{name}",
            [
                (x, y, z_nose - 0.08, 0.11, 0.04),
                (x, y + 0.005, z_nose - 0.02, 0.15, 0.048),
                (x, y, z_nose + 0.02, 0.12, 0.038),
            ],
            f"made:HeadlampLens#lamp_{name}", LAMP, 0.12, 0.08, "body", 2, k=18, exponent=2.6,
        )
        car.shell(
            f"indicator_{name}",
            [
                (side * 0.70, y - 0.04, z_nose - 0.02, 0.055, 0.022),
                (side * 0.72, y - 0.035, z_nose + 0.01, 0.065, 0.026),
                (side * 0.68, y - 0.04, z_nose + 0.03, 0.045, 0.018),
            ],
            f"made:IndicatorLens#indicator_{name}", AMBER, 0.18, 0.06, f"lamp_{name}", 2, k=16, exponent=2.4,
        )
    car.shell(
        "grille",
        [
            (0.0, y - 0.01, z_nose - 0.04, 0.22, 0.055),
            (0.0, y, z_nose + 0.005, 0.26, 0.07),
            (0.0, y - 0.005, z_nose + 0.025, 0.20, 0.05),
        ],
        "made:RadiatorGrille#grille", GRILLE, 0.42, 0.4, "body", 2, k=18, exponent=3.0,
    )
    _ = paint_lamps


def mirrors(car: Car, y: float, z: float, parent: str = "body", x_root: float = 0.74):
    for side, name in ((-1, "l"), (1, "r")):
        host = parent if parent == "body" else f"{parent}_{name}"
        car.tube(
            f"mirror_stalk_{name}",
            [(side * x_root, y, z), (side * (x_root + 0.10), y + 0.03, z + 0.02), (side * (x_root + 0.18), y + 0.04, z + 0.03)],
            0.016, 0.012, f"made:WingMirror#stalk_{name}", car.paint, 0.32, 0.2, host, 2,
        )
        car.shell(
            f"mirror_{name}",
            [
                (side * (x_root + 0.16), y + 0.04, z + 0.02, 0.050, 0.030),
                (side * (x_root + 0.24), y + 0.05, z + 0.04, 0.064, 0.036),
                (side * (x_root + 0.30), y + 0.042, z + 0.055, 0.046, 0.024),
            ],
            f"made:WingMirror#mirror_{name}", car.paint, 0.3, 0.25, f"mirror_stalk_{name}", 2, k=16, exponent=2.5,
        )


def axles(track: float, wheelbase: float, outer: float):
    half = track * 0.5
    zf = wheelbase * 0.5
    zr = -zf
    return {
        "fl": (half, outer, zf),
        "fr": (-half, outer, zf),
        "rl": (half, outer, zr),
        "rr": (-half, outer, zr),
    }


def build_306() -> Car:
    car = Car(
        "peugeot-306-cabriolet-red",
        "Peugeot 306 Cabriolet metallic crimson open top",
        PAINT_RED,
    )
    # Pininfarina wedge. Axles lift the section so the arch opens above the tyre.
    shell = [
        (-2.10, 0.36, 0.46, 0.10),
        (-1.90, 0.44, 0.68, 0.15),
        (-1.68, 0.52, 0.76, 0.16),
        (-1.48, 0.60, 0.81, 0.15),
        (-1.29, 0.66, 0.84, 0.13),
        (-1.05, 0.56, 0.78, 0.16),
        (-0.62, 0.48, 0.74, 0.24),
        (-0.10, 0.48, 0.75, 0.26),
        (0.40, 0.49, 0.76, 0.25),
        (0.85, 0.52, 0.76, 0.20),
        (1.08, 0.58, 0.82, 0.16),
        (1.29, 0.64, 0.84, 0.16),
        (1.55, 0.56, 0.84, 0.16),
        (1.80, 0.50, 0.82, 0.15),
        (2.00, 0.46, 0.80, 0.14),
        (2.16, 0.42, 0.78, 0.13),
    ]
    car.shell("body", shell, "made:CoachworkShell#body", PAINT_RED, 0.26, 0.18, None, 2, 16, 2.7)
    car.shell(
        "hood",
        [
            (1.02, 0.78, 0.78, 0.030),
            (1.32, 0.72, 0.82, 0.032),
            (1.62, 0.64, 0.82, 0.030),
            (1.88, 0.56, 0.80, 0.026),
            (2.10, 0.50, 0.78, 0.022),
        ],
        "made:EngineHood#hood", PAINT_RED, 0.22, 0.22, "body", 2, 16, 2.6,
    )
    car.shell(
        "rear_deck",
        [
            (-1.92, 0.66, 0.58, 0.026),
            (-1.60, 0.74, 0.66, 0.032),
            (-1.25, 0.77, 0.64, 0.028),
            (-0.92, 0.76, 0.58, 0.024),
            (-0.62, 0.78, 0.52, 0.022),
        ],
        "made:RearDeck#rear_deck", PAINT_RED, 0.26, 0.16, "body", 2, 18, 2.6,
    )
    car.shell(
        "boot_lid",
        [
            (-1.88, 0.70, 0.50, 0.02),
            (-1.55, 0.78, 0.56, 0.024),
            (-1.22, 0.80, 0.50, 0.02),
        ],
        "made:BootLid#boot_lid", PAINT_RED_DEEP, 0.24, 0.18, "rear_deck", 2, 18, 2.5,
    )
    for side, name in ((-1, "l"), (1, "r")):
        x = side * 0.75
        car.shell(
            f"door_{name}",
            [
                (x, 0.46, -0.08, 0.016, 0.18),
                (x, 0.52, 0.28, 0.018, 0.24),
                (x, 0.54, 0.58, 0.018, 0.24),
                (x, 0.50, 0.88, 0.016, 0.20),
            ],
            f"made:HingedDoor#door_{name}", PAINT_RED_DEEP, 0.28, 0.14, "body", 2, 18, 2.6,
        )
    # Raked curved windscreen and A-pillars.
    car.shell(
        "windscreen",
        [
            (0.0, 0.78, 1.00, 0.60, 0.012),
            (0.0, 0.90, 0.82, 0.58, 0.012),
            (0.0, 1.02, 0.64, 0.54, 0.011),
            (0.0, 1.14, 0.46, 0.48, 0.010),
            (0.0, 1.20, 0.36, 0.42, 0.009),
        ],
        "made:Windshield#windscreen", GLASS, 0.06, 0.05, "body", 2, 16, 2.3,
    )
    for side, name in ((-1, "l"), (1, "r")):
        car.tube(
            f"apillar_{name}",
            [(side * 0.56, 0.80, 0.96), (side * 0.50, 1.00, 0.66), (side * 0.42, 1.18, 0.38)],
            0.020, 0.012, f"made:Pillar#apillar_{name}", PAINT_RED, 0.3, 0.16, "windscreen", 2,
        )
    lamps_and_grille(car, 2.18, 0.52, lamp_x=0.62)
    car.shell(
        "bumper_f",
        [
            (0.0, 0.32, 2.04, 0.78, 0.08),
            (0.0, 0.34, 2.14, 0.84, 0.09),
            (0.0, 0.32, 2.20, 0.78, 0.07),
        ],
        "made:Bumper#bumper_f", PAINT_RED, 0.34, 0.12, "body", 2, 18, 2.8,
    )
    car.shell(
        "bumper_r",
        [
            (0.0, 0.32, -2.16, 0.50, 0.06),
            (0.0, 0.34, -2.08, 0.66, 0.08),
            (0.0, 0.32, -2.00, 0.60, 0.07),
        ],
        "made:Bumper#bumper_r", PAINT_RED, 0.34, 0.12, "body", 2, 18, 2.8,
    )
    for side, name, x in ((-1, "l", -0.58), (1, "r", 0.58)):
        car.shell(
            f"tail_{name}",
            [
                (x, 0.52, -2.06, 0.12, 0.045),
                (x, 0.54, -2.12, 0.15, 0.055),
                (x, 0.52, -2.16, 0.11, 0.04),
            ],
            f"made:TaillampLens#tail_{name}", TAIL, 0.16, 0.08, "bumper_r", 2, k=16, exponent=2.6,
        )
    # Folded 4-bow soft top stacked in the rear well, plus a horseshoe tonneau.
    for index, (z, y, rise) in enumerate(((-0.64, 0.78, 0.07), (-0.74, 0.77, 0.06), (-0.86, 0.75, 0.05), (-1.00, 0.73, 0.04))):
        rows = []
        for step in range(8):
            u = step / 7.0
            x = -0.52 + 1.04 * u
            yy = y + rise * math.sin(math.pi * u)
            rows.append((x, yy, z - 0.04 * math.sin(math.pi * u), 0.012, 0.010))
        car.shell(
            f"bow_{index + 1}", rows, f"made:ConvertibleBow#bow_{index + 1}",
            CHROME, 0.35, 0.55, "rear_deck" if index == 0 else f"bow_{index}", 2, 16, 2.2,
        )
    car.shell(
        "fabric_top",
        [
            (0.0, 0.70, -0.98, 0.50, 0.02),
            (0.0, 0.76, -0.78, 0.54, 0.028),
            (0.0, 0.80, -0.58, 0.50, 0.024),
            (0.0, 0.74, -0.42, 0.42, 0.018),
        ],
        "made:ConvertibleFabricTop#fabric_top", FABRIC, 0.74, 0.02, "bow_4", 2, 18, 2.4,
    )
    horse = []
    for step in range(4):
        u = step / 3.0
        horse.append((-0.58, 0.78, -0.55 + (-0.55) * u))
    for step in range(1, 6):
        ang = math.pi * step / 5.0
        horse.append((-0.58 * math.cos(ang), 0.78, -1.10 - 0.10 * math.sin(ang)))
    for step in range(1, 4):
        u = step / 3.0
        horse.append((0.58, 0.78, -1.10 + 0.55 * u))
    car.tube("tonneau", horse, 0.045, 0.032, "made:TonneauCover#tonneau", BLACK, 0.62, 0.08, "rear_deck", 2)
    mirrors(car, 0.64, 0.58, parent="door", x_root=0.75)
    cabin(car, 1.29, 0.74, GLASS)
    for tag, center in axles(1.52, 2.58, 0.289).items():
        wheel_pack(car, tag, center, 0.289, "body")
    return car


def _shell_at(shell, z):
    rows = sorted(shell, key=lambda row: row[0])
    if z <= rows[0][0]:
        return rows[0]
    if z >= rows[-1][0]:
        return rows[-1]
    for left, right in zip(rows, rows[1:]):
        if left[0] <= z <= right[0]:
            span = right[0] - left[0]
            t = 0.0 if span <= 1e-9 else (z - left[0]) / span
            return tuple(left[i] + (right[i] - left[i]) * t for i in range(4))
    return rows[-1]


def _flank_window(sign, z0, z_mid, z1, shell, half_h=0.15, proud=0.004):
    """Side glass whose inner vertex lands on the body equator at z_mid."""
    rows = []
    for z, height in ((z0, half_h * 0.86), (z_mid, half_h), (z1, half_h * 0.86)):
        _z, cy, half_x, _half_n = _shell_at(shell, z)
        rows.append((sign * (half_x + proud), cy, z, proud, height))
    return rows


def build_liberty() -> Car:
    car = Car(
        "subaru-liberty-wagon-1996-white",
        "Subaru Liberty 1996 BG glacier white touring wagon",
        PAINT_WHITE,
    )
    # Cabin stations are 25 mm narrower so the glass, not the painted core, is the flank.
    shell = [
        (-2.24, 0.46, 0.72, 0.14),
        (-2.00, 0.72, 0.80, 0.30),
        (-1.72, 0.98, 0.815, 0.46),
        (-1.40, 1.08, 0.835, 0.50),
        (-1.05, 1.10, 0.835, 0.52),
        (-0.60, 1.04, 0.835, 0.50),
        (-0.10, 0.96, 0.815, 0.46),
        (0.40, 0.82, 0.815, 0.36),
        (0.85, 0.70, 0.84, 0.24),
        (1.15, 0.64, 0.84, 0.18),
        (1.45, 0.58, 0.84, 0.16),
        (1.75, 0.52, 0.82, 0.15),
        (2.00, 0.48, 0.80, 0.14),
        (2.16, 0.44, 0.78, 0.13),
        (2.28, 0.42, 0.76, 0.12),
    ]
    car.shell("body", shell, "made:CoachworkShell#body", PAINT_WHITE, 0.32, 0.08, None, 2, 16, 3.0)
    car.shell(
        "hood",
        [
            (0.95, 0.96, 0.78, 0.032),
            (1.30, 0.88, 0.82, 0.034),
            (1.65, 0.78, 0.82, 0.032),
            (1.95, 0.66, 0.80, 0.028),
            (2.18, 0.56, 0.78, 0.024),
        ],
        "made:EngineHood#hood", PAINT_WHITE, 0.28, 0.1, "body", 2, 16, 2.8,
    )
    # Pillars sit in the painted gaps. Glass is the exterior skin between them.
    for side, name in ((-1, "l"), (1, "r")):
        _z, cy_c, half_c, _hn = _shell_at(shell, -1.05)
        _z, cy_d, half_d, _hn = _shell_at(shell, -1.72)
        _z, cy_a, half_a, _hn = _shell_at(shell, 0.85)
        _z, cy_b, half_b, _hn = _shell_at(shell, -0.10)
        car.shell(
            f"cpillar_{name}",
            [
                (side * (half_c + 0.004), cy_c - 0.10, -1.05, 0.006, 0.012),
                (side * (half_c + 0.004), cy_c, -1.05, 0.006, 0.014),
                (side * (half_c + 0.004), cy_c + 0.16, -1.05, 0.005, 0.010),
            ],
            f"made:Pillar#cpillar_{name}", PAINT_WHITE, 0.32, 0.08, "body", 2, 16, 2.6,
        )
        car.shell(
            f"dpillar_{name}",
            [
                (side * (half_d + 0.004), cy_d - 0.08, -1.72, 0.006, 0.012),
                (side * (half_d + 0.004), cy_d, -1.72, 0.006, 0.014),
                (side * (half_d + 0.004), cy_d + 0.14, -1.72, 0.005, 0.010),
            ],
            f"made:Pillar#dpillar_{name}", PAINT_WHITE, 0.32, 0.08, "body", 2, 16, 2.6,
        )
        car.shell(
            f"apillar_{name}",
            [
                (side * (half_a + 0.004), cy_a - 0.06, 0.85, 0.006, 0.012),
                (side * (half_a + 0.004), cy_a, 0.85, 0.006, 0.014),
                (side * (half_a + 0.004), cy_a + 0.12, 0.85, 0.005, 0.010),
            ],
            f"made:Pillar#apillar_{name}", PAINT_WHITE, 0.32, 0.08, "body", 2, 16, 2.6,
        )
        car.shell(
            f"bpillar_{name}",
            [
                (side * (half_b + 0.004), cy_b - 0.08, -0.10, 0.006, 0.012),
                (side * (half_b + 0.004), cy_b, -0.10, 0.006, 0.014),
                (side * (half_b + 0.004), cy_b + 0.16, -0.10, 0.005, 0.010),
            ],
            f"made:Pillar#bpillar_{name}", PAINT_WHITE, 0.32, 0.08, "body", 2, 16, 2.6,
        )
        car.shell(
            f"door_f_{name}",
            [
                (side * 0.74, 0.58, 0.22, 0.010, 0.10),
                (side * 0.74, 0.60, 0.48, 0.010, 0.11),
                (side * 0.74, 0.58, 0.72, 0.010, 0.10),
            ],
            f"made:HingedDoor#door_f_{name}", PAINT_WHITE, 0.32, 0.08, "body", 2, 18, 2.9,
        )
        car.shell(
            f"door_r_{name}",
            [
                (side * 0.74, 0.62, -0.78, 0.010, 0.10),
                (side * 0.74, 0.64, -0.48, 0.010, 0.11),
                (side * 0.74, 0.62, -0.22, 0.010, 0.10),
            ],
            f"made:HingedDoor#door_r_{name}", PAINT_WHITE, 0.32, 0.08, "body", 2, 18, 2.9,
        )
        car.shell(
            f"front_door_glass_{name}",
            _flank_window(side, 0.16, 0.40, 0.68, shell, half_h=0.15),
            f"made:SideWindow#front_door_glass_{name}", GLASS_TINT, 0.06, 0.08, "body", 2, 16, 2.2,
        )
        car.shell(
            f"rear_door_glass_{name}",
            _flank_window(side, -0.88, -0.60, -0.28, shell, half_h=0.16),
            f"made:SideWindow#rear_door_glass_{name}", GLASS_TINT, 0.06, 0.08, "body", 2, 16, 2.2,
        )
        car.shell(
            f"cargo_quarter_glass_{name}",
            _flank_window(side, -1.58, -1.40, -1.18, shell, half_h=0.14),
            f"made:SideWindow#cargo_quarter_glass_{name}", GLASS_TINT, 0.06, 0.08, "body", 2, 16, 2.2,
        )
    # Forward-facing sheet. Path runs across X so the pane is tall and thin in Z.
    _z, cowl_y, _hx, cowl_n = _shell_at(shell, 0.40)
    car.add(
        "windscreen",
        kit.loft_sections([
            ((-0.46, cowl_y + 0.08, 0.40), 0.16, 0.012),
            ((0.0, cowl_y + 0.10, 0.40), 0.18, 0.012),
            ((0.46, cowl_y + 0.08, 0.40), 0.16, 0.012),
        ], k=16, kind="superellipse", frame="lateral", exponent=2.3, collar_frac=0.18),
        "made:Windshield#windscreen", GLASS_TINT, 0.05, 0.10, "body", 2,
    )
    car.shell(
        "tailgate",
        [
            (0.0, 0.62, -2.00, 0.74, 0.035),
            (0.0, 0.74, -2.00, 0.72, 0.04),
            (0.0, 0.86, -2.00, 0.66, 0.03),
        ],
        "made:Tailgate#tailgate", PAINT_WHITE, 0.32, 0.08, "body", 2, 18, 2.8,
    )
    car.add(
        "rear_tailgate_glass",
        kit.loft_sections([
            ((-0.34, 0.74, -2.00), 0.18, 0.018),
            ((0.0, 0.74, -2.00), 0.20, 0.018),
            ((0.34, 0.74, -2.00), 0.18, 0.018),
        ], k=16, kind="superellipse", frame="lateral", exponent=2.3, collar_frac=0.18),
        "made:RearWindow#rear_tailgate_glass", GLASS_TINT, 0.05, 0.10, "tailgate", 2,
    )
    for side, name in ((-1, "l"), (1, "r")):
        car.shell(
            f"rub_{name}",
            [
                (side * 0.84, 0.34, -1.55, 0.016, 0.022),
                (side * 0.86, 0.34, 0.10, 0.018, 0.026),
                (side * 0.82, 0.34, 1.45, 0.014, 0.020),
            ],
            f"made:RubStrip#rub_{name}", BLACK, 0.74, 0.04, "body", 2, k=16, exponent=2.4,
        )
    car.shell(
        "bumper_f",
        [
            (0.0, 0.34, 2.16, 0.78, 0.09),
            (0.0, 0.36, 2.26, 0.84, 0.10),
            (0.0, 0.34, 2.34, 0.78, 0.08),
        ],
        "made:Bumper#bumper_f", BLACK, 0.7, 0.06, "body", 2, 18, 2.9,
    )
    car.shell(
        "bumper_r",
        [
            (0.0, 0.34, -2.34, 0.55, 0.07),
            (0.0, 0.36, -2.24, 0.74, 0.09),
            (0.0, 0.34, -2.14, 0.66, 0.08),
        ],
        "made:Bumper#bumper_r", BLACK, 0.7, 0.06, "body", 2, 18, 2.9,
    )
    lamps_and_grille(car, 2.20, 0.52, lamp_x=0.62)
    for side, name, x in ((-1, "l", -0.62), (1, "r", 0.62)):
        car.shell(
            f"tail_{name}",
            [
                (x, 0.62, -2.18, 0.16, 0.07),
                (x, 0.66, -2.26, 0.18, 0.09),
                (x, 0.70, -2.30, 0.12, 0.06),
            ],
            f"made:TaillampLens#tail_{name}", TAIL, 0.16, 0.08, "bumper_r", 2, 16, 2.6,
        )
    car.shell(
        "cargo_floor",
        [
            (0.0, 0.50, -1.70, 0.52, 0.03),
            (0.0, 0.52, -1.15, 0.55, 0.035),
            (0.0, 0.54, -0.60, 0.50, 0.03),
        ],
        "made:CargoFloor#cargo_floor", CARGO, 0.7, 0.02, "body", 2, 18, 2.4,
    )
    car.shell(
        "dog_bay_seat",
        [
            (0.0, 0.62, -0.55, 0.48, 0.04),
            (0.0, 0.78, -0.62, 0.46, 0.05),
            (0.0, 0.92, -0.52, 0.40, 0.035),
        ],
        "made:CabinSeat#dog_bay_seat", SEAT, 0.76, 0.02, "cargo_floor", 2, 16, 2.4,
    )
    car.tube(
        "hitch",
        [(0.0, 0.28, -2.05), (0.0, 0.26, -2.22), (0.0, 0.24, -2.38)],
        0.028, 0.018, "made:TowHitch#hitch", BLACK, 0.45, 0.55, "bumper_r", 2,
    )
    mirrors(car, 0.66, 0.62, parent="door_f", x_root=0.78)
    cabin(car, 1.315, 0.90, GLASS_TINT)
    for tag, center in axles(1.56, 2.63, 0.308).items():
        wheel_pack(car, tag, center, 0.308, "body")
    return car


def _num(value) -> str:
    text = f"{float(value):.4f}"
    return text.rstrip("0").rstrip(".") if "." in text else text


def _joint_block(iri: str, joints: list[tuple]) -> str:
    rows = []
    for name, parent, swing, regime, length, mass in joints:
        parent_s = "" if parent is None else f"parent:{parent},"
        swing_s = ",".join(_num(v) for v in swing)
        rows.append(
            f'{{iri:"{iri}#{name}",{parent_s}swing_twist_rad:[{swing_s}],solver_regime:{regime},'
            f'bone_length_m:{_num(length)},segment_mass_kg:{_num(mass)},epistemic_tier:1,confidence_q8:240}}'
        )
    return ",\n        ".join(rows)


def _bind_block(iri: str, names: list[str]) -> str:
    rows = []
    for index, name in enumerate(names):
        rows.append(
            f'{{iri:"{iri}#{name}",world_position_m:[0.0,{index * 0.15:.2f},0.0],world_rotor_wxyz:[1.0,0.0,0.0,0.0]}}'
        )
    return ",\n    ".join(rows)


def _nla_block(names: list[str]) -> str:
    rows = []
    for index, name in enumerate(names):
        rows.append(
            f'{{name:"{name}",start_time:{0.15 * index:.2f},end_time:{1.2 + 0.1 * index:.2f},weight:1.0,'
            f'blend_mode:"replace",start_val:[0.0,0.0,0.0],end_val:[0.0,{0.08 + 0.01 * index:.2f},0.0],transition:"sine"}}'
        )
    return ",".join(rows)


def _aff_block(iri: str, items: list[tuple[str, str]]) -> str:
    rows = []
    for action, topic in items:
        rows.append(
            f'{{action_iri:"{iri}#trigger_{action}",anchor_joint_iri:"{iri}#chassis",'
            f'capability_iri:"https://qualia.poiesis.org/ontology#VehicleTrigger",'
            f'topic_iri:"https://qualia.poiesis.org/topic/{topic}",category:"physical"}}'
        )
    return ",\n        ".join(rows)


def sealing_tail(spec: dict) -> str:
    slug = spec["slug"]
    iri = f"https://qualia.poiesis.org/entities/{slug}"
    names = [row[0] for row in spec["joints"]]
    tint = ",".join(_num(c) for c in spec["tint"])
    length = spec["envelope"]
    mass = spec["mass"]
    return f"""
let frame_mesh = assembly.mesh;
let unwrapped = capability.invoke("hypermedia.surface.unwrap_slim", {{ mesh: frame_mesh, iterations: 6 }});
let mikkt = capability.invoke("hypermedia.surface.compute_mikktspace", {{ mesh: frame_mesh, uvs: unwrapped.uvs }});
let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 512, seed: {spec["seed"]}, tint: [{tint}], contrast: 0.28, relief: 0.004,
    bands: [8, 2], band_strength: 0.32, roughness: 0.30, metallic: 0.14
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{
    colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm
}});
let bsdf = capability.invoke("hypermedia.surface.compile_bsdf_graph", {{
    closure: "principled_v2", base_color: [{tint}],
    roughness: 0.30, metallic: 0.14, ior: 1.5, coat_weight: 0.0, thin_film_nm: 0.0
}});
let pbr_base = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh, source_10d: unwrapped.container_10d, tangents: mikkt.tangents, bsdf_graph: bsdf.bsdf_json,
    colour_map: surface_pbr_set.colour, normal_map: surface_pbr_set.normal, orm_map: surface_pbr_set.orm,
    albedo: surface_maps.colour, entity_iri: "{iri}", topology: true, spatial_index: true
}});
let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {{
    source: pbr_base,
    joints: [
        {_joint_block(iri, spec["joints"])}
    ]
}});
let rig_binds = [
    {_bind_block(iri, names)}
];
let base_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: 1.8, actor_group_iri: "{iri}#chassis", context_iri: "{iri}"
}});
let skinned = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {{
    source: skl2.container_10d, rig: skl2.rig, binds: rig_binds, method: "envelope",
    falloff_m: 1.8, actor_group_iri: "{iri}#chassis", context_iri: "{iri}",
    morph_targets: [
        {{ iri: "{iri}#morph_TyreContactPatchSquash", deltas: [{{ vertex: 0, position_m: [0.0, -0.012, 0.0] }}, {{ vertex: 1, position_m: [0.0, -0.008, 0.004] }}] }},
        {{ iri: "{iri}#morph_SuspensionLoadSag", deltas: [{{ vertex: 2, position_m: [0.0, -0.018, 0.0] }}, {{ vertex: 3, position_m: [0.0, -0.010, 0.0] }}] }}
    ]
}});
let pheno_compact = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {mass * 0.92:.1f}, rest_height_m: 1.2,
    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: -0.01, initial_spring_velocity_m_s: 0.0
}});
let pheno_heavy = capability.invoke("hypermedia.kinetics.step_cartoon_kinetics", {{
    source: base_skin.mesh, steps: 2, step_s: 0.02, mass_kg: {mass * 1.08:.1f}, rest_height_m: 1.2,
    pivot_m: [0.0, 0.0, 0.0], initial_spring_displacement_m: 0.008, initial_spring_velocity_m_s: 0.0
}});
let eont_10d = capability.invoke("qualia.manifold.compile_ssm1_and_eont_affordances", {{
    source: skl2.container_10d,
    taxon_iri: "{iri}",
    envelope: {{
        length_m: [{length[0]:.1f}, {length[1]:.1f}],
        width_m: [{length[2]:.1f}, {length[3]:.1f}],
        height_m: [{length[4]:.1f}, {length[5]:.1f}],
        mass_kg: [{mass * 0.8:.1f}, {mass * 1.4:.1f}]
    }},
    frame_mass_kg: {mass:.1f},
    phenotypes: [
        {{ mesh: base_skin.mesh, mass_kg: {mass:.1f} }},
        {{ mesh: pheno_compact.mesh, mass_kg: {mass * 0.92:.1f} }},
        {{ mesh: pheno_heavy.mesh, mass_kg: {mass * 1.08:.1f} }}
    ],
    mode_count: 2,
    affordances: [
        {_aff_block(iri, spec["affordances"])}
    ],
    developmental_keyframes: [
        {{ age_days: 0.0, stage: 1, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }},
        {{ age_days: 3650.0, stage: 2, crown_scale: 1.0, trunk_scale: 1.0, lai_multiplier: 1.0 }}
    ]
}});
let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {{
    source: base_skin.mesh,
    geometry_iri: "{iri}#gtop",
    metric_regime: "Euclidean",
    graphs: [{{
        graph_iri: "{iri}#socket_driver_tim_v4_socket_passenger_buddy",
        role: "SemanticOverlay",
        morphology: "DirectedMultigraph",
        anchors: [
            {{ domain: "Vertex", cell_index: 0 }},
            {{ domain: "Vertex", cell_index: 1 }},
            {{ domain: "Vertex", cell_index: 2 }},
            {{ domain: "Vertex", cell_index: 3 }}
        ],
        edges: []
    }}]
}});
let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", {{
    bodies: [
        {{ id: "chassis", position: [0.0, 0.3, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.4, inv_mass: 0.0 }},
        {{ id: "wheel", position: [0.76, 0.29, 1.2], velocity: [0.0, 0.0, 0.4], radius: 0.29, inv_mass: 0.05 }}
    ],
    area_override: {{ bounds_min: [-8.0, -1.0, -8.0], bounds_max: [8.0, 6.0, 8.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.2, wind: [0.0, 0.0, 0.0] }},
    dt: 0.016, steps: 4, substeps: 2, ground_y: 0.0
}});
let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", {{
    strips: [{_nla_block(spec["clips"])}],
    eval_time: 0.6
}});
let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", {{
    keyframes: [
        {{ time: 0.0, value: [0.0, 0.0, 0.0] }},
        {{ time: 0.6, value: [0.0, 0.35, 0.0] }},
        {{ time: 1.2, value: [0.0, 0.0, 0.0] }}
    ],
    fps: 24, duration: 1.2, easing: "smoothstep", property: "rotation"
}});
let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", {{
    root: [0.84, 0.55, 0.9], target: [1.15, 0.55, 0.35], pole: [0.9, 1.2, 0.6], upper_length: 0.45, lower_length: 0.42
}});
let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", {{
    prev_position: [0.0, 0.0, 0.0], prev_rotation: [0.0, 0.0, 0.0, 1.0],
    curr_position: [0.0, 0.01, 0.2], curr_rotation: [0.0, 0.0436, 0.0, 0.9990], alpha: 0.5, teleport: false
}});
let lod1_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 1400, max_error: 0.04 }});
let lod2_mesh = capability.invoke("hypermedia.manifold.simplify", {{ mesh: frame_mesh, mode: "decimate", target_triangles: 480, max_error: 0.08 }});
let lod1_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod1_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod1", topology: true, spatial_index: true }});
let lod2_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{ mesh: lod2_mesh, albedo: surface_maps.colour, entity_iri: "{iri}#lod2", topology: true, spatial_index: true }});
let impostor_src = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: frame_mesh, bsdf_graph: bsdf.bsdf_json, entity_iri: "{iri}#impostor-src", topology: true, spatial_index: false
}});
let impostor = capability.invoke("hypermedia.manifold.build_cluster_dag_and_impostor", {{
    source_10d: impostor_src, bake_octahedral_impostor: true, impostor_grid: 4, impostor_view_resolution: 16
}});
let material_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [-35.230, 149.150], base_elevation_m: 571.0, grid_side: 16, record_mode: "strata",
    strokes: [
        {{ op: "raise", x: 8.0, y: 8.0, radius: 4.0, strength: 0.08, falloff: "gaussian" }},
        {{ op: "smooth", x: 8.0, y: 8.0, radius: 6.0, strength: 0.2, falloff: "gaussian" }}
    ]
}});
let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [-3.0, 0.0, -3.0], voxel_size: 1.5, grid_dims: [4, 3, 4], epoch_s: 1467331200.0,
    sources: [{{ position: [0.0, 0.7, 1.4], e_amplitude: [4.0, 3.0, 2.0], wavelength_nm: 555.0, phase: 0.0, stokes: [0.1, 0.0, 0.0] }}],
    dipoles: [{{ position: [0.0, 0.5, 1.2], dipole_moment: [0.01, 0.02, 0.01], carrier_hz: 1800000000.0, potential_v: 12.0, label: "vehicle_low_voltage_bus" }}],
    constitutive: {{ epsilon_r: 4.2, mu_r: 1.0, conductivity_s_per_m: 0.02, model: "made_world_vehicle_shell", label: "{slug} emf" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "z", slice_index: 1, width: 128, height: 128, exposure: 1.2 }});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{ image: spectral_slice }});
let tone_engine = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: 92.0, sample_rate: 48000, frames: 2400, amplitude: 0.2 }});
let tone_mech = capability.invoke("hypermedia.acoustics.synthesize_tone", {{ frequency: 340.0, sample_rate: 48000, frames: 1800, amplitude: 0.12 }});
let tone_low = capability.invoke("hypermedia.acoustics.filter_biquad", {{ audio: tone_engine, mode: "lowpass", cutoff_hz: 280.0, q: 0.7, gain_db: 0.0 }});
let mixed_cue = capability.invoke("hypermedia.acoustics.mix_tracks", {{
    tracks: [
        {{ audio: tone_low, gain: 0.8, offset_seconds: 0.0, fade_in_seconds: 0.01, fade_out_seconds: 0.03 }},
        {{ audio: tone_mech, gain: 0.35, offset_seconds: 0.02, fade_in_seconds: 0.0, fade_out_seconds: 0.02 }}
    ],
    master_gain: 0.65
}});
let cue_qac = capability.invoke("hypermedia.acoustics.encode_aac", {{
    audio: mixed_cue, bitrate: 64000, format: "qac", species_id: "{slug}", cue_profile: "acoustic_pcm_stft_hoa_modal_v1"
}});
let vbc = capability.invoke("qualia.vibe.decompile_merge_and_legislate_cof", {{
    op: "compile_vibe_bytecode",
    parameters: {{ source: "actuation" }}
}});

let mut asset = {{ files: [
    {{ key: "{slug}.10d", resource: assembly.container_10d }},
    {{ key: "{slug}-pbr.10d", resource: eont_10d.container_10d }},
    {{ key: "lods/lod0.10d", resource: skinned.container_10d }},
    {{ key: "lods/lod1.10d", resource: lod1_10d }},
    {{ key: "lods/lod2.10d", resource: lod2_10d }},
    {{ key: "lods/impostor.10d", resource: impostor.asset }},
    {{ key: "{slug}-gtop.q42", resource: gtop_res.gtop }},
    {{ key: "{slug}-material.m64", resource: material_m64 }},
    {{ key: "{slug}-field.emf", resource: field_emf }},
    {{ key: "{slug}-cue.qac", resource: cue_qac }},
    {{ key: "actuation.vbc", resource: vbc }},
    {{ key: "surface-albedo.png", resource: surface_pbr_set.colour }},
    {{ key: "surface-normal.png", resource: surface_pbr_set.normal }},
    {{ key: "surface-orm.png", resource: surface_pbr_set.orm }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }}
] }};
"""


SWING_WHEEL = (0.15, 0.15, -6.0, 6.0)
SWING_KNUCKLE = (0.05, 0.35, -0.55, 0.55)
SWING_DOOR = (0.2, 0.15, -1.15, 0.08)
SWING_LID = (0.4, 0.2, -1.4, 0.15)
SWING_CALIPER = (0.02, 0.02, -0.02, 0.02)
SWING_BOW = (0.8, 0.3, -1.6, 0.4)


def _wheel_joints(prefix_mass):
    return [
        ("knuckle_fl", 0, SWING_KNUCKLE, 1, 0.18, 8.0),
        ("knuckle_fr", 0, SWING_KNUCKLE, 1, 0.18, 8.0),
        ("wheel_fl", 1, SWING_WHEEL, 1, 0.29, prefix_mass),
        ("wheel_fr", 2, SWING_WHEEL, 1, 0.29, prefix_mass),
        ("wheel_rl", 0, SWING_WHEEL, 1, 0.29, prefix_mass),
        ("wheel_rr", 0, SWING_WHEEL, 1, 0.29, prefix_mass),
    ]


def specs() -> dict[str, dict]:
    pug_joints = [
        ("chassis", None, (0.04, 0.04, -0.04, 0.04), 0, 0.4, 620.0),
        *_wheel_joints(18.0),
        ("caliper_fl", 1, SWING_CALIPER, 1, 0.08, 3.0),
        ("caliper_fr", 2, SWING_CALIPER, 1, 0.08, 3.0),
        ("caliper_rl", 0, SWING_CALIPER, 1, 0.08, 3.0),
        ("caliper_rr", 0, SWING_CALIPER, 1, 0.08, 3.0),
        ("steer_wheel", 0, (0.4, 0.4, -2.4, 2.4), 1, 0.18, 2.0),
        ("door_l", 0, SWING_DOOR, 1, 0.9, 18.0),
        ("door_r", 0, SWING_DOOR, 1, 0.9, 18.0),
        ("boot_lid", 0, SWING_LID, 1, 0.4, 12.0),
        ("bow_1", 0, SWING_BOW, 1, 0.35, 1.5),
        ("bow_2", 15, SWING_BOW, 1, 0.28, 1.2),
        ("bow_3", 16, SWING_BOW, 1, 0.26, 1.1),
        ("bow_4", 17, SWING_BOW, 1, 0.24, 1.0),
        ("fabric_top", 18, SWING_BOW, 1, 0.5, 8.0),
        ("tonneau", 0, SWING_LID, 1, 0.3, 4.0),
        ("suspension", 0, (0.12, 0.12, -0.2, 0.2), 1, 0.2, 40.0),
    ]
    lib_joints = [
        ("chassis", None, (0.04, 0.04, -0.04, 0.04), 0, 0.45, 740.0),
        ("knuckle_fl", 0, SWING_KNUCKLE, 1, 0.18, 9.0),
        ("knuckle_fr", 0, SWING_KNUCKLE, 1, 0.18, 9.0),
        ("wheel_fl", 1, SWING_WHEEL, 1, 0.31, 22.0),
        ("wheel_fr", 2, SWING_WHEEL, 1, 0.31, 22.0),
        ("wheel_rl", 0, SWING_WHEEL, 1, 0.31, 22.0),
        ("wheel_rr", 0, SWING_WHEEL, 1, 0.31, 22.0),
        ("steer_wheel", 0, (0.4, 0.4, -2.4, 2.4), 1, 0.18, 2.0),
        ("door_fl", 0, SWING_DOOR, 1, 0.95, 16.0),
        ("door_fr", 0, SWING_DOOR, 1, 0.95, 16.0),
        ("door_rl", 0, SWING_DOOR, 1, 0.9, 15.0),
        ("door_rr", 0, SWING_DOOR, 1, 0.9, 15.0),
        ("tailgate", 0, SWING_LID, 1, 0.7, 18.0),
        ("cargo_floor", 0, SWING_LID, 1, 0.8, 14.0),
        ("suspension", 0, (0.12, 0.12, -0.2, 0.2), 1, 0.22, 48.0),
        ("caliper_fl", 1, SWING_CALIPER, 1, 0.08, 3.5),
        ("hitch", 0, SWING_CALIPER, 1, 0.16, 8.0),
        ("roof_rail", 0, (0.05, 0.05, -0.05, 0.05), 1, 1.4, 6.0),
    ]
    return {
        "peugeot-306-cabriolet-red": {
            "slug": "peugeot-306-cabriolet-red",
            "builder": build_306,
            "joints": pug_joints,
            "mass": 1210.0,
            "seed": 3061996,
            "tint": PAINT_RED,
            "envelope": (3.6, 5.4, 1.4, 2.8, 0.8, 2.0),
            "clips": [
                "IdleParkedTopDown", "IdleParkedTopUp", "SoftTopFoldUnfold",
                "DriveCruiseWheelSpin", "SteerAckermannSweep", "SuspensionJounceRebound",
                "DoorsAndBootOpenClose",
            ],
            "affordances": [
                ("driver_enter_exit", "driver_enter_exit"),
                ("buddy_board_seat_or_bay", "buddy_board_seat"),
                ("toggle_cabriolet_roof", "toggle_cabriolet_roof"),
                ("headlights_day_night", "headlights_day_night"),
                ("park_at_showground_bay", "park_showground_bay"),
            ],
        },
        "subaru-liberty-wagon-1996-white": {
            "slug": "subaru-liberty-wagon-1996-white",
            "builder": build_liberty,
            "joints": lib_joints,
            "mass": 1420.0,
            "seed": 19960815,
            "tint": PAINT_WHITE,
            "envelope": (4.0, 5.8, 1.4, 2.8, 1.0, 2.4),
            "clips": [
                "IdleParked", "DriveCruiseWheelSpin", "SteerAckermannSweep",
                "SuspensionJounceRebound", "TailgateCampOpenClose", "DoorsOpenClose",
                "FoldFlatCargoBay",
            ],
            "affordances": [
                ("driver_enter_exit", "driver_enter_exit"),
                ("buddy_board_seat_or_bay", "buddy_board_bay"),
                ("open_tailgate_camp_setup", "open_tailgate_camp"),
                ("headlights_day_night", "headlights_day_night"),
                ("park_at_showground_bay", "park_showground_bay"),
            ],
        },
    }


def render_vibe(spec: dict) -> tuple[str, Car]:
    car = spec["builder"]()
    text = car.em.source() + sealing_tail(spec)
    hits = vq.boxy_loft_hits(text)
    if hits:
        raise RuntimeError(spec["slug"] + " still has boxy lofts: " + "; ".join(hits[:4]))
    buried = [f"{key}:{y:.3f}" for key, y in car.lowest.items() if y < -0.002 and not key.startswith("tyre_")]
    if buried:
        raise RuntimeError(spec["slug"] + " non-tyre geometry below ground: " + ", ".join(buried[:8]))
    tyre_lows = {key: y for key, y in car.lowest.items() if key.startswith("tyre_")}
    for key, y in tyre_lows.items():
        if y < -0.01 or y > 0.02:
            raise RuntimeError(f"{spec['slug']} {key} contact y={y:.4f}, want ~0")
    if car.expected < 14000 or car.expected > 19800:
        raise RuntimeError(f"{spec['slug']} estimated {car.expected} tris, want 14000..19800")
    return text, car


def write_source(spec: dict) -> tuple[Path, Car]:
    text, car = render_vibe(spec)
    root = POIESIS / spec["slug"]
    path = root / "source" / f"{spec['slug']}.vibe"
    path.write_text(text, encoding="utf-8")
    print(
        f"wrote {path} parts={len(car.em.parts)} est_tris={car.expected} bytes={path.stat().st_size}",
        flush=True,
    )
    return root, car


def run_cmd(args: list[str], timeout: int) -> None:
    proc = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    if proc.returncode != 0:
        tail = (proc.stderr or proc.stdout or "command failed")[-2500:]
        raise RuntimeError(tail)


def install_export(root: Path, slug: str, export_dir: Path, hmc_path: Path) -> None:
    dist = root / "dist"
    if dist.exists():
        shutil.rmtree(dist)
    dist.mkdir(parents=True)
    for path in export_dir.rglob("*"):
        if not path.is_file():
            continue
        rel = path.relative_to(export_dir)
        target = dist / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, target)
    if hmc_path.is_file():
        shutil.copy2(hmc_path, dist / f"{slug}.hmc")


def compile_q42(root: Path, run_dir: Path) -> None:
    for source_name, out_name in (("index.n3", "index.q42"), ("artefact.n3", "artefact.q42")):
        out = run_dir / out_name
        run_cmd(
            [str(SYNTH), "compile", "--source", str(root / "ontology" / source_name), "--out", str(out), "--format", "n3"],
            timeout=180,
        )
        shutil.copy2(out, root / "dist" / out_name)


def preview_multimaterial(root: Path, slug: str, run_dir: Path) -> None:
    asset = root / "dist" / f"{slug}.10d"
    out = run_dir / "native-preview"
    run_cmd([str(SYNTH), "preview", "--asset", str(asset), "--out", str(out)], timeout=300)
    previews = root / "previews"
    previews.mkdir(parents=True, exist_ok=True)
    for name in ("front-view-assumed.png", "side-view-assumed.png", "three-quarter-view-assumed.png", "review-receipt.json"):
        src = out / name
        if not src.is_file():
            raise RuntimeError(f"preview missing {name}")
        shutil.copy2(src, previews / name)
    for name in ("turnaround.png", "blueprint.svg"):
        src = root / "dist" / name
        if src.is_file():
            shutil.copy2(src, previews / name)


def produce(spec: dict) -> None:
    root, _car = write_source(spec)
    slug = spec["slug"]
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%f")
    run_dir = RUNS / f"tr02-{slug}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    hmc = run_dir / f"{slug}.hmc"
    export_dir = run_dir / "export"
    run_cmd(
        [
            str(SYNTH), "produce", "--profile", "files", "--quality-profile", "exhibit",
            "--source", str(root / "source" / f"{slug}.vibe"),
            "--input", "actuation", "vibe", str(root / "source" / "actuation.vibe"),
            "--out", str(hmc), "--export-dir", str(export_dir),
        ],
        timeout=900,
    )
    install_export(root, slug, export_dir, hmc)
    hmc_size = (root / "dist" / f"{slug}.hmc").stat().st_size
    print(f"hmc_bytes {slug} {hmc_size}", flush=True)
    if hmc_size >= 24 * 1024 * 1024:
        raise RuntimeError(f"{slug}.hmc is {hmc_size} bytes")
    compile_q42(root, run_dir)
    preview_multimaterial(root, slug, run_dir)
    print(f"produced {slug}", flush=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="TR-02 sculpted 306 Cabriolet and Liberty BG wagon")
    parser.add_argument("--only", default="")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    wanted = {item.strip() for item in args.only.split(",") if item.strip()}
    table = specs()
    if wanted and not wanted <= set(table):
        print("unknown slug")
        return 1
    if not args.sources_only and not SYNTH.is_file():
        print(f"missing {SYNTH}")
        return 1
    failures = []
    for slug, spec in table.items():
        if wanted and slug not in wanted:
            continue
        print(f"== {slug}", flush=True)
        try:
            if args.sources_only:
                write_source(spec)
            else:
                produce(spec)
        except Exception as exc:  # noqa: BLE001 — report and continue the pair
            failures.append(f"{slug}: {exc}")
            print(f"FAIL {slug}: {exc}", flush=True)
    if failures:
        for item in failures:
            print(item)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
