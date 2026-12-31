# Emit denser Starman Roadster exhibit CAD. Metres, +Z forward, +Y up, +X right.
# Cherry-red convertible, generic IVA dummy, cylindrical second-stage remnant.
import math
from pathlib import Path

OUT = Path(__file__).with_name("starman-roadster-exhibit.vibe")


def fmt(n: float) -> str:
    v = 0.0 if abs(n) < 5e-5 else n
    return f"{v:.4f}"


def pt(x: float, y: float, z: float) -> str:
    return f"[{fmt(x)},{fmt(y)},{fmt(z)}]"


def ring(pts: list[str]) -> str:
    return "[" + ",".join(pts) + "]"


def ellipse_xy(rx: float, cy: float, ry: float, z: float, n: int = 16, k: float = 0.72) -> str:
    pts = []
    for i in range(n):
        th = -math.pi / 2.0 + i * 2.0 * math.pi / n
        c, s = math.cos(th), math.sin(th)
        x = rx * math.copysign(abs(c) ** k, c)
        y = cy + ry * math.copysign(abs(s) ** k, s)
        pts.append(pt(x, y, z))
    return ring(pts)


def ellipse_xy_at(cx: float, rx: float, cy: float, ry: float, z: float, n: int = 12) -> str:
    pts = []
    for i in range(n):
        th = -math.pi / 2.0 + i * 2.0 * math.pi / n
        pts.append(pt(cx + rx * math.cos(th), cy + ry * math.sin(th), z))
    return ring(pts)


def circle_yz(x: float, hy: float, hz: float, r: float, n: int = 24, flip_z: bool = False) -> str:
    pts = []
    for i in range(n):
        th = i * 2.0 * math.pi / n
        y = hy + r * math.cos(th)
        z = hz + r * math.sin(th) * (-1.0 if flip_z else 1.0)
        pts.append(pt(x, y, z))
    return ring(pts)


def circle_xy(z: float, cx: float, cy: float, r: float, n: int = 24) -> str:
    pts = []
    for i in range(n):
        th = i * 2.0 * math.pi / n
        pts.append(pt(cx + r * math.cos(th), cy + r * math.sin(th), z))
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


def windshield_ring(z: float, y: float, hw: float, ht: float, n: int = 12) -> str:
    pts = []
    for i in range(n):
        t = i / (n - 1)
        x = -hw + 2 * hw * t
        yy = y + 0.05 + ht * math.sin(math.pi * t)
        pts.append(pt(x, yy, z))
    for i in range(n):
        t = 1.0 - i / (n - 1)
        x = -hw + 2 * hw * t
        pts.append(pt(x, y, z))
    return ring(pts)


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
lines.append("// Starman Roadster exhibit — densified cherry-red convertible homage, generic IVA dummy, cylindrical stage remnant.")
lines.append("// +Z forward, +Y up, +X right. Roadster-scale (~3.95 m), not a flyable cabin.")
lines.append("// DID did:q42:design:starman_roadster_exhibit. Mesh keys stay trademark-free.")
lines.append('requires [capability("capability.invoke")];')
lines.append("")

BODY = [
    (2.00, 0.28, 0.34, 0.16),
    (1.55, 0.72, 0.36, 0.20),
    (1.10, 0.88, 0.36, 0.22),
    (0.55, 0.86, 0.36, 0.20),
    (0.10, 0.84, 0.36, 0.20),
    (-0.40, 0.86, 0.36, 0.20),
    (-0.95, 0.90, 0.36, 0.22),
    (-1.40, 0.88, 0.36, 0.22),
    (-1.78, 0.70, 0.38, 0.20),
    (-1.98, 0.42, 0.40, 0.16),
]
lines.append("// Cherry-red lower body (10 cubic stations, 16-point squircles).")
lines.append(loft("m_body_lower", [ellipse_xy(rx, cy, ry, z, 16) for z, rx, cy, ry in BODY], "cubic", 6))
lines.append("")

HOOD = [
    (1.92, 0.30, 0.58, 0.10),
    (1.40, 0.66, 0.64, 0.12),
    (0.90, 0.64, 0.66, 0.12),
    (0.52, 0.52, 0.64, 0.10),
]
lines.append(loft("m_hood_deck", [ellipse_xy(rx, cy, ry, z, 16) for z, rx, cy, ry in HOOD], "cubic", 5))

DECK = [
    (-0.55, 0.54, 0.64, 0.10),
    (-1.12, 0.72, 0.64, 0.12),
    (-1.88, 0.50, 0.58, 0.10),
]
lines.append(loft("m_rear_deck", [ellipse_xy(rx, cy, ry, z, 16) for z, rx, cy, ry in DECK], "cubic", 4))
lines.append(
    loft(
        "m_cockpit_tub",
        [ellipse_xy(0.60, 0.42, 0.12, 0.38, 16), ellipse_xy(0.60, 0.42, 0.12, -0.50, 16)],
        "linear",
    )
)
lines.append(
    loft(
        "m_windshield",
        [windshield_ring(0.48, 0.70, 0.50, 0.22, 12), windshield_ring(0.18, 0.94, 0.44, 0.22, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_windshield_frame",
        [windshield_ring(0.50, 0.66, 0.54, 0.28, 12), windshield_ring(0.16, 0.90, 0.48, 0.30, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_grille",
        [
            rounded_box_ring(-0.18, 0.18, 0.24, 2.00, 2.06, 0.02),
            rounded_box_ring(-0.18, 0.18, 0.38, 2.00, 2.06, 0.02),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_headlight_left",
        [ellipse_xy_at(-0.40, 0.14, 0.48, 0.10, 1.96, 12), ellipse_xy_at(-0.40, 0.14, 0.48, 0.10, 2.05, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_headlight_right",
        [ellipse_xy_at(0.40, 0.14, 0.48, 0.10, 1.96, 12), ellipse_xy_at(0.40, 0.14, 0.48, 0.10, 2.05, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_taillight_left",
        [ellipse_xy_at(-0.48, 0.12, 0.46, 0.10, -1.90, 12), ellipse_xy_at(-0.48, 0.12, 0.46, 0.10, -1.98, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_taillight_right",
        [ellipse_xy_at(0.48, 0.12, 0.46, 0.10, -1.90, 12), ellipse_xy_at(0.48, 0.12, 0.46, 0.10, -1.98, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_side_mirror_left",
        [ellipse_xy_at(-0.92, 0.08, 0.76, 0.06, 0.38, 12), ellipse_xy_at(-0.92, 0.08, 0.76, 0.06, 0.48, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_side_mirror_right",
        [ellipse_xy_at(0.92, 0.08, 0.76, 0.06, 0.38, 12), ellipse_xy_at(0.92, 0.08, 0.76, 0.06, 0.48, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_seat_driver",
        [ellipse_xy_at(-0.32, 0.20, 0.62, 0.28, 0.08, 12), ellipse_xy_at(-0.32, 0.20, 0.62, 0.28, -0.48, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_seat_passenger",
        [ellipse_xy_at(0.32, 0.20, 0.62, 0.28, 0.08, 12), ellipse_xy_at(0.32, 0.20, 0.62, 0.28, -0.48, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_steering_wheel",
        [circle_yz(-0.32, 0.78, 0.20, 0.12, 16, False), circle_yz(-0.32, 0.78, 0.26, 0.12, 16, False)],
        "linear",
    )
)
lines.append(
    loft(
        "m_roll_hoop_left",
        [ellipse_xy_at(-0.32, 0.08, 0.90, 0.28, -0.52, 12), ellipse_xy_at(-0.32, 0.08, 0.90, 0.28, -0.62, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_roll_hoop_right",
        [ellipse_xy_at(0.32, 0.08, 0.90, 0.28, -0.52, 12), ellipse_xy_at(0.32, 0.08, 0.90, 0.28, -0.62, 12)],
        "linear",
    )
)

lines.append("")
lines.append("// 24-point tires and rims.")


def emit_wheel(prefix: str, x_outer: float, x_inner: float, hz: float) -> None:
    hy = 0.32
    r_tire, r_mid, r_rim, n = 0.31, 0.33, 0.20, 24
    flip = x_outer > 0
    lines.append(
        loft(
            f"{prefix}_tire",
            [
                circle_yz(x_outer, hy, hz, r_tire, n, flip),
                circle_yz((x_outer + x_inner) * 0.5, hy, hz, r_mid, n, flip),
                circle_yz(x_inner, hy, hz, r_tire, n, flip),
            ],
            "cubic",
            4,
        )
    )
    lines.append(
        loft(
            f"{prefix}_rim",
            [
                circle_yz(x_outer + (0.02 if x_outer < 0 else -0.02), hy, hz, r_rim, n, flip),
                circle_yz(x_inner - (0.02 if x_outer < 0 else -0.02), hy, hz, r_rim, n, flip),
            ],
            "linear",
        )
    )


emit_wheel("m_fl", -0.92, -0.74, 1.22)
emit_wheel("m_fr", 0.92, 0.74, 1.22)
emit_wheel("m_rl", -0.92, -0.74, -1.18)
emit_wheel("m_rr", 0.92, 0.74, -1.18)

lines.append("")
lines.append("// Generic IVA dummy (no likeness): pelvis, torso, helmet, visor, limbs.")
lines.append(
    loft(
        "m_iva_pelvis",
        [ellipse_xy_at(-0.32, 0.16, 0.58, 0.10, -0.08, 12), ellipse_xy_at(-0.32, 0.16, 0.58, 0.10, -0.32, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_iva_torso",
        [ellipse_xy_at(-0.32, 0.18, 0.82, 0.20, -0.06, 12), ellipse_xy_at(-0.32, 0.16, 0.84, 0.20, -0.34, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_iva_helmet",
        [ellipse_xy_at(-0.32, 0.12, 1.16, 0.12, -0.08, 12), ellipse_xy_at(-0.32, 0.11, 1.16, 0.12, -0.28, 12)],
        "cubic",
        3,
    )
)
lines.append(
    loft(
        "m_iva_visor",
        [ellipse_xy_at(-0.32, 0.10, 1.16, 0.08, -0.04, 12), ellipse_xy_at(-0.32, 0.10, 1.16, 0.08, 0.02, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_iva_arm_left",
        [ellipse_xy_at(-0.56, 0.06, 0.94, 0.08, -0.22, 12), ellipse_xy_at(-0.68, 0.05, 0.70, 0.07, 0.04, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_iva_arm_right",
        [ellipse_xy_at(-0.12, 0.06, 0.94, 0.08, -0.18, 12), ellipse_xy_at(-0.16, 0.05, 0.74, 0.07, 0.14, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_iva_leg_left",
        [ellipse_xy_at(-0.42, 0.08, 0.54, 0.08, -0.10, 12), ellipse_xy_at(-0.42, 0.07, 0.34, 0.08, 0.48, 12)],
        "linear",
    )
)
lines.append(
    loft(
        "m_iva_leg_right",
        [ellipse_xy_at(-0.22, 0.08, 0.54, 0.08, -0.10, 12), ellipse_xy_at(-0.22, 0.07, 0.34, 0.08, 0.48, 12)],
        "linear",
    )
)

lines.append("")
lines.append("// Cylindrical second-stage remnant (24-point circles along -Z).")
lines.append(
    loft(
        "m_stage_adapter",
        [
            circle_xy(-1.92, 0.0, 0.82, 0.52, 24),
            circle_xy(-2.18, 0.0, 0.82, 0.70, 24),
        ],
        "linear",
    )
)
lines.append(
    loft(
        "m_stage_remnant",
        [
            circle_xy(-2.18, 0.0, 0.82, 0.72, 24),
            circle_xy(-3.20, 0.0, 0.82, 0.76, 24),
            circle_xy(-4.20, 0.0, 0.82, 0.76, 24),
            circle_xy(-5.10, 0.0, 0.82, 0.62, 24),
            circle_xy(-5.38, 0.0, 0.82, 0.28, 24),
        ],
        "cubic",
        5,
    )
)
lines.append(
    loft(
        "m_stage_band",
        [
            circle_xy(-3.62, 0.0, 0.82, 0.80, 24),
            circle_xy(-3.82, 0.0, 0.82, 0.80, 24),
        ],
        "linear",
    )
)

cherry = "[0.78,0.08,0.10,1.0]"
white = "[0.92,0.93,0.94,1.0]"
helmet = "[0.96,0.96,0.97,1.0]"
silver = "[0.72,0.74,0.76,1.0]"
black = "[0.10,0.10,0.11,1.0]"
glass = "[0.12,0.18,0.24,1.0]"
lamp = "[0.96,0.94,0.86,1.0]"
tail = "[0.72,0.08,0.10,1.0]"
rim = "[0.14,0.14,0.15,1.0]"

parts = [
    ("body_lower", None, "m_body_lower", "made:BodyShell#body_lower", cherry, 0.16, 0.55),
    ("hood_deck", "body_lower", "m_hood_deck", "made:EngineHood#hood_deck", cherry, 0.14, 0.58),
    ("rear_deck", "body_lower", "m_rear_deck", "made:RearDeck#rear_deck", cherry, 0.14, 0.58),
    ("cockpit_tub", "body_lower", "m_cockpit_tub", "made:CockpitTub#cockpit_tub", black, 0.62, 0.04),
    ("windshield_frame", "body_lower", "m_windshield_frame", "made:WindshieldFrame#windshield_frame", black, 0.28, 0.22),
    ("windshield", "windshield_frame", "m_windshield", "made:Windshield#windshield", glass, 0.08, 0.18),
    ("grille", "body_lower", "m_grille", "made:RadiatorGrille#grille", "[0.06,0.06,0.07,1.0]", 0.55, 0.35),
    ("headlight_left", "body_lower", "m_headlight_left", "made:Headlight#headlight_left", lamp, 0.10, 0.08),
    ("headlight_right", "body_lower", "m_headlight_right", "made:Headlight#headlight_right", lamp, 0.10, 0.08),
    ("taillight_left", "body_lower", "m_taillight_left", "made:Taillight#taillight_left", tail, 0.18, 0.12),
    ("taillight_right", "body_lower", "m_taillight_right", "made:Taillight#taillight_right", tail, 0.18, 0.12),
    ("side_mirror_left", "body_lower", "m_side_mirror_left", "made:WingMirror#side_mirror_left", cherry, 0.18, 0.50),
    ("side_mirror_right", "body_lower", "m_side_mirror_right", "made:WingMirror#side_mirror_right", cherry, 0.18, 0.50),
    ("seat_driver", "cockpit_tub", "m_seat_driver", "made:CabinSeat#seat_driver", black, 0.58, 0.04),
    ("seat_passenger", "cockpit_tub", "m_seat_passenger", "made:CabinSeat#seat_passenger", black, 0.58, 0.04),
    ("steering_wheel", "cockpit_tub", "m_steering_wheel", "made:SteeringWheel#steering_wheel", black, 0.42, 0.08),
    ("roll_hoop_left", "body_lower", "m_roll_hoop_left", "made:RollHoop#roll_hoop_left", black, 0.32, 0.28),
    ("roll_hoop_right", "body_lower", "m_roll_hoop_right", "made:RollHoop#roll_hoop_right", black, 0.32, 0.28),
]
for tag in ("fl", "fr", "rl", "rr"):
    parts.append((f"tire_{tag}", "body_lower", f"m_{tag}_tire", f"made:WheelTire#tire_{tag}", black, 0.86, 0.04))
    parts.append((f"rim_{tag}", f"tire_{tag}", f"m_{tag}_rim", f"made:WheelRim#rim_{tag}", rim, 0.28, 0.72))
parts.extend(
    [
        ("iva_dummy_pelvis", "seat_driver", "m_iva_pelvis", "made:IvaDummy#iva_dummy_pelvis", white, 0.48, 0.06),
        ("iva_dummy_torso", "iva_dummy_pelvis", "m_iva_torso", "made:IvaDummy#iva_dummy_torso", white, 0.48, 0.06),
        ("iva_dummy_helmet", "iva_dummy_torso", "m_iva_helmet", "made:IvaDummy#iva_dummy_helmet", helmet, 0.22, 0.12),
        ("iva_dummy_visor", "iva_dummy_helmet", "m_iva_visor", "made:IvaDummy#iva_dummy_visor", "[0.08,0.10,0.14,1.0]", 0.08, 0.20),
        ("iva_dummy_arm_left", "iva_dummy_torso", "m_iva_arm_left", "made:IvaDummy#iva_dummy_arm_left", white, 0.48, 0.06),
        ("iva_dummy_arm_right", "iva_dummy_torso", "m_iva_arm_right", "made:IvaDummy#iva_dummy_arm_right", white, 0.48, 0.06),
        ("iva_dummy_leg_left", "iva_dummy_pelvis", "m_iva_leg_left", "made:IvaDummy#iva_dummy_leg_left", white, 0.48, 0.06),
        ("iva_dummy_leg_right", "iva_dummy_pelvis", "m_iva_leg_right", "made:IvaDummy#iva_dummy_leg_right", white, 0.48, 0.06),
        ("stage_adapter", "body_lower", "m_stage_adapter", "made:StageAdapter#stage_adapter", silver, 0.32, 0.82),
        ("stage_remnant", "stage_adapter", "m_stage_remnant", "made:StageRemnant#stage_remnant", silver, 0.26, 0.88),
        ("stage_band", "stage_remnant", "m_stage_band", "made:StageRemnant#stage_band", "[0.62,0.64,0.66,1.0]", 0.36, 0.80),
    ]
)

part_objs = []
for key, parent, mesh, sid, color, rough, metal in parts:
    rec = f'{{key:"{key}"'
    if parent:
        rec += f',parent:"{parent}"'
    rec += f',mesh:{mesh},semantic_id:"{sid}",color:{color},roughness:{rough},metallic:{metal},shading:"smooth"}}'
    part_objs.append(rec)

lines.append("")
lines.append(
    'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {title:"Starman Roadster Exhibit",parts:['
    + ",".join(part_objs)
    + "]});"
)
lines.append(
    'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {side:512,seed:143205,tint:[0.78,0.10,0.12],contrast:0.22,relief:0.003,bands:[16,3],band_strength:0.20,roughness:0.16,metallic:0.55});'
)
lines.append(
    'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {colour:surface_maps.colour,normal:surface_maps.normal,orm:surface_maps.orm});'
)
lines.append(
    'let pbr_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {mesh:assembly.mesh,topology:true,spatial_index:true,entity_iri:"https://webizen.au/scene/asset/starman-roadster-exhibit",camera_position:[7.2,3.4,5.4],camera_target:[0.0,0.82,-1.55],camera_up:[0.0,1.0,0.0],camera_fov:38.0,camera_near:0.05});'
)
lines.append(
    'let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {origin:[-2.4,-0.4,-5.6],voxel_size:0.70,grid_dims:[4,4,4],epoch_s:1732060800.0,sources:[{position:[0.0,0.85,-3.4],e_amplitude:[6.0,8.0,10.0],wavelength_nm:480.0,phase:0.0,stokes:[0.16,0.06,0.0]},{position:[-0.32,1.10,-0.16],e_amplitude:[4.0,5.0,6.0],wavelength_nm:590.0,phase:0.5,stokes:[0.10,0.04,0.0]}],dipoles:[{position:[0.0,0.88,-3.6],dipole_moment:[0.01,0.02,0.03],carrier_hz:2200000000.0,potential_v:8.0,label:"exhibit_beacon"}],constitutive:{epsilon_r:3.6,mu_r:1.01,conductivity_s_per_m:0.012,model:"made_world_starman_exhibit",label:"Heliocentric exhibit beacon EMF"}});'
)
lines.append(
    'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {emf:field_emf,axis:"z",slice_index:2,width:256,height:256,exposure:1.3});'
)
lines.append('let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {image:spectral_slice});')
lines.append(
    'let mut asset = {files:[{key:"starman-roadster-exhibit.10d",resource:assembly.container_10d},{key:"starman-roadster-exhibit-pbr.10d",resource:pbr_10d},{key:"starman-roadster-exhibit-field.emf",resource:field_emf},{key:"surface-albedo.png",resource:surface_pbr_set.colour},{key:"surface-normal.png",resource:surface_pbr_set.normal},{key:"surface-orm.png",resource:surface_pbr_set.orm},{key:"spectral-slice.png",resource:spectral_slice_png},{key:"turnaround.png",resource:assembly.turntable_png},{key:"blueprint.svg",resource:assembly.blueprint_svg}]};'
)
lines.append("")

text = "\n".join(lines) + "\n"
OUT.write_text(text, encoding="utf-8")
print(f"wrote {OUT} bytes={len(text.encode('utf-8'))} parts={len(parts)}")
