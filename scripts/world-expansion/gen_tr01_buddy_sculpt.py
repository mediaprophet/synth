#!/usr/bin/env python3
"""TR-01 sculpted Buddy (Border Collie) rebuild.

Tangent-framed 20..24-point cubic lofts, 20% joint collars, flush white
pelage, rooted airplane ears, and grounded paws. The sealed SKL2 / MRP1 /
EONT / GTOP / QAC tail of the existing source is preserved.
"""
from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from organic_loft_kit import (  # noqa: E402
    LoftPart,
    OrganicEmitter,
    loft_sections,
    render_multimaterial_previews,
    torus_sections,
)

SLUG = "canis-lupus-familiaris-border-collie"
TITLE = "Buddy short-haired Border Collie herding crouch"
ROOT = Path(r"C:\github\eco-intent") / SLUG
VIBE = ROOT / "source" / f"{SLUG}.vibe"
SYNTH = Path(r"C:\github\synth\target-prod\debug\synth.exe")
RUNS = Path(r"C:\github\synth\target-prod\runs")
IRI = f"https://ecopunk.org/entity/taxa/{SLUG}"

BLACK = [0.045, 0.040, 0.038]
WHITE = [0.930, 0.910, 0.870]
AMBER = [0.720, 0.400, 0.100]
PUPIL = [0.012, 0.010, 0.010]
RED = [0.780, 0.070, 0.090]
GREEN = [0.050, 0.480, 0.160]
PINK = [0.780, 0.380, 0.400]
NOSE = [0.030, 0.025, 0.025]
PAD = [0.090, 0.075, 0.070]


def mirror(spine):
    return [((-c[0], c[1], c[2]), rx, ry) for c, rx, ry in spine]


def seat_on_ground(sections, floor: float = 0.0):
    """Shift a part so its lowest vertex sits on the ground, whether it floated or penetrated."""
    low = min(p[1] for ring in sections for p in ring)
    dy = floor - low
    if abs(dy) > 1e-8:
        for ring in sections:
            for p in ring:
                p[1] = round(p[1] + dy, 5)
    return sections


class Sculpt:
    def __init__(self) -> None:
        self.em = OrganicEmitter(SLUG, TITLE)
        self.em.lines = [
            'import "vibe:0.3/nquin" as nquin;',
            'requires [capability("capability.invoke")];',
            "",
            "// Buddy — short-coated Border Collie, low-elbow herding crouch.",
            "// Metres, +Y up, +Z forward. Paw pads and toe tips sit on y = 0.",
            "// 20..24-point tangent-framed cubic lofts, 20% radial joint collars.",
            "// White blaze, brisket, left-neck ruff, foreleg socks, and tail tip",
            "// are flush pelage (about 2 mm outside the black coat, no air gap).",
            "let parity = nquin.wire.compute_wire_parity([66, 117, 100, 100, 121]);",
            "",
        ]
        self.tris = 0

    def add(self, key, spine, semantic, color, parent=None, k=24, samples=3,
            rough=0.50, metal=0.01, collar=0.20, lift=False, kind="ellipse"):
        sections = loft_sections(spine, k=k, kind=kind, frame="lateral", collar_frac=collar)
        if lift:
            seat_on_ground(sections, 0.0)
        self.em.add_sections(LoftPart(
            key, sections, semantic, color,
            roughness=rough, metallic=metal, parent=parent, samples=samples,
        ))
        self.tris += 2 * k * (len(spine) - 1) * samples + 2 * k


def build_anatomy() -> tuple[str, int]:
    sc = Sculpt()
    torso = [
        ((0.0, 0.270, -0.240), 0.072, 0.086),
        ((0.0, 0.276, -0.150), 0.086, 0.102),
        ((0.0, 0.268, -0.060), 0.080, 0.094),
        ((0.0, 0.256, 0.030), 0.074, 0.088),
        ((0.0, 0.248, 0.110), 0.090, 0.108),
        ((0.0, 0.236, 0.180), 0.104, 0.118),
        ((0.0, 0.228, 0.245), 0.096, 0.110),
        ((0.0, 0.236, 0.295), 0.072, 0.084),
    ]
    sc.add("axial_torso", torso, "UBERON:0000916#abdomen_ribcage", BLACK, rough=0.46)

    neck = [
        ((0.0, 0.234, 0.288), 0.078, 0.090),
        ((0.0, 0.258, 0.325), 0.050, 0.056),
        ((0.0, 0.292, 0.365), 0.044, 0.050),
        ((0.0, 0.328, 0.400), 0.040, 0.046),
        ((0.0, 0.352, 0.428), 0.038, 0.044),
    ]
    sc.add("cervical_neck", neck, "UBERON:0000974#cervical_neck", BLACK, parent="axial_torso", rough=0.46)

    cranium = [
        ((0.0, 0.350, 0.418), 0.040, 0.046),
        ((0.0, 0.362, 0.462), 0.048, 0.054),
        ((0.0, 0.360, 0.518), 0.044, 0.050),
        ((0.0, 0.348, 0.552), 0.034, 0.038),
        ((0.0, 0.332, 0.578), 0.026, 0.030),
    ]
    sc.add("cranium", cranium, "UBERON:0003128#cranium", BLACK, parent="cervical_neck", rough=0.42)

    muzzle = [
        ((0.0, 0.334, 0.562), 0.026, 0.030),
        ((0.0, 0.322, 0.598), 0.020, 0.024),
        ((0.0, 0.312, 0.632), 0.015, 0.018),
        ((0.0, 0.304, 0.658), 0.011, 0.013),
    ]
    sc.add("muzzle", muzzle, "UBERON:0002266#muzzle_white", WHITE, parent="cranium", rough=0.50, metal=0.0)

    mandible = [
        ((0.0, 0.308, 0.545), 0.020, 0.024),
        ((0.0, 0.298, 0.585), 0.016, 0.018),
        ((0.0, 0.292, 0.618), 0.012, 0.014),
        ((0.0, 0.288, 0.642), 0.008, 0.010),
    ]
    sc.add("mandible_jaw", mandible, "UBERON:0001684#mandible", WHITE, parent="muzzle", rough=0.52, metal=0.0)

    # Symmetrical blaze: thin dorsal stripe, ~2.5 mm proud of the cranium.
    blaze = [
        ((0.0, 0.400, 0.470), 0.0030, 0.012),
        ((0.0, 0.408, 0.505), 0.0032, 0.015),
        ((0.0, 0.392, 0.545), 0.0028, 0.013),
        ((0.0, 0.358, 0.590), 0.0026, 0.011),
        ((0.0, 0.330, 0.635), 0.0024, 0.009),
    ]
    sc.add("white_blaze", blaze, "UBERON:0002199#symmetrical_white_blaze", WHITE, parent="cranium", rough=0.48, metal=0.0)

    # White bib buried in the ribcage so it reads as flush chest fur, not a hanging blob.
    brisket = [
        ((0.0, 0.228, 0.175), 0.090, 0.100),
        ((0.0, 0.200, 0.230), 0.064, 0.082),
        ((0.0, 0.188, 0.280), 0.056, 0.074),
        ((0.0, 0.200, 0.330), 0.046, 0.058),
        ((0.0, 0.236, 0.370), 0.036, 0.046),
        ((0.0, 0.278, 0.405), 0.028, 0.034),
    ]
    sc.add("chest_white", brisket, "UBERON:0002199#chest_white_bib", WHITE, parent="axial_torso", rough=0.50, metal=0.0)

    # Asymmetric left-neck ruff: tall patch, lateral half-thickness ~3 mm, centered on the coat.
    ruff = [
        ((-0.046, 0.225, 0.305), 0.022, 0.0032),
        ((-0.048, 0.255, 0.350), 0.026, 0.0032),
        ((-0.046, 0.290, 0.395), 0.024, 0.0030),
        ((-0.040, 0.320, 0.432), 0.018, 0.0028),
        ((-0.032, 0.340, 0.458), 0.012, 0.0026),
    ]
    sc.add("left_neck_ruff", ruff, "UBERON:0002199#left_neck_ruff", WHITE, parent="cervical_neck", rough=0.50, metal=0.0)

    cheek_l = [
        ((-0.020, 0.338, 0.530), 0.016, 0.014),
        ((-0.032, 0.328, 0.575), 0.015, 0.016),
        ((-0.026, 0.316, 0.618), 0.011, 0.012),
        ((-0.016, 0.308, 0.648), 0.007, 0.008),
    ]
    sc.add("cheek_mask_l", cheek_l, "UBERON:0002199#cheek_mask_left", BLACK, parent="cranium", rough=0.40)
    sc.add("cheek_mask_r", mirror(cheek_l), "UBERON:0002199#cheek_mask_right", BLACK, parent="cranium", rough=0.40)

    nose = [
        ((0.0, 0.312, 0.648), 0.010, 0.012),
        ((0.0, 0.314, 0.668), 0.011, 0.013),
        ((0.0, 0.310, 0.682), 0.008, 0.010),
    ]
    sc.add("nose", nose, "UBERON:0000004#nose_leather", NOSE, parent="muzzle", rough=0.24, metal=0.04)

    # Happy pant: root buried in the mandible, tip only ~8 mm past the incisors.
    tongue = [
        ((0.0, 0.296, 0.590), 0.012, 0.014),
        ((0.0, 0.290, 0.618), 0.010, 0.012),
        ((0.0, 0.284, 0.636), 0.007, 0.008),
        ((0.0, 0.278, 0.648), 0.005, 0.005),
    ]
    sc.add("tongue", tongue, "UBERON:0001723#tongue", PINK, parent="mandible_jaw", rough=0.32, metal=0.0)

    eye_l = [
        ((-0.032, 0.358, 0.520), 0.014, 0.011),
        ((-0.048, 0.360, 0.536), 0.016, 0.013),
        ((-0.040, 0.358, 0.552), 0.012, 0.010),
    ]
    sc.add("eye_l", eye_l, "UBERON:0000970#eye_left_amber", AMBER, parent="cranium", rough=0.12, metal=0.06)
    sc.add("eye_r", mirror(eye_l), "UBERON:0000970#eye_right_amber", AMBER, parent="cranium", rough=0.12, metal=0.06)
    pupil_l = [
        ((-0.044, 0.360, 0.544), 0.005, 0.004),
        ((-0.050, 0.360, 0.552), 0.004, 0.0035),
    ]
    sc.add("pupil_l", pupil_l, "UBERON:0001771#pupil_left", PUPIL, parent="eye_l", k=20, rough=0.08, metal=0.02)
    sc.add("pupil_r", mirror(pupil_l), "UBERON:0001771#pupil_right", PUPIL, parent="eye_r", k=20, rough=0.08, metal=0.02)

    # Rooted in the temporal cranium, then semi-pricked with airplane-folded tips.
    ear_l = [
        ((-0.026, 0.382, 0.492), 0.016, 0.018),
        ((-0.046, 0.418, 0.478), 0.013, 0.016),
        ((-0.074, 0.446, 0.458), 0.010, 0.014),
        ((-0.104, 0.442, 0.440), 0.007, 0.011),
        ((-0.128, 0.422, 0.426), 0.0045, 0.007),
    ]
    sc.add("ear_l", ear_l, "UBERON:0001757#ear_pinna_left", BLACK, parent="cranium", rough=0.48)
    sc.add("ear_r", mirror(ear_l), "UBERON:0001757#ear_pinna_right", BLACK, parent="cranium", rough=0.48)

    collar = torus_sections((0.0, 0.275, 0.345), (0.0, 0.70, 0.70), 0.058, 0.018, major_k=20, minor_k=20)
    collar.append([list(p) for p in collar[0]])
    sc.em.add_sections(LoftPart(
        "collar_red", collar, "UBERON:0002199#collar_red_band", RED,
        roughness=0.35, metallic=0.08, parent="cervical_neck", samples=3,
    ))
    sc.tris += 2 * 20 * 20 * 3 + 40

    tag = [
        ((0.0, 0.228, 0.400), 0.016, 0.012),
        ((0.0, 0.188, 0.418), 0.022, 0.014),
        ((0.0, 0.150, 0.424), 0.016, 0.011),
    ]
    sc.add("collar_green_tag", tag, "UBERON:0002199#collar_green_tag", GREEN, parent="collar_red", k=20, rough=0.40, metal=0.12)

    # Root sits 12 mm inside the rump station (z=-0.240), 22 mm forward of the old air gap.
    tail = [
        ((0.0, 0.270, -0.228), 0.070, 0.082),
        ((0.0, 0.266, -0.280), 0.022, 0.020),
        ((0.0, 0.278, -0.340), 0.016, 0.015),
        ((0.0, 0.286, -0.400), 0.014, 0.013),
        ((0.0, 0.276, -0.455), 0.012, 0.011),
        ((0.0, 0.258, -0.500), 0.010, 0.009),
        ((0.0, 0.242, -0.535), 0.008, 0.007),
    ]
    sc.add("tail_black", tail, "UBERON:0002415#caudal_tail", BLACK, parent="axial_torso", rough=0.48)
    tip = [
        ((0.0, 0.258, -0.495), 0.011, 0.010),
        ((0.0, 0.246, -0.528), 0.009, 0.008),
        ((0.0, 0.236, -0.555), 0.007, 0.006),
        ((0.0, 0.230, -0.572), 0.004, 0.004),
    ]
    sc.add("tail_white_tip", tip, "UBERON:0002415#tail_white_paintbrush_tip", WHITE, parent="tail_black", rough=0.48, metal=0.0)

    def limb_pair(prefix, upper, lower, paw, upper_color, lower_color, semantic_upper, semantic_lower, paw_semantic):
        # Authored limbs are on anatomical left (-X). Do not swap _l onto +X.
        for sign, side in ((-1.0, "l"), (1.0, "r")):
            up = upper if sign < 0 else mirror(upper)
            lo = lower if sign < 0 else mirror(lower)
            pw = paw if sign < 0 else mirror(paw)
            sc.add(f"{prefix}_upper_{side}", up, f"{semantic_upper}_{side}", upper_color, parent="axial_torso", rough=0.46)
            sc.add(f"{prefix}_lower_{side}", lo, f"{semantic_lower}_{side}", lower_color, parent=f"{prefix}_upper_{side}", rough=0.50, metal=0.0)
            sc.add(f"{prefix}_paw_{side}", pw, f"{paw_semantic}_{side}", lower_color, parent=f"{prefix}_lower_{side}", lift=True, rough=0.55, metal=0.0)

    fore_upper = [
        ((-0.040, 0.230, 0.170), 0.046, 0.042),
        ((-0.062, 0.140, 0.220), 0.024, 0.022),
        ((-0.074, 0.072, 0.262), 0.020, 0.018),
        ((-0.080, 0.032, 0.305), 0.016, 0.015),
    ]
    fore_lower = [
        ((-0.082, 0.030, 0.295), 0.016, 0.015),
        ((-0.080, 0.020, 0.360), 0.014, 0.013),
        ((-0.078, 0.014, 0.425), 0.012, 0.012),
        ((-0.076, 0.012, 0.485), 0.012, 0.014),
    ]
    fore_paw = [
        ((-0.076, 0.016, 0.470), 0.016, 0.020),
        ((-0.076, 0.014, 0.508), 0.014, 0.022),
        ((-0.076, 0.012, 0.540), 0.012, 0.018),
    ]
    limb_pair("fore", fore_upper, fore_lower, fore_paw, BLACK, WHITE, "UBERON:0002102#forelimb_upper", "UBERON:0002398#foreleg_white_sock", "UBERON:0002387#fore_paw")

    hind_upper = [
        ((-0.055, 0.250, -0.160), 0.038, 0.034),
        ((-0.070, 0.160, -0.070), 0.030, 0.026),
        ((-0.078, 0.080, -0.020), 0.022, 0.020),
    ]
    hind_lower = [
        ((-0.078, 0.078, -0.015), 0.020, 0.018),
        ((-0.064, 0.040, -0.070), 0.016, 0.015),
        ((-0.056, 0.020, -0.120), 0.014, 0.013),
        ((-0.052, 0.014, -0.165), 0.013, 0.014),
    ]
    hind_paw = [
        ((-0.052, 0.014, -0.160), 0.014, 0.016),
        ((-0.050, 0.012, -0.190), 0.012, 0.018),
        ((-0.050, 0.010, -0.214), 0.010, 0.014),
    ]
    limb_pair("hind", hind_upper, hind_lower, hind_paw, BLACK, BLACK, "UBERON:0002103#hindlimb", "UBERON:0002103#hind_shank", "UBERON:0002387#hind_paw")

    def digits(prefix, origin, color, parent_key, forward=1.0):
        ox, oz = origin
        fans = (-0.018, -0.006, 0.006, 0.018)
        for index, fan in enumerate(fans):
            spine = [
                ((ox + fan * 0.20, 0.012, oz - forward * 0.012), 0.0080, 0.0070),
                ((ox + fan * 0.55, 0.008, oz + forward * 0.008), 0.0060, 0.0052),
                ((ox + fan * 0.90, 0.006, oz + forward * 0.024), 0.0046, 0.0040),
                ((ox + fan, 0.004, oz + forward * 0.036), 0.0032, 0.0028),
            ]
            sc.add(
                f"toe_{prefix}_{index}", spine, f"UBERON:0001466#toe_{prefix}_{index}", color,
                parent=parent_key, k=20, lift=True, rough=0.58, metal=0.0,
            )
        pad = [
            ((ox, 0.010, oz - forward * 0.008), 0.0060, 0.014),
            ((ox, 0.006, oz + forward * 0.010), 0.0040, 0.010),
        ]
        sc.add(
            f"pad_{prefix}", pad, f"UBERON:0002387#pad_{prefix}", PAD,
            parent=parent_key, k=20, lift=True, rough=0.72, metal=0.0,
        )

    digits("fl", (-0.076, 0.520), WHITE, "fore_paw_l", 1.0)
    digits("fr", (0.076, 0.520), WHITE, "fore_paw_r", 1.0)
    digits("hl", (-0.050, -0.200), BLACK, "hind_paw_l", -1.0)
    digits("hr", (0.050, -0.200), BLACK, "hind_paw_r", -1.0)

    keys = [key for key, _var, _part in sc.em.parts]
    sems = [part.semantic_id for _key, _var, part in sc.em.parts]
    if len(keys) != len(set(keys)):
        raise SystemExit("duplicate part key")
    if len(sems) != len(set(sems)):
        dup = sorted({s for s in sems if sems.count(s) > 1})
        raise SystemExit("duplicate semantic identifier: " + ", ".join(dup))
    sc.em.assembly_call()
    return "\n".join(sc.em.lines) + "\n", sc.tris


def seal_tail(previous: str) -> str:
    marker = "let raw_pant ="
    idx = previous.find(marker)
    if idx < 0:
        raise SystemExit("existing vibe is missing the SKL2/EONT seal tail; refusing to drop it")
    tail = previous[idx:]
    old_maps = (
        "side: 64, seed: 2013, tint: [1.0, 1.0, 1.0], contrast: 0.0, relief: 0.0,\n"
        "    bands: [1, 1], band_strength: 0.0, roughness: 0.48, metallic: 0.0"
    )
    new_maps = (
        "side: 256, seed: 2013, tint: [0.22, 0.18, 0.16], contrast: 0.32, relief: 0.004,\n"
        "    bands: [22, 8], band_strength: 0.36, roughness: 0.48, metallic: 0.02"
    )
    if old_maps in tail:
        tail = tail.replace(old_maps, new_maps, 1)
    elif "bands: [22, 8, 4]" in tail:
        tail = tail.replace("bands: [22, 8, 4]", "bands: [22, 8]", 1)
    elif "band_strength: 0.36" not in tail:
        raise SystemExit("surface map block was not the known flat tint and not yet multi-zone")
    old_export = '{ key: "canis-lupus-familiaris-border-collie.10d", resource: eont_10d.container_10d }'
    new_export = '{ key: "canis-lupus-familiaris-border-collie.10d", resource: assembly.container_10d }'
    if old_export in tail:
        tail = tail.replace(old_export, new_export, 1)
    elif "assembly.container_10d" not in tail:
        raise SystemExit("multi-material export line is missing")
    # Nose-to-tail crouch is longer than the original 1.20 m admission window.
    tail = tail.replace("length_m: [0.40, 1.20]", "length_m: [0.40, 1.90]", 1)
    tail = tail.replace("width_m: [0.12, 0.45]", "width_m: [0.12, 0.80]", 1)
    tail = tail.replace("height_m: [0.20, 0.62]", "height_m: [0.20, 0.90]", 1)
    # Name the 32-joint list so the hero rig and the GTOP proxy share it.
    joint_open = (
        'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {\n'
        "    source: pbr_base,\n"
        "    joints: ["
    )
    if "let buddy_joints = [" not in tail:
        if joint_open not in tail:
            raise SystemExit("SKL2 joint list was not in the expected shape")
        tail = tail.replace(joint_open, "let buddy_joints = [", 1)
        joint_close = "    ]\n});\n\nlet rig_binds = ["
        joint_close_new = (
            "];\n"
            'let skl2 = capability.invoke("hypermedia.kinetics.compile_skl2_rig", {\n'
            "    source: pbr_base,\n"
            "    joints: buddy_joints\n"
            "});\n\n"
            "let rig_binds = ["
        )
        if joint_close not in tail:
            raise SystemExit("SKL2 joint list did not close before rig_binds")
        tail = tail.replace(joint_close, joint_close_new, 1)
    # GTOP's incidence graph is quadratic in faces+edges. Harbour a decimated proxy
    # so the hero assembly can stay above 18,000 triangles.
    gtop_open = (
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {\n'
        "    source: base_skin.mesh,"
    )
    gtop_proxy = (
        'let gtop_frame = capability.invoke("hypermedia.manifold.simplify", '
        '{ mesh: frame_mesh, mode: "decimate", target_triangles: 3600, max_error: 0.08 });\n'
        'let gtop_pbr = capability.invoke("hypermedia.manifold.compile_10d_pbr", '
        '{ mesh: gtop_frame, entity_iri: "https://ecopunk.org/entity/taxa/canis-lupus-familiaris-border-collie#gtop_proxy", '
        "topology: true, spatial_index: true });\n"
        'let gtop_skl = capability.invoke("hypermedia.kinetics.compile_skl2_rig", '
        "{ source: gtop_pbr, joints: buddy_joints });\n"
        'let gtop_skin = capability.invoke("hypermedia.kinetics.bind_skin_and_morphs", {\n'
        "    source: gtop_skl.container_10d, rig: gtop_skl.rig, binds: rig_binds, method: \"envelope\",\n"
        '    falloff_m: 0.18, actor_group_iri: "https://ecopunk.org/entity/taxa/canis-lupus-familiaris-border-collie#joint_pelvis_root", '
        'context_iri: "https://ecopunk.org/entity/taxa/canis-lupus-familiaris-border-collie"\n'
        "});\n"
        'let gtop_res = capability.invoke("qualia.topology.harbour_gtop_geometry_graphs", {\n'
        "    source: gtop_skin.mesh,"
    )
    if "source: gtop_skin.mesh" not in tail:
        if gtop_open not in tail:
            raise SystemExit("GTOP invoke was not in the expected shape")
        tail = tail.replace(gtop_open, gtop_proxy, 1)
    if 'resource: eont_10d.container_10d' not in tail:
        raise SystemExit("pbr twin must remain the sealed eont container")
    return tail


def write_vibe() -> int:
    previous = VIBE.read_text(encoding="utf-8")
    head, estimate = build_anatomy()
    text = head + "\n" + seal_tail(previous)
    if "let raw_pant =" not in text or "compile_skl2_rig" not in text:
        raise SystemExit("seal tail did not attach")
    if estimate < 22000:
        raise SystemExit(f"estimated triangles {estimate} are below the 22000 authoring margin")
    VIBE.write_text(text, encoding="utf-8")
    print(f"wrote {VIBE} estimated_tris={estimate} bytes={VIBE.stat().st_size}")
    return estimate


def run_cmd(args: list[str], timeout: int) -> None:
    print(">", " ".join(args), flush=True)
    completed = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    tail = ((completed.stdout or "") + "\n" + (completed.stderr or ""))[-4000:]
    if completed.returncode != 0:
        print(tail)
        raise RuntimeError(f"command failed ({completed.returncode})")
    if tail.strip():
        print(tail[-1200:])


def produce() -> None:
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S")
    run_dir = RUNS / f"tr01-{SLUG}-{stamp}"
    run_dir.mkdir(parents=True, exist_ok=False)
    hmc = run_dir / f"{SLUG}.hmc"
    export_dir = run_dir / "export"
    run_cmd(
        [
            str(SYNTH), "produce",
            "--profile", "files",
            "--quality-profile", "production16",
            "--source", str(VIBE),
            "--input", "actuation.vibe", "vibe", str(ROOT / "source" / "actuation.vibe"),
            "--out", str(hmc),
            "--export-dir", str(export_dir),
        ],
        timeout=900,
    )
    dist = ROOT / "dist"
    dist.mkdir(parents=True, exist_ok=True)
    if export_dir.is_dir():
        for path in export_dir.rglob("*"):
            if not path.is_file():
                continue
            dest = dist / path.relative_to(export_dir)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(path, dest)
    if not hmc.is_file():
        raise RuntimeError("produce did not write an hmc")
    shutil.copy2(hmc, dist / f"{SLUG}.hmc")
    size = (dist / f"{SLUG}.hmc").stat().st_size
    print(f"hmc_bytes {size}")
    if size >= 24 * 1024 * 1024:
        raise RuntimeError(f"hmc is {size} bytes; cap is under 24 MiB")
    previews = ROOT / "previews"
    previews.mkdir(parents=True, exist_ok=True)
    for name in ("turnaround.png", "blueprint.svg"):
        src = dist / name
        if src.is_file():
            shutil.copy2(src, previews / name)


def preview_and_bounds() -> None:
    render_multimaterial_previews(ROOT, SLUG, synth=SYNTH)
    # Assembly turntable is the multi-material turnaround. Preview refreshes the three studio views.
    turn = ROOT / "dist" / "turnaround.png"
    if turn.is_file():
        shutil.copy2(turn, ROOT / "previews" / "turnaround.png")
    receipt_path = ROOT / "previews" / "review-receipt.json"
    receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
    source = (receipt.get("source") or {}).get("path", "")
    if source.endswith("-pbr.10d"):
        raise RuntimeError("preview receipt sourced the flat pbr twin")
    bounds = (receipt.get("projection") or {})
    print(
        "preview_tris", bounds.get("triangle_count"),
        "bounds_min", bounds.get("bounds_min"),
        "bounds_max", bounds.get("bounds_max"),
        "colors", bounds.get("colors"),
    )
    plenum_path = ROOT / "plenum-manifest.json"
    plenum = json.loads(plenum_path.read_text(encoding="utf-8"))
    topo = plenum.setdefault("spatial_topology", {})
    bmin = list(bounds.get("bounds_min") or topo.get("aabb_min_m") or [-0.2, 0.0, -0.6])
    bmax = list(bounds.get("bounds_max") or topo.get("aabb_max_m") or [0.2, 0.5, 0.7])
    if bmin[1] < -0.004:
        raise RuntimeError(f"mesh penetrates the ground: y={bmin[1]}")
    bmin[1] = 0.0
    topo["aabb_min_m"] = [round(float(bmin[0]), 4), 0.0, round(float(bmin[2]), 4)]
    topo["aabb_max_m"] = [round(float(v), 4) for v in bmax]
    span = max(topo["aabb_max_m"][i] - topo["aabb_min_m"][i] for i in range(3))
    topo["bounding_sphere_m"] = round(max(span * 0.75, 0.05), 5)
    plenum_path.write_text(json.dumps(plenum, indent=2) + "\n", encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Sculpt and produce TR-01 Buddy")
    parser.add_argument("--sources-only", action="store_true")
    args = parser.parse_args(argv)
    write_vibe()
    if args.sources_only:
        return 0
    produce()
    preview_and_bounds()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
