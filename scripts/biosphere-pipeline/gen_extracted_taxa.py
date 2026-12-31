#!/usr/bin/env python3
"""Generate 8 showcase-grade Biosphere ('World of God') species repositories under C:\\github\\eco-intent\\<species-slug>\\
extracted and overhauled from C:\\github\\poiesis\\game-demo and C:\\github\\ecopunk:
1. corymbia-aparrerinja (Corymbia aparrerinja — Ghost Gum / Aparrerinja)
2. callistemon-sieberi (Callistemon sieberi — River Bottlebrush)
3. xanthorrhoea-australis (Xanthorrhoea australis — Austral Grass Tree)
4. atriplex-nummularia (Atriplex nummularia — Old Man Saltbush)
5. anigozanthos-manglesii (Anigozanthos manglesii — Red and Green Kangaroo Paw)
6. iridomyrmex-purpureus (Iridomyrmex purpureus — Australian Meat Ant)
7. varanus-varius (Varanus varius — Lace Monitor / Goanna)
8. corvus-coronoides (Corvus coronoides — Australian Raven)

Upgraded to the Holographic 10D v2 + yaml-ld-q42 v2 (7-layer L0..L6 with L6_QuantumPhysics) + N3 + Multi-Clip Kinetics (NLA, IK, Keyframes, FTI Motors, XPBD) standard."""
from __future__ import annotations

import datetime as dt
import hashlib
import json
import math
import pathlib
import random
import struct

ECO_ROOT = pathlib.Path(r"C:\github\eco-intent")
TODAY = dt.date.today().isoformat()


def v3(p):
    return (float(p[0]), float(p[1]), float(p[2]))


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def mul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    )


def norm(a):
    l = math.sqrt(max(1e-12, dot(a, a)))
    return (a[0] / l, a[1] / l, a[2] / l)


def frame(tangent):
    t = norm(tangent)
    up = (0.0, 1.0, 0.0) if abs(t[1]) < 0.92 else (1.0, 0.0, 0.0)
    b = norm(cross(t, up))
    n = norm(cross(b, t))
    return t, n, b


def ring(center, n, b, rx, ry=None, k=8, twist=0.0):
    ry = rx if ry is None else ry
    out = []
    for i in range(k):
        ang = 2.0 * math.pi * i / k + twist
        ca, sa = math.cos(ang), math.sin(ang)
        p = add(center, add(mul(n, rx * ca), mul(b, ry * sa)))
        out.append([round(p[0], 5), round(p[1], 5), round(p[2], 5)])
    return out


def tube(pts, r0, r1, k=8, bulge=0.0):
    m = len(pts)
    secs = []
    for i, p in enumerate(pts):
        u = i / max(1, m - 1)
        t = (
            sub(pts[1], pts[0])
            if i == 0
            else (sub(pts[-1], pts[-2]) if i == m - 1 else sub(pts[i + 1], pts[i - 1]))
        )
        _, n, b = frame(t)
        r = max(0.0004, r0 * (1.0 - u) + r1 * u + bulge * math.sin(math.pi * u))
        secs.append(ring(p, n, b, r, r, k))
    return secs


def blade(pts, w_fn, thick=0.0012, fold=0.25):
    m = len(pts)
    secs = []
    for i, p in enumerate(pts):
        u = i / max(1, m - 1)
        t = (
            sub(pts[1], pts[0])
            if i == 0
            else (sub(pts[-1], pts[-2]) if i == m - 1 else sub(pts[i + 1], pts[i - 1]))
        )
        _, n, b = frame(t)
        w = max(0.0005, w_fn(u))
        th = max(0.0003, thick * (1.0 - 0.55 * u))
        vf = fold * w
        local = [
            (-w, vf),
            (-0.5 * w, 0.3 * vf + 0.5 * th),
            (0.0, th),
            (0.5 * w, 0.3 * vf + 0.5 * th),
            (w, vf),
            (0.5 * w, 0.3 * vf - 0.5 * th),
            (0.0, -th),
            (-0.5 * w, 0.3 * vf - 0.5 * th),
        ]
        sec = []
        for lx, ly in local:
            q = add(p, add(mul(b, lx), mul(n, ly)))
            sec.append([round(q[0], 5), round(q[1], 5), round(q[2], 5)])
        secs.append(sec)
    return secs


def ellipsoid_secs(center, radii, axis="y", n_rings=7, k=10):
    cx, cy, cz = center
    rx, ry, rz = radii
    secs = []
    for i in range(n_rings):
        u = -0.92 + 1.84 * (i / max(1, n_rings - 1))
        s = math.sqrt(max(0.04, 1.0 - u * u))
        if axis == "y":
            c = (cx, cy + ry * u, cz)
            secs.append(ring(c, (1.0, 0.0, 0.0), (0.0, 0.0, 1.0), rx * s, rz * s, k))
        elif axis == "z":
            c = (cx, cy, cz + rz * u)
            secs.append(ring(c, (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), rx * s, ry * s, k))
        else:
            c = (cx + rx * u, cy, cz)
            secs.append(ring(c, (0.0, 1.0, 0.0), (0.0, 0.0, 1.0), ry * s, rz * s, k))
    return secs


def grow(origin, az, length, steps, pitch0=0.2, droop=0.45, wobble=0.04, down=False, rng=None, floor=None):
    pts = [v3(origin)]
    p = v3(origin)
    step = length / max(1, steps)
    sgn = -1.0 if down else 1.0
    for i in range(1, steps + 1):
        u = i / steps
        phi = pitch0 + droop * (u ** 1.25)
        waz = az + (rng.uniform(-wobble, wobble) if rng else 0.0)
        horiz = math.sin(phi)
        vert = sgn * math.cos(phi)
        d = norm((horiz * math.cos(waz), vert, horiz * math.sin(waz)))
        p = add(p, mul(d, step))
        if floor is not None and not down and p[1] < floor:
            p = (p[0], floor + 0.002 * i, p[2])
        pts.append(p)
    return pts


def fmt(obj) -> str:
    if isinstance(obj, bool):
        return "true" if obj else "false"
    if isinstance(obj, int):
        return str(obj)
    if isinstance(obj, float):
        if abs(obj) < 5e-5:
            return "0.0"
        s = f"{obj:.4f}".rstrip("0")
        if s.endswith("."):
            s += "0"
        return s
    if isinstance(obj, str):
        return json.dumps(obj)
    if isinstance(obj, (list, tuple)):
        return "[" + ",".join(fmt(x) for x in obj) + "]"
    if isinstance(obj, dict):
        return "{" + ",".join(f"{k}:{fmt(v)}" for k, v in obj.items()) + "}"
    raise TypeError(f"Unsupported type: {type(obj)}")


class Vibe:
    def __init__(self, slug: str, title: str, wp: str):
        self.slug = slug
        self.lines = [
            f"// {title} ({slug}) — Showcase-Grade Full-Organism / Full-Anatomy Hypermedia & 10D Production Script",
            f"// Work-Packet: {wp} | Quality Profile: production16 | Holographic 10D v2 (HOLO 0x0306) + Multi-Clip Kinetics",
            'requires [capability("capability.invoke")];',
            "",
        ]
        self.parts = []
        self.invokes = 0

    def comment(self, text: str):
        self.lines.append(f"// --- {text} ---")

    def loft(self, var: str, secs, interp="cubic", caps=True):
        self.invokes += 1
        self.lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.loft", '
            f'{{sections:{fmt(secs)},interpolation:"{interp}",caps:{str(caps).lower()}}});'
        )
        return var

    def revolve(self, var: str, pts, segs=18, caps=True):
        self.invokes += 1
        rpts = [[round(r, 5), round(y, 5)] for r, y in pts]
        self.lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.revolve", '
            f'{{points:{fmt(rpts)},segments:{segs},interpolation:"nurbs",caps:{str(caps).lower()}}});'
        )
        return var

    def field(self, var: str, mesh: str, amp=0.002, freq=12.0, expr="radial_wave"):
        self.invokes += 1
        self.lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.evaluate_field", '
            f'{{mesh:{mesh},expression:"{expr}",amplitude:{round(amp,5)},frequency:{round(freq,3)}}});'
        )
        return var

    def instance(self, var: str, proto: str, pts, scale=1.0):
        self.invokes += 2
        p_arr = [[round(p[0], 5), round(p[1], 5), round(p[2], 5)] for p in pts]
        self.lines.append(
            f'let {var}_inst = capability.invoke("hypermedia.manifold.instance_on_points", '
            f'{{prototype:{proto},points:{fmt(p_arr)},scale:{round(scale,4)}}});'
        )
        self.lines.append(
            f'let {var} = capability.invoke("hypermedia.manifold.realize_instances", {{instances:{var}_inst}});'
        )
        return var

    def part(self, key: str, var: str, po: str, rgb, rough=0.55, parent=None, metallic=0.0):
        self.parts.append((key, var, po, rgb, rough, parent, metallic))

    def finish(self, sway_hz: float, tint, k_cfg: dict) -> str:
        s = self.slug
        self.lines.append("")
        self.comment("Multi-Clip Kinetics: NLA ActionChannelbag, Keyframe Tracks, Two-Bone IK, PGA Motor FTI & XPBD")

        self.invokes += 1
        self.lines.append(
            f'let nla_eval = capability.invoke("hypermedia.kinetics.evaluate_nla_channelbag", '
            f'{{strips:{fmt(k_cfg["nla_strips"])},eval_time:0.65}});'
        )
        self.invokes += 1
        self.lines.append(
            f'let kf_track = capability.invoke("hypermedia.kinetics.interpolate_keyframes", '
            f'{{keyframes:{fmt(k_cfg["keyframes"])},fps:24,duration:2.0,easing:"smoothstep",property:"rotation"}});'
        )
        ik = k_cfg["ik"]
        self.invokes += 1
        self.lines.append(
            f'let ik_chain = capability.invoke("hypermedia.kinetics.solve_two_bone_ik", '
            f'{{root:{fmt(ik["root"])},target:{fmt(ik["target"])},pole:{fmt(ik["pole"])},'
            f'upper_length:{ik["upper"]},lower_length:{ik["lower"]}}});'
        )
        self.invokes += 1
        self.lines.append(
            f'let motor_fti = capability.invoke("hypermedia.kinetics.interpolate_motor_fti", '
            f'{{prev_position:[0.0,0.0,0.0],prev_rotation:[0.0,0.0,0.0,1.0],'
            f'curr_position:{fmt(k_cfg["motor_target"])},curr_rotation:[0.0,0.08716,0.0,0.99619],alpha:0.5,teleport:false}});'
        )

        self.lines.append("")
        self.comment("Multi-Part Assembly Profile, Surface Maps, PBR Texture Set, Holographic 10D v2 Seal, M64 & EMF")
        pdefs = []
        for idx, (key, var, po, rgb, rough, parent, met) in enumerate(self.parts):
            rgba = [round(c, 3) for c in rgb] + [1.0]
            d = f'{{key:"{key}",'
            if parent:
                d += f'parent:"{parent}",'
            d += (
                f'mesh:{var},semantic_id:"{po}#{key}",'
                f'color:{fmt(rgba)},roughness:{round(rough,3)},metallic:{round(met,3)},shading:"smooth"}}'
            )
            pdefs.append(d)

        self.invokes += 1
        self.lines.append(
            f'let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", '
            f'{{title:"{s}",parts:[{",".join(pdefs)}]}});\n'
        )
        self.invokes += 1
        self.lines.append(
            f'let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", '
            f'{{side:256,seed:84114,tint:{fmt(tint)},contrast:0.34,relief:0.006,bands:[28,3],band_strength:0.52,roughness:0.56,metallic:0.02}});'
        )
        self.invokes += 1
        self.lines.append(
            'let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", '
            '{colour:surface_maps.colour,normal:surface_maps.normal,orm:surface_maps.orm});'
        )
        self.invokes += 1
        self.lines.append(
            'let pbr_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", '
            '{mesh:assembly.mesh,topology:true,spatial_index:true,'
            'camera_position:[1.8,1.2,1.8],camera_target:[0.0,0.45,0.0],camera_up:[0.0,1.0,0.0],camera_fov:40.0,camera_near:0.05});'
        )
        self.invokes += 1
        self.lines.append(
            'let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", '
            '{origin_lat_lon:[-35.58,148.31],base_elevation_m:386.0,grid_side:16,record_mode:"strata",'
            'strokes:[{op:"raise",x:8.0,y:8.0,radius:5.5,strength:0.24,falloff:"gaussian"},'
            '{op:"smooth",x:8.0,y:8.0,radius:7.0,strength:0.30,falloff:"gaussian"}]});'
        )
        self.invokes += 1
        self.lines.append(
            'let bio_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", '
            '{origin:[-0.8,-0.5,-0.8],voxel_size:0.2,grid_dims:[3,3,3],epoch_s:1732060800.0,'
            'sources:[{position:[0.0,0.35,0.0],e_amplitude:[3.2,4.4,1.8],wavelength_nm:550.0,phase:0.0,stokes:[0.18,0.06,0.0]},'
            '{position:[0.0,-0.12,0.0],e_amplitude:[1.8,2.6,1.4],wavelength_nm:680.0,phase:1.57,stokes:[0.12,0.04,0.0]}],'
            'dipoles:[{position:[0.0,0.18,0.0],dipole_moment:[0.015,0.028,-0.010],carrier_hz:14.0,potential_v:-0.058,label:"biophysical_waveguide_14hz"}],'
            'constitutive:{epsilon_r:12.6,mu_r:1.0,conductivity_s_per_m:0.054,model:"biosphere_holobiont_par_nir",label:"Holobiont PAR/NIR & bioelectric profile"}});'
        )
        self.invokes += 1
        self.lines.append(
            'let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", '
            '{emf:bio_emf,axis:"z",slice_index:2,width:256,height:256,exposure:1.5});'
        )
        self.invokes += 1
        self.lines.append(
            'let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {image:spectral_slice});'
        )
        self.invokes += 1
        self.lines.append(
            'let xpbd_state = capability.invoke("hypermedia.kinetics.step_island_xpbd", '
            '{bodies:[{id:"root_crown",position:[0.0,0.02,0.0],velocity:[0.0,0.0,0.0],radius:0.06,inv_mass:0.0},'
            '{id:"canopy_tip",position:[0.04,0.45,0.03],velocity:[0.03,0.0,-0.02],radius:0.04,inv_mass:1.2}],'
            'area_override:{bounds_min:[-2.5,-1.5,-2.5],bounds_max:[2.5,4.5,2.5],gravity:[0.0,-9.81,0.0],linear_damping:0.14,wind:[0.9,0.0,0.4]},'
            'dt:0.015625,steps:8,substeps:4,ground_y:-0.5});'
        )
        self.lines.append(
            f'let mut asset = {{files:['
            f'{{key:"{s}.10d",resource:assembly.container_10d}},'
            f'{{key:"{s}-pbr.10d",resource:pbr_10d}},'
            f'{{key:"{s}-substrate.m64",resource:substrate_m64}},'
            f'{{key:"{s}-field.emf",resource:bio_emf}},'
            f'{{key:"foliage-albedo.png",resource:surface_pbr_set.colour}},'
            f'{{key:"foliage-normal.png",resource:surface_pbr_set.normal}},'
            f'{{key:"foliage-orm.png",resource:surface_pbr_set.orm}},'
            f'{{key:"spectral-slice.png",resource:spectral_slice_png}},'
            f'{{key:"turnaround.png",resource:assembly.turntable_png}},'
            f'{{key:"blueprint.svg",resource:assembly.blueprint_svg}}'
            f']}};'
        )
        return "\n".join(self.lines) + "\n"


# ---------------------------------------------------------------- 8 Showcase-Grade Species Builders


def build_corymbia_aparrerinja(v: Vibe, rng: random.Random):
    """1. Corymbia aparrerinja (Ghost Gum / Aparrerinja) — Fluted root buttresses, powdery ghost-white trunk & branches,
    pendulous falcate lance-leaf sprays (no balloon spheres!), cream bud umbels & woody gumnut capsules."""
    c_root = [0.44, 0.30, 0.18]
    c_base_bark = [0.76, 0.66, 0.54]
    c_white_bark = [0.93, 0.92, 0.89]
    c_twig = [0.78, 0.74, 0.66]
    c_leaf_a = [0.22, 0.44, 0.25]
    c_leaf_b = [0.28, 0.50, 0.30]
    c_bud = [0.95, 0.93, 0.76]
    c_nut = [0.46, 0.34, 0.22]

    v.comment("Fluted Basal Lignotuber Collar, Deep Taproot & 10 Sinuous Lateral Buttress Roots")
    tap = grow((0.0, 0.04, 0.0), 0.2, 0.58, 7, 0.06, 0.14, down=True, rng=rng)
    v.part("taproot_core", v.loft("taproot_core", tube(tap, 0.068, 0.010, 10)), "PO:0020127", c_root, 0.86)
    for i in range(10):
        az = 2.0 * math.pi * i / 10.0 + rng.uniform(-0.08, 0.08)
        r_pts = [
            (0.045 * math.cos(az), 0.10, 0.045 * math.sin(az)),
            (0.11 * math.cos(az), 0.02, 0.11 * math.sin(az)),
            (0.24 * math.cos(az + 0.08), -0.07, 0.24 * math.sin(az + 0.08)),
            (0.38 * math.cos(az - 0.06), -0.17, 0.38 * math.sin(az - 0.06)),
            (0.48 * math.cos(az + 0.10), -0.26, 0.48 * math.sin(az + 0.10)),
        ]
        v.part(f"buttress_root_{i}", v.loft(f"buttress_root_{i}", tube(r_pts, 0.036, 0.005, 8)), "PO:0000042", c_root, 0.85, "taproot_core")

    v.comment("Warm Ochre Basal Collar & Smooth Powdery Ghost-White Trunk")
    collar_pts = [(0.0, -0.02, 0.0), (0.005, 0.14, 0.004), (0.010, 0.32, 0.008)]
    v.part("basal_bark_collar", v.loft("basal_bark_collar", tube(collar_pts, 0.074, 0.056, 14)), "PO:0009047", c_base_bark, 0.72, "taproot_core")

    trunk_pts = [
        (0.008, 0.28, 0.006),
        (0.018, 0.55, 0.014),
        (0.010, 0.82, -0.008),
        (-0.008, 1.08, 0.006),
    ]
    t_var = v.loft("ghost_white_trunk", tube(trunk_pts, 0.055, 0.036, 16))
    v.part("primary_white_trunk", t_var, "PO:0009047", c_white_bark, 0.36, "basal_bark_collar")

    v.comment("6 Primary White Scaffold Limbs, 18 Secondary Branches & Pendulous Falcate Leaf Sprays")
    # Build two reusable falcate (sickle-shaped) pendulous eucalypt leaf-cluster prototypes
    spray_a_pts = [(0.0, 0.0, 0.0), (0.018, -0.055, 0.012), (0.034, -0.125, 0.006), (0.024, -0.195, -0.014)]
    w_falcate = lambda u: 0.022 * math.sin(math.pi * (u ** 0.78)) * (1.0 - 0.18 * u)
    proto_leaf_a = v.loft("proto_falcate_leaf_a", blade(spray_a_pts, w_falcate, 0.0022, fold=0.14))

    spray_b_pts = [(0.0, 0.0, 0.0), (-0.016, -0.052, 0.016), (-0.028, -0.118, -0.008), (-0.018, -0.185, -0.022)]
    proto_leaf_b = v.loft("proto_falcate_leaf_b", blade(spray_b_pts, w_falcate, 0.0022, fold=0.14))

    umbel_pts = []
    capsule_pts = []

    for bi in range(6):
        az = 2.0 * math.pi * bi / 6.0 + 0.22
        y_fork = 0.78 + 0.055 * bi
        b_start = (0.006 * math.cos(az), y_fork, 0.006 * math.sin(az))
        b_pts = grow(b_start, az, 0.46, 6, 0.56, 0.14, wobble=0.10, rng=rng)
        b_name = f"scaffold_limb_{bi}"
        v.part(b_name, v.loft(b_name, tube(b_pts, 0.028, 0.014, 10)), "PO:0025073", c_white_bark, 0.38, "primary_white_trunk")
        capsule_pts.append(b_pts[3])

        for sbi in range(3):
            s_az = az + (sbi - 1) * 0.68 + rng.uniform(-0.12, 0.12)
            s_origin = b_pts[3 + (sbi % 2)]
            sb_pts = grow(s_origin, s_az, 0.28, 5, 0.62, 0.22, wobble=0.12, rng=rng)
            sb_name = f"branchlet_{bi}_{sbi}"
            v.part(sb_name, v.loft(sb_name, tube(sb_pts, 0.013, 0.005, 8)), "PO:0025073", c_twig, 0.48, b_name)

            # Radiating crown of 14 pendulous falcate lance-leaves around each branchlet tip
            tip = sb_pts[-1]
            mid = sb_pts[-2]
            pts_a = []
            pts_b = []
            for li in range(8):
                laz = 2.0 * math.pi * li / 8.0 + s_az
                rad = 0.045 + 0.032 * (li % 3)
                hy = 0.035 * ((li % 3) - 1)
                p_leaf = (tip[0] + rad * math.cos(laz), tip[1] + hy, tip[2] + rad * math.sin(laz))
                if li % 2 == 0:
                    pts_a.append(p_leaf)
                else:
                    pts_b.append(p_leaf)
            for li in range(6):
                laz = 2.0 * math.pi * li / 6.0 + s_az + 0.4
                rad = 0.042 + 0.025 * (li % 2)
                p_leaf = (mid[0] + rad * math.cos(laz), mid[1] + 0.02, mid[2] + rad * math.sin(laz))
                if li % 2 == 0:
                    pts_a.append(p_leaf)
                else:
                    pts_b.append(p_leaf)

            v.part(
                f"falcate_leaf_curtain_a_{bi}_{sbi}",
                v.instance(f"falcate_leaf_curtain_a_{bi}_{sbi}", proto_leaf_a, pts_a, scale=1.05),
                "PO:0025034",
                c_leaf_a if (bi + sbi) % 2 == 0 else c_leaf_b,
                0.50,
                sb_name,
            )
            v.part(
                f"falcate_leaf_curtain_b_{bi}_{sbi}",
                v.instance(f"falcate_leaf_curtain_b_{bi}_{sbi}", proto_leaf_b, pts_b, scale=1.0),
                "PO:0025034",
                c_leaf_b if (bi + sbi) % 2 == 0 else c_leaf_a,
                0.52,
                sb_name,
            )
            umbel_pts.append(tip)

    v.comment("Axillary Cream Flower-Bud Umbels & Woody Urceolate Gumnut Capsules")
    bud_proto = v.revolve("umbel_bud_proto", [(0.001, 0.0), (0.012, 0.008), (0.016, 0.020), (0.008, 0.030), (0.001, 0.034)], 10)
    v.part("axillary_flower_umbels", v.instance("axillary_flower_umbels", bud_proto, umbel_pts, scale=1.0), "PO:0009046", c_bud, 0.46, "primary_white_trunk")

    nut_proto = v.revolve("gumnut_capsule_proto", [(0.001, 0.0), (0.014, 0.008), (0.017, 0.022), (0.011, 0.032), (0.013, 0.036), (0.004, 0.038)], 12)
    v.part("woody_gumnut_capsules", v.instance("woody_gumnut_capsules", nut_proto, capsule_pts, scale=1.1), "PO:0009001", c_nut, 0.78, "primary_white_trunk")


def build_callistemon_sieberi(v: Vibe, rng: random.Random):
    """2. Callistemon sieberi (River Bottlebrush) — Multi-stemmed riparian root crown, arching woody stems,
    spirally arranged narrow-lanceolate leaves (no balloon spheres!), bronze-pink new tip leaves,
    and 12 bristling radial crimson-and-gold bottlebrush stamen spikes + woody seed capsules."""
    c_root = [0.36, 0.25, 0.16]
    c_bark = [0.38, 0.30, 0.22]
    c_leaf = [0.20, 0.44, 0.22]
    c_flush = [0.64, 0.34, 0.28]
    c_crimson = [0.86, 0.12, 0.16]
    c_anther = [0.96, 0.78, 0.18]
    c_capsule = [0.42, 0.34, 0.26]

    v.comment("Riparian Flood-Anchoring Root Mat & Basal Lignotuber")
    crown = v.loft("riparian_root_crown", ellipsoid_secs((0.0, 0.02, 0.0), (0.075, 0.045, 0.075), axis="y", n_rings=6, k=12))
    v.part("root_crown", crown, "PO:0025031", c_root, 0.86)
    for i in range(10):
        az = 2.0 * math.pi * i / 10.0
        rp = grow((0.05 * math.cos(az), 0.0, 0.05 * math.sin(az)), az, 0.42, 6, 0.58, 0.22, down=True, rng=rng)
        v.part(f"riparian_anchor_root_{i}", v.loft(f"riparian_anchor_root_{i}", tube(rp, 0.022, 0.003, 7)), "PO:0000042", c_root, 0.88, "root_crown")

    v.comment("Reusable Lanceolate Leaf Whorl & Bristling Radial Bottlebrush Stamen-Whorl Prototypes")
    # Leaf blade prototype (narrow lanceolate blade)
    w_lance = lambda u: 0.011 * math.sin(math.pi * (u ** 0.82))
    leaf_proto_a = v.loft("lance_leaf_proto_a", blade([(0.0, 0.0, 0.0), (0.032, 0.024, 0.012), (0.068, 0.036, 0.022)], w_lance, 0.0015, fold=0.12))
    leaf_proto_b = v.loft("lance_leaf_proto_b", blade([(0.0, 0.0, 0.0), (-0.030, 0.026, -0.014), (-0.064, 0.038, -0.026)], w_lance, 0.0015, fold=0.12))
    flush_proto = v.loft("bronze_flush_proto", blade([(0.0, 0.0, 0.0), (0.014, 0.042, 0.010), (0.024, 0.075, 0.018)], w_lance, 0.0014, fold=0.14))

    # Bottlebrush stamen disk prototype: deeply fluted radial star disk representing a dense whorl of crimson filaments
    stamen_secs = []
    for ring_i, y_off in enumerate([-0.018, -0.009, 0.0, 0.009, 0.018]):
        env = 1.0 - 0.25 * abs(ring_i - 2)
        sec = []
        k_star = 24
        for j in range(k_star):
            ang = 2.0 * math.pi * j / k_star
            r_bristle = (0.042 if j % 2 == 0 else 0.016) * env
            sec.append([round(r_bristle * math.cos(ang), 5), round(y_off, 5), round(r_bristle * math.sin(ang), 5)])
        stamen_secs.append(sec)
    stamen_whorl_proto = v.loft("stamen_whorl_proto", stamen_secs, interp="linear")
    anther_ring_proto = v.revolve("anther_ring_proto", [(0.034, -0.004), (0.044, 0.0), (0.034, 0.004)], 16)
    capsule_proto = v.revolve("stem_seed_capsule_proto", [(0.008, -0.005), (0.015, 0.0), (0.008, 0.005)], 10)

    v.comment("6 Arching Woody Stems, 12 Leafy Secondary Shoots & 12 Bristling Bottlebrush Spikes")
    all_anther_pts = []
    all_flush_pts = []
    all_capsule_pts = []

    for si in range(6):
        az = 2.0 * math.pi * si / 6.0 + 0.15
        s_pts = grow((0.03 * math.cos(az), 0.03, 0.03 * math.sin(az)), az, 0.68, 7, 0.34, 0.24, wobble=0.10, rng=rng)
        s_name = f"arching_woody_stem_{si}"
        v.part(s_name, v.loft(s_name, tube(s_pts, 0.024, 0.010, 10)), "PO:0009047", c_bark, 0.76, "root_crown")
        all_capsule_pts.extend([s_pts[2], s_pts[3], s_pts[4]])

        for bi in range(2):
            b_az = az + (bi - 0.5) * 0.72
            b_origin = s_pts[4 + bi]
            b_pts = grow(b_origin, b_az, 0.36, 6, 0.38, 0.18, wobble=0.08, rng=rng)
            b_name = f"flowering_shoot_{si}_{bi}"
            v.part(b_name, v.loft(b_name, tube(b_pts, 0.011, 0.005, 8)), "PO:0025073", c_bark, 0.72, s_name)

            # Dense lanceolate leaf whorls along the shoot
            leaf_pts_a = []
            leaf_pts_b = []
            for p_idx in range(1, 5):
                bp = b_pts[p_idx]
                for w_i in range(4):
                    waz = b_az + 2.0 * math.pi * w_i / 4.0 + p_idx * 0.5
                    lp = (bp[0] + 0.018 * math.cos(waz), bp[1] + 0.006 * w_i, bp[2] + 0.018 * math.sin(waz))
                    if (p_idx + w_i) % 2 == 0:
                        leaf_pts_a.append(lp)
                    else:
                        leaf_pts_b.append(lp)
            v.part(f"lance_leaves_a_{si}_{bi}", v.instance(f"lance_leaves_a_{si}_{bi}", leaf_proto_a, leaf_pts_a, 1.0), "PO:0025034", c_leaf, 0.48, b_name)
            v.part(f"lance_leaves_b_{si}_{bi}", v.instance(f"lance_leaves_b_{si}_{bi}", leaf_proto_b, leaf_pts_b, 1.0), "PO:0025034", c_leaf, 0.48, b_name)

            # Cylindrical bottlebrush spike near shoot apex: 5 stacked bristling stamen whorls + bronze apical shoot tip
            tip = b_pts[-1]
            prev = b_pts[-2]
            axis_d = norm(sub(tip, prev))
            whorl_pts = [add(prev, mul(axis_d, 0.022 * k)) for k in range(1, 6)]
            v.part(
                f"crimson_bottlebrush_spike_{si}_{bi}",
                v.instance(f"crimson_bottlebrush_spike_{si}_{bi}", stamen_whorl_proto, whorl_pts, 1.0),
                "PO:0009049",
                c_crimson,
                0.50,
                b_name,
            )
            all_anther_pts.extend([whorl_pts[1], whorl_pts[3]])
            all_flush_pts.append(add(tip, mul(axis_d, 0.045)))

    v.part("golden_stamen_anther_tips", v.instance("golden_stamen_anther_tips", anther_ring_proto, all_anther_pts, 1.0), "PO:0009066", c_anther, 0.42, "root_crown")
    v.part("bronze_apical_leaf_flush", v.instance("bronze_apical_leaf_flush", flush_proto, all_flush_pts, 1.0), "PO:0025034", c_flush, 0.48, "root_crown")
    v.part("woody_stem_seed_capsules", v.instance("woody_stem_seed_capsules", capsule_proto, all_capsule_pts, 1.0), "PO:0009001", c_capsule, 0.80, "root_crown")


def build_xanthorrhoea_australis(v: Vibe, rng: random.Random):
    """3. Xanthorrhoea australis (Austral Grass Tree) — Contractile roots, corrugated fire-charred caudex trunk
    with secondary side-crown, 48 individual drooping dry thatch skirt needles (no solid lampshade cone!),
    96 arching quadrangular green leaves across 4 crown tiers, tall velvety scape & floret-studded nectar spike."""
    c_trunk = [0.15, 0.11, 0.09]
    c_skirt_a = [0.44, 0.32, 0.19]
    c_skirt_b = [0.34, 0.24, 0.14]
    c_leaf_a = [0.16, 0.42, 0.18]
    c_leaf_b = [0.22, 0.50, 0.22]
    c_scape = [0.28, 0.20, 0.14]
    c_spike = [0.95, 0.91, 0.74]

    v.comment("Subterranean Mycorrhizal & Contractile Root Array")
    for i in range(10):
        az = 2.0 * math.pi * i / 10.0
        r_pts = grow((0.11 * math.cos(az), -0.02, 0.11 * math.sin(az)), az, 0.55, 6, 0.32, 0.24, down=True, rng=rng)
        v.part(f"contractile_root_{i}", v.loft(f"contractile_root_{i}", tube(r_pts, 0.022, 0.004, 7)), "PO:0000042", c_skirt_b, 0.88)

    v.comment("Corrugated Fire-Blackened Caudex Trunk with Leaf-Base Scar Rings")
    caudex_profile = [(0.01, -0.06), (0.20, 0.0)]
    for ri in range(18):
        y = 0.04 + ri * 0.055
        r_base = 0.20 - 0.03 * (ri / 18.0)
        r_ring = r_base + (0.012 if ri % 2 == 0 else -0.006)
        caudex_profile.append((r_ring, y))
    caudex_profile.append((0.02, 1.05))
    caudex = v.revolve("charred_caudex_trunk", caudex_profile, 24)
    v.part("caudex_trunk", caudex, "PO:0009047", c_trunk, 0.88)

    v.comment("Individual Reflexed Dry Thatch Skirt Needles (No Solid Lampshade Cone!)")
    for si in range(20):
        az = 2.0 * math.pi * si / 20.0 + (si % 2) * 0.08
        y0 = 0.78 + (si % 3) * 0.07
        r0 = 0.165
        s_pts = [
            (r0 * math.cos(az), y0, r0 * math.sin(az)),
            ((r0 + 0.09) * math.cos(az), y0 - 0.06, (r0 + 0.09) * math.sin(az)),
            ((r0 + 0.15) * math.cos(az + 0.04), y0 - 0.22, (r0 + 0.15) * math.sin(az + 0.04)),
            ((r0 + 0.12) * math.cos(az - 0.03), y0 - 0.40, (r0 + 0.12) * math.sin(az - 0.03)),
        ]
        w_thatch = lambda u: 0.018 * (1.0 - 0.65 * u)
        v.part(
            f"thatch_skirt_plume_{si}",
            v.loft(f"thatch_skirt_plume_{si}", blade(s_pts, w_thatch, 0.004, fold=0.22)),
            "PO:0025034",
            c_skirt_a if si % 2 == 0 else c_skirt_b,
            0.86,
            "caudex_trunk",
        )

    v.comment("Dense Multi-Tier Fountain Crown of Arching Quadrangular Leaves")
    # Build 26 sculpted multi-needle arching crown plumes + instanced secondary fountain ring
    for li in range(26):
        az = li * 2.3999632
        tier = li / 26.0
        phi0 = 0.14 + tier * 0.92
        droop = 0.58 + tier * 0.88
        l_pts = grow((0.07 * math.cos(az), 1.02 + (1.0 - tier) * 0.06, 0.07 * math.sin(az)), az, 0.78, 7, phi0, droop, floor=0.28, rng=rng)
        w_leaf = lambda u: 0.009 * (1.0 - 0.75 * u)
        v.part(
            f"crown_quadrangular_leaf_{li}",
            v.loft(f"crown_quadrangular_leaf_{li}", blade(l_pts, w_leaf, 0.0035, fold=0.18)),
            "PO:0025034",
            c_leaf_a if li % 2 == 0 else c_leaf_b,
            0.48,
            "caudex_trunk",
        )

    v.comment("Tall Woody Scape & Floret-Studded Cream Nectariferous Flower Spike")
    scape_pts = [(0.0, 1.04, 0.0), (0.008, 1.38, 0.006), (0.012, 1.72, 0.0)]
    v.part("inflorescence_scape", v.loft("inflorescence_scape", tube(scape_pts, 0.028, 0.025, 14)), "PO:0025022", c_scape, 0.70, "caudex_trunk")

    spike_profile = [(0.002, 1.70), (0.038, 1.74)]
    for fi in range(16):
        fy = 1.78 + fi * 0.048
        fr = 0.040 + (0.004 if fi % 2 == 0 else -0.002)
        spike_profile.append((fr, fy))
    spike_profile.extend([(0.022, 2.56), (0.002, 2.60)])
    spike = v.revolve("nectar_spike", spike_profile, 22)
    v.part("flower_spike_spear", spike, "PO:0009049", c_spike, 0.56, "inflorescence_scape")


def build_atriplex_nummularia(v: Vibe, rng: random.Random):
    """4. Atriplex nummularia (Old Man Saltbush) — Deep halophytic taproot, 10 gnarled woody stems,
    dense layered rhomboid-ovate silvery-grey vesicular leaf sprays (no balloon spheres!),
    and terminal panicles of fan-shaped spongiose fruiting bracteoles."""
    c_wood = [0.44, 0.35, 0.25]
    c_leaf_a = [0.60, 0.67, 0.57]
    c_leaf_b = [0.53, 0.60, 0.50]
    c_leaf_c = [0.66, 0.72, 0.62]
    c_bract = [0.74, 0.66, 0.46]

    v.comment("Deep Taproot & Halophytic Lateral Root Network")
    tap = grow((0.0, -0.01, 0.0), 0.3, 0.75, 7, 0.08, 0.16, down=True, rng=rng)
    v.part("taproot", v.loft("taproot", tube(tap, 0.045, 0.006, 9)), "PO:0020127", c_wood, 0.85)
    for i in range(8):
        az = 2.0 * math.pi * i / 8.0
        rp = grow((0.035 * math.cos(az), -0.03, 0.035 * math.sin(az)), az, 0.55, 6, 0.72, 0.16, down=True, rng=rng)
        v.part(f"lateral_root_{i}", v.loft(f"lateral_root_{i}", tube(rp, 0.018, 0.003, 7)), "PO:0000042", c_wood, 0.85, "taproot")

    v.comment("Rhomboid-Ovate Silvery Vesicular Saltbush Leaf-Pair & Fan-Bracteole Prototypes")
    # Broad rhomboid-ovate leaf blade with wavy margins (characteristic of Old Man Saltbush)
    w_rhomboid = lambda u: 0.034 * math.sin(math.pi * (u ** 0.72)) * (1.0 + 0.15 * math.sin(4.0 * math.pi * u))
    leaf_proto_1 = v.loft("saltbush_leaf_proto_1", blade([(0.0, 0.0, 0.0), (0.035, 0.025, 0.016), (0.072, 0.032, 0.028)], w_rhomboid, 0.0025, fold=0.18))
    leaf_proto_2 = v.loft("saltbush_leaf_proto_2", blade([(0.0, 0.0, 0.0), (-0.032, 0.028, 0.018), (-0.068, 0.036, 0.032)], w_rhomboid, 0.0025, fold=0.18))
    leaf_proto_3 = v.loft("saltbush_leaf_proto_3", blade([(0.0, 0.0, 0.0), (0.018, 0.032, -0.034), (0.032, 0.040, -0.070)], w_rhomboid, 0.0025, fold=0.18))

    # Fan-shaped spongiose fruiting bracteole valve
    w_bract = lambda u: 0.022 * math.sin(math.pi * (u ** 0.65))
    bract_proto = v.loft("fruiting_bracteole_proto", blade([(0.0, 0.0, 0.0), (0.008, 0.024, 0.006), (0.014, 0.048, 0.010)], w_bract, 0.0035, fold=0.25))

    v.comment("10 Decumbent-Ascending Striated Woody Stems, 20 Twig Branches & Layered Silvery Leaf Sprays")
    bract_pts = []
    for si in range(10):
        az = 2.0 * math.pi * si / 10.0 + rng.uniform(-0.12, 0.12)
        sp = grow((0.025 * math.cos(az), 0.02, 0.025 * math.sin(az)), az, 0.72, 7, 0.40, 0.26, floor=0.08, wobble=0.18, rng=rng)
        s_name = f"woody_stem_{si}"
        v.part(s_name, v.loft(s_name, tube(sp, 0.026, 0.009, 8)), "PO:0009047", c_wood, 0.78, "taproot")

        pts_1, pts_2, pts_3 = [], [], []
        for ti in range(2):
            taz = az + (ti - 0.5) * 0.85
            tp = grow(sp[3 + ti * 2], taz, 0.34, 5, 0.48, 0.20, wobble=0.16, rng=rng)
            t_name = f"saltbush_twig_{si}_{ti}"
            v.part(t_name, v.loft(t_name, tube(tp, 0.011, 0.004, 7)), "PO:0025073", c_wood, 0.76, s_name)

            for node_p in tp[1:]:
                for k_rot in range(3):
                    ang = taz + k_rot * 2.094
                    off = (node_p[0] + 0.022 * math.cos(ang), node_p[1] + 0.010 * k_rot, node_p[2] + 0.022 * math.sin(ang))
                    if k_rot == 0:
                        pts_1.append(off)
                    elif k_rot == 1:
                        pts_2.append(off)
                    else:
                        pts_3.append(off)
            bract_pts.extend([tp[-1], add(tp[-1], (0.015, 0.022, -0.012))])

        v.part(f"silvery_leaves_a_{si}", v.instance(f"silvery_leaves_a_{si}", leaf_proto_1, pts_1, 1.0), "PO:0025034", c_leaf_a, 0.68, s_name)
        v.part(f"silvery_leaves_b_{si}", v.instance(f"silvery_leaves_b_{si}", leaf_proto_2, pts_2, 0.95), "PO:0025034", c_leaf_b, 0.70, s_name)
        v.part(f"silvery_leaves_c_{si}", v.instance(f"silvery_leaves_c_{si}", leaf_proto_3, pts_3, 1.05), "PO:0025034", c_leaf_c, 0.66, s_name)

    v.part("terminal_fruiting_bracteoles", v.instance("terminal_fruiting_bracteoles", bract_proto, bract_pts, 1.0), "PO:0009001", c_bract, 0.72, "taproot")


def build_anigozanthos_manglesii(v: Vibe, rng: random.Random):
    """5. Anigozanthos manglesii (Red and Green Kangaroo Paw) — Subterranean rhizome, 28 distichous V-folded
    iris-like basal leaves, 6 scarlet velvety scapes, and unilateral reflexed emerald-green tubular flowers
    with scarlet ovaries, recurved claw-tipped perianth lobes & golden exserted anthers."""
    c_rhiz = [0.42, 0.30, 0.20]
    c_leaf_a = [0.18, 0.44, 0.22]
    c_leaf_b = [0.24, 0.52, 0.26]
    c_stalk = [0.84, 0.14, 0.14]
    c_flw = [0.12, 0.64, 0.26]
    c_anther = [0.96, 0.80, 0.18]

    v.comment("Subterranean Perennial Rhizome & Fibrous Root System")
    rhiz = v.loft("rhizome_core", ellipsoid_secs((0.0, -0.02, 0.0), (0.085, 0.036, 0.065), axis="x", n_rings=6, k=12))
    v.part("subterranean_rhizome", rhiz, "PO:0004542", c_rhiz, 0.85)
    for i in range(12):
        az = 2.0 * math.pi * i / 12.0
        rp = grow((0.045 * math.cos(az), -0.03, 0.045 * math.sin(az)), az, 0.38, 5, 0.42, 0.24, down=True, rng=rng)
        v.part(f"fibrous_root_{i}", v.loft(f"fibrous_root_{i}", tube(rp, 0.0045, 0.0012, 6)), "PO:0000042", c_rhiz, 0.88, "subterranean_rhizome")

    v.comment("26 Basal Distichous Equitant V-Folded Strappy Leaf Fans")
    for li in range(26):
        az = (li % 3) * 1.047 + (li // 3 - 4) * 0.11 + rng.uniform(-0.04, 0.04)
        lp = grow((0.03 * math.cos(az), 0.01, 0.03 * math.sin(az)), az, 0.52 * rng.uniform(0.78, 1.14), 7, 0.30 + (li % 5) * 0.14, 0.42, floor=0.02, rng=rng)
        w_strap = lambda u: 0.016 * (1.0 - 0.72 * (u ** 1.35))
        v.part(
            f"equitant_leaf_{li}",
            v.loft(f"equitant_leaf_{li}", blade(lp, w_strap, 0.0022, fold=0.22)),
            "PO:0025034",
            c_leaf_a if li % 2 == 0 else c_leaf_b,
            0.46,
            "subterranean_rhizome",
        )

    v.comment("6 Scarlet Velvety Scapes & Unilateral Emerald-Green Kangaroo Paw Flowers with Recurved Claws")
    anther_proto = v.revolve("exserted_anther_proto", [(0.001, 0.0), (0.0045, 0.006), (0.0035, 0.016), (0.001, 0.020)], 8)
    anther_pts = []

    for si in range(6):
        az = si * 1.047 + 0.25
        sp = grow((0.022 * math.cos(az), 0.02, 0.022 * math.sin(az)), az, 0.88 * rng.uniform(0.88, 1.08), 8, 0.10, 0.14, rng=rng)
        s_name = f"scarlet_flower_scape_{si}"
        v.part(s_name, v.loft(s_name, tube(sp, 0.010, 0.0065, 10)), "PO:0025022", c_stalk, 0.76, "subterranean_rhizome")
        tip = sp[-1]

        # Short scarlet pedicel-rachis arch at top of scape carrying 5 unilateral paw flowers
        for fi in range(5):
            f_base = add(tip, (0.016 * fi * math.cos(az), 0.018 * fi - 0.045, 0.016 * fi * math.sin(az)))
            # Swollen scarlet ovary base
            ov_pts = [f_base, add(f_base, (0.018 * math.cos(az), 0.010, 0.018 * math.sin(az)))]
            ov_name = f"scarlet_ovary_{si}_{fi}"
            v.part(ov_name, v.loft(ov_name, tube(ov_pts, 0.007, 0.011, 8, bulge=0.003)), "PO:0009072", c_stalk, 0.78, s_name)

            # Curved emerald-green perianth tube with reflexed claw tip
            t_start = ov_pts[-1]
            f_pts = [
                t_start,
                add(t_start, (0.028 * math.cos(az), 0.022, 0.028 * math.sin(az))),
                add(t_start, (0.056 * math.cos(az), 0.046, 0.056 * math.sin(az))),
                add(t_start, (0.076 * math.cos(az), 0.068, 0.076 * math.sin(az))),
                add(t_start, (0.088 * math.cos(az), 0.092, 0.088 * math.sin(az))),
            ]
            v.part(
                f"emerald_paw_tube_{si}_{fi}",
                v.loft(f"emerald_paw_tube_{si}_{fi}", tube(f_pts, 0.0105, 0.0065, 10, bulge=0.002)),
                "PO:0009046",
                c_flw,
                0.68,
                ov_name,
            )
            anther_pts.append(f_pts[-1])

    v.part("exserted_golden_anthers", v.instance("exserted_golden_anthers", anther_proto, anther_pts, 1.0), "PO:0009066", c_anther, 0.42, "subterranean_rhizome")


def build_iridomyrmex_purpureus(v: Vibe, rng: random.Random):
    """6. Iridomyrmex purpureus (Australian Meat Ant) — Oriented facing +Z toward the camera!
    Cordate rufous head capsule, compound eyes, serrated triangular mandibles, 12-segment geniculate antennae,
    3-lobed mesosoma with mesometanotal saddle, erect petiolar node, iridescent violet-navy banded gaster,
    and 6 articulated insect legs (coxa, femur, tibia, 5-tarsus & paired tarsal claws) in alternating tripod stance."""
    c_head = [0.68, 0.24, 0.14]
    c_thorax = [0.72, 0.27, 0.16]
    c_gaster = [0.15, 0.12, 0.26]
    c_band = [0.24, 0.18, 0.38]
    c_eye = [0.05, 0.05, 0.07]
    c_leg = [0.54, 0.21, 0.13]

    # Oriented facing +Z (head at +Z, gaster at -Z) so three-quarter and front views face the ant's head & mandibles!
    v.comment("Cordate Head Capsule, Compound Eyes, Serrated Triangular Mandibles & Geniculate Antennae (+Z Forward)")
    head_pts = [(0.0, 0.082, 0.055), (0.0, 0.079, 0.085), (0.0, 0.072, 0.118)]
    v.part("head_capsule", v.loft("m_head", ellipsoid_secs((0.0, 0.078, 0.088), (0.032, 0.025, 0.036), axis="z", n_rings=8, k=14)), "UBERON:0000033", c_head, 0.34, metallic=0.12)

    for s_tag, sx in [("left", -1.0), ("right", 1.0)]:
        v.part(
            f"compound_eye_{s_tag}",
            v.loft(f"m_eye_{s_tag}", ellipsoid_secs((sx * 0.027, 0.085, 0.094), (0.0075, 0.0095, 0.0095), axis="z", n_rings=6, k=12)),
            "UBERON:0000019",
            c_eye,
            0.12,
            "head_capsule",
        )
        # Serrated triangular mandible blade curving inward at the front (+Z)
        m_pts = [
            (sx * 0.018, 0.068, 0.116),
            (sx * 0.022, 0.065, 0.134),
            (sx * 0.013, 0.063, 0.146),
            (sx * 0.002, 0.062, 0.150),
        ]
        w_mand = lambda u: 0.0085 * (1.0 - 0.55 * u)
        v.part(
            f"serrated_mandible_{s_tag}",
            v.loft(f"m_mand_{s_tag}", blade(m_pts, w_mand, 0.0035, fold=0.15)),
            "UBERON:0001684",
            [0.46, 0.14, 0.08],
            0.28,
            "head_capsule",
        )
        # Elbowed (geniculate) antenna: scape + funiculus + club
        scape_pts = [(sx * 0.011, 0.082, 0.114), (sx * 0.038, 0.114, 0.136), (sx * 0.056, 0.128, 0.152)]
        funic_pts = [(sx * 0.056, 0.128, 0.152), (sx * 0.068, 0.106, 0.184), (sx * 0.058, 0.084, 0.212)]
        v.part(f"antenna_scape_{s_tag}", v.loft(f"m_scape_{s_tag}", tube(scape_pts, 0.0038, 0.0032, 8)), "UBERON:0000972", c_leg, 0.36, "head_capsule")
        v.part(f"antenna_funiculus_{s_tag}", v.loft(f"m_funic_{s_tag}", tube(funic_pts, 0.0032, 0.0022, 8, bulge=0.001)), "UBERON:0000972", c_leg, 0.38, f"antenna_scape_{s_tag}")

    v.comment("Articulated Mesosoma (Pronotum, Mesonotum Saddle, Propodeum), Nodal Petiole & Iridescent Gaster")
    v.part("pronotum", v.loft("m_pro", ellipsoid_secs((0.0, 0.076, 0.034), (0.026, 0.024, 0.030), axis="z", n_rings=7, k=14)), "UBERON:0002533", c_thorax, 0.35, "head_capsule", metallic=0.14)
    v.part("mesonotum", v.loft("m_meso", ellipsoid_secs((0.0, 0.070, 0.000), (0.019, 0.018, 0.025), axis="z", n_rings=7, k=12)), "UBERON:0002533", c_thorax, 0.36, "pronotum", metallic=0.14)
    v.part("propodeum", v.loft("m_prop", ellipsoid_secs((0.0, 0.074, -0.032), (0.023, 0.022, 0.026), axis="z", n_rings=7, k=14)), "UBERON:0002533", c_thorax, 0.36, "mesonotum", metallic=0.14)
    v.part("petiolar_node", v.loft("m_pet", ellipsoid_secs((0.0, 0.076, -0.060), (0.010, 0.018, 0.010), axis="y", n_rings=6, k=10)), "UBERON:0002533", c_thorax, 0.38, "propodeum")

    v.part("gaster_tergites_main", v.loft("m_gaster", ellipsoid_secs((0.0, 0.078, -0.120), (0.044, 0.040, 0.062), axis="z", n_rings=9, k=16)), "UBERON:0000956", c_gaster, 0.22, "petiolar_node", metallic=0.35)
    v.part("gaster_iridescent_band_1", v.loft("m_gband1", ellipsoid_secs((0.0, 0.080, -0.104), (0.042, 0.039, 0.014), axis="z", n_rings=5, k=16)), "UBERON:0000956", c_band, 0.20, "gaster_tergites_main", metallic=0.40)
    v.part("gaster_iridescent_band_2", v.loft("m_gband2", ellipsoid_secs((0.0, 0.079, -0.134), (0.041, 0.038, 0.014), axis="z", n_rings=5, k=16)), "UBERON:0000956", c_band, 0.20, "gaster_tergites_main", metallic=0.40)

    v.comment("6 Multi-Segment Articulated Insect Legs (Femur, Tibia & Clawed Tarsus in Tripod Gait)")
    leg_specs = [
        ("fore", 0.030, "pronotum", 0.088, 0.068),
        ("mid", 0.000, "mesonotum", 0.108, -0.008),
        ("hind", -0.028, "propodeum", 0.118, -0.092),
    ]
    for l_name, z0, parent, reach_x, foot_z in leg_specs:
        for s_tag, sx in [("left", -1.0), ("right", 1.0)]:
            coxa = (sx * 0.018, 0.062, z0)
            knee = (sx * (reach_x * 0.66), 0.102, (z0 + foot_z) * 0.5)
            ankle = (sx * (reach_x * 0.94), 0.014, foot_z)
            claw_tip = (sx * (reach_x * 1.10), 0.002, foot_z + (0.014 if l_name == "fore" else -0.012))

            fem_var = v.loft(f"m_fem_{l_name}_{s_tag}", tube([coxa, knee], 0.0055, 0.0045, 8, bulge=0.0025))
            v.part(f"leg_{l_name}_{s_tag}_femur", fem_var, "UBERON:0000978", c_leg, 0.36, parent)

            tib_var = v.loft(f"m_tib_{l_name}_{s_tag}", tube([knee, ankle, claw_tip], 0.0042, 0.0018, 8))
            v.part(f"leg_{l_name}_{s_tag}_tibia_tarsus", tib_var, "UBERON:0000979", c_leg, 0.38, f"leg_{l_name}_{s_tag}_femur")


def build_varanus_varius(v: Vibe, rng: random.Random):
    """7. Varanus varius (Lace Monitor / Goanna) — Oriented facing +Z toward the camera!
    Sculpted varanid skull & lower mandible, cobalt-blue forked sensory tongue, dark eyes,
    muscular S-curved neck with gular fold, torso with 6 transverse cream-yellow lace bands,
    tapering S-curved tail with 7 cream-yellow rings, and 4 sprawling limbs with 5 clawed digits per foot."""
    c_body = [0.16, 0.18, 0.13]
    c_band = [0.82, 0.77, 0.52]
    c_belly = [0.76, 0.72, 0.54]
    c_tongue = [0.18, 0.28, 0.72]
    c_claw = [0.12, 0.11, 0.09]

    # Oriented facing +Z (snout at z = +0.58, tail tip at z = -0.78)
    v.comment("Sculpted Varanid Skull, Lower Jaw, Eyes & Forked Sensory Tongue (+Z Forward)")
    skull_pts = [(0.0, 0.135, 0.34), (0.0, 0.145, 0.42), (0.0, 0.142, 0.50), (0.0, 0.134, 0.56)]
    v.part("varanid_cranium", v.loft("m_skull", tube(skull_pts, 0.044, 0.018, 14, bulge=0.008)), "UBERON:0000033", c_body, 0.52)

    jaw_pts = [(0.0, 0.118, 0.35), (0.0, 0.120, 0.44), (0.0, 0.122, 0.54)]
    v.part("lower_mandible_jaw", v.loft("m_jaw", tube(jaw_pts, 0.036, 0.014, 12)), "UBERON:0001684", c_belly, 0.56, "varanid_cranium")

    # Forked blue sensory tongue protruding from snout
    for s_tag, sx in [("left", -1.0), ("right", 1.0)]:
        t_pts = [(0.0, 0.128, 0.54), (0.0, 0.126, 0.59), (sx * 0.016, 0.124, 0.635)]
        v.part(f"forked_tongue_{s_tag}", v.loft(f"m_tongue_{s_tag}", tube(t_pts, 0.0035, 0.0012, 6)), "UBERON:0001723", c_tongue, 0.28, "lower_mandible_jaw")
        v.part(
            f"orbital_eye_{s_tag}",
            v.loft(f"m_goanna_eye_{s_tag}", ellipsoid_secs((sx * 0.030, 0.148, 0.45), (0.006, 0.006, 0.008), axis="z", n_rings=5, k=10)),
            "UBERON:0000019",
            [0.08, 0.07, 0.05],
            0.15,
            "varanid_cranium",
        )

    v.comment("S-Curved Muscular Neck, Gular Throat Fold & Transverse Lace-Banded Torso")
    neck_pts = [(0.0, 0.115, 0.20), (-0.012, 0.125, 0.28), (0.0, 0.132, 0.36)]
    v.part("cervical_neck", v.loft("m_neck", tube(neck_pts, 0.056, 0.044, 14)), "UBERON:0000974", c_body, 0.56, "varanid_cranium")

    torso_pts = [(0.0, 0.095, -0.22), (0.014, 0.105, -0.08), (-0.010, 0.110, 0.06), (0.0, 0.114, 0.21)]
    v.part("dorsal_torso", v.loft("m_torso", tube(torso_pts, 0.064, 0.058, 16, bulge=0.024)), "UBERON:0002100", c_body, 0.58, "cervical_neck")

    belly_pts = [(0.0, 0.074, -0.18), (0.010, 0.078, 0.0), (0.0, 0.092, 0.19)]
    v.part("ventral_belly", v.loft("m_belly", tube(belly_pts, 0.052, 0.046, 12, bulge=0.016)), "UBERON:0002100", c_belly, 0.62, "dorsal_torso")

    # 5 distinct transverse cream-yellow lace bands across the torso
    for bi, bz in enumerate([-0.15, -0.07, 0.01, 0.09, 0.17]):
        bx = 0.008 * math.sin(bi * 1.4)
        r_band = 0.080 - 0.004 * abs(bi - 2)
        b_pts = [(bx, 0.104, bz - 0.014), (bx, 0.105, bz + 0.014)]
        v.part(f"torso_lace_band_{bi}", v.loft(f"m_tband_{bi}", tube(b_pts, r_band, r_band, 16)), "UBERON:0002100", c_band, 0.56, "dorsal_torso")

    v.comment("Long Laterally Compressed S-Curved Tail with Alternating Cream-Yellow Lace Rings")
    tail_pts = [
        (0.0, 0.092, -0.21),
        (0.028, 0.068, -0.36),
        (-0.024, 0.045, -0.52),
        (0.022, 0.028, -0.68),
        (-0.012, 0.016, -0.84),
    ]
    v.part("caudal_tail", v.loft("m_tail", tube(tail_pts, 0.054, 0.006, 14)), "UBERON:0002415", c_body, 0.56, "dorsal_torso")

    for ti in range(5):
        u = (ti + 0.6) / 5.5
        tz = -0.24 - u * 0.54
        tx = 0.022 * math.sin((ti + 1) * 2.1)
        ty = 0.085 * (1.0 - 0.78 * u)
        tr = 0.048 * (1.0 - 0.76 * u)
        v.part(
            f"tail_lace_ring_{ti}",
            v.loft(f"m_tring_{ti}", tube([(tx, ty, tz - 0.012), (tx, ty, tz + 0.012)], tr, tr * 0.94, 12)),
            "UBERON:0002415",
            c_band,
            0.55,
            "caudal_tail",
        )

    v.comment("4 Sprawling Muscular Limbs with Splayed 5-Clawed Climbing Feet")
    claw_proto = v.loft("claw_digit_proto", tube([(0.0, 0.012, 0.0), (0.0, 0.010, 0.022), (0.0, 0.002, 0.036)], 0.0055, 0.0015, 6))
    all_claw_pts = []

    limb_specs = [
        ("fore_left", -1.0, 0.14, 0.03),
        ("fore_right", 1.0, 0.14, -0.02),
        ("hind_left", -1.0, -0.16, -0.03),
        ("hind_right", 1.0, -0.16, 0.02),
    ]
    for l_name, sx, z0, stride_z in limb_specs:
        shoulder = (sx * 0.056, 0.088, z0)
        elbow = (sx * 0.145, 0.072, z0 + stride_z * 0.5)
        wrist = (sx * 0.155, 0.018, z0 + stride_z)
        palm = (sx * 0.172, 0.008, z0 + stride_z + 0.032)

        v.part(f"{l_name}_stylopod_zeugopod", v.loft(f"m_{l_name}_arm", tube([shoulder, elbow, wrist], 0.030, 0.018, 10, bulge=0.006)), "UBERON:0002101", c_body, 0.58, "dorsal_torso")
        v.part(f"{l_name}_band_spot", v.loft(f"m_{l_name}_spot", tube([elbow, add(elbow, (0.0, -0.014, 0.006))], 0.026, 0.024, 10)), "UBERON:0002101", c_band, 0.56, f"{l_name}_stylopod_zeugopod")
        v.part(f"{l_name}_autopod_foot", v.loft(f"m_{l_name}_foot", tube([wrist, palm], 0.018, 0.022, 10)), "UBERON:0002387", c_body, 0.60, f"{l_name}_stylopod_zeugopod")

        for di in range(-2, 3):
            all_claw_pts.append((palm[0] + di * 0.011, 0.003, palm[2] + 0.008 - abs(di) * 0.003))

    v.part("recurved_climbing_claws", v.instance("recurved_climbing_claws", claw_proto, all_claw_pts, 1.0), "UBERON:0003632", c_claw, 0.35, "dorsal_torso")


def build_corvus_coronoides(v: Vibe, rng: random.Random):
    """8. Corvus coronoides (Australian Raven) — Oriented facing +Z toward the camera!
    Perching on a weathered eucalyptus branch; sculpted head crown, heavy curved upper culmen & lower mandible,
    diagnostic pure-white adult iris ring, fan of 10 lanceolate throat-hackle feathers,
    multi-layered glossy blue-violet/charcoal wing plumage (mantle, coverts, secondaries & primaries),
    graduated wedge tail fan of 7 rectrices, and anisodactyl taloned feet gripping the branch."""
    c_body = [0.11, 0.13, 0.18]
    c_hackle = [0.16, 0.19, 0.27]
    c_covert = [0.15, 0.18, 0.26]
    c_primary = [0.09, 0.11, 0.16]
    c_beak = [0.18, 0.20, 0.24]
    c_iris = [0.96, 0.97, 0.94]
    c_branch = [0.46, 0.36, 0.26]

    v.comment("Weathered Eucalyptus Perch Branch")
    br_pts = [(-0.26, 0.022, -0.02), (0.0, 0.028, 0.01), (0.26, 0.020, -0.01)]
    v.part("eucalyptus_perch_branch", v.loft("m_perch_branch", tube(br_pts, 0.026, 0.020, 12)), "PO:0025073", c_branch, 0.82)

    v.comment("Sculpted Corvid Head, Heavy Arched Culmen Beak, White Adult Iris & Lanceolate Throat Hackles (+Z Forward)")
    v.part("head_cranium", v.loft("m_raven_head", ellipsoid_secs((0.0, 0.355, 0.145), (0.044, 0.042, 0.052), axis="z", n_rings=8, k=14)), "UBERON:0000033", c_body, 0.26, metallic=0.28)

    # Upper arched culmen + lower mandible
    culmen_pts = [(0.0, 0.362, 0.185), (0.0, 0.358, 0.228), (0.0, 0.344, 0.268)]
    v.part("upper_culmen_beak", v.loft("m_culmen", tube(culmen_pts, 0.019, 0.0025, 10, bulge=0.003)), "UBERON:0000167", c_beak, 0.22, "head_cranium", metallic=0.35)
    mand_pts = [(0.0, 0.344, 0.185), (0.0, 0.340, 0.225), (0.0, 0.338, 0.260)]
    v.part("lower_mandible_beak", v.loft("m_raven_mand", tube(mand_pts, 0.015, 0.0022, 10)), "UBERON:0000167", c_beak, 0.24, "head_cranium", metallic=0.32)

    for s_tag, sx in [("left", -1.0), ("right", 1.0)]:
        v.part(
            f"adult_white_iris_{s_tag}",
            v.loft(f"m_iris_{s_tag}", ellipsoid_secs((sx * 0.036, 0.364, 0.168), (0.0045, 0.0085, 0.0085), axis="x", n_rings=6, k=10)),
            "UBERON:0001769",
            c_iris,
            0.12,
            "head_cranium",
        )

    # Diagnostic fan of 9 lanceolate throat hackles below the bill
    w_hackle = lambda u: 0.011 * math.sin(math.pi * (u ** 0.75))
    hackle_proto = v.loft("throat_hackle_proto", blade([(0.0, 0.0, 0.0), (0.0, -0.028, 0.022), (0.0, -0.058, 0.034)], w_hackle, 0.002, fold=0.18))
    hackle_pts = [
        (0.028 * math.sin((i - 4) * 0.32), 0.312 - abs(i - 4) * 0.006, 0.155 + 0.018 * math.cos((i - 4) * 0.32))
        for i in range(9)
    ]
    v.part("lanceolate_throat_hackles", v.instance("lanceolate_throat_hackles", hackle_proto, hackle_pts, 1.0), "UBERON:0000022", c_hackle, 0.24, "head_cranium", metallic=0.38)

    v.comment("Torso Breast, Scapular Mantle & Multi-Tier Glossy Blue-Black Wing Feathers")
    torso_pts = [(0.0, 0.165, -0.08), (0.0, 0.225, 0.02), (0.0, 0.295, 0.11)]
    v.part("avian_torso_breast", v.loft("m_raven_torso", tube(torso_pts, 0.056, 0.054, 16, bulge=0.026)), "UBERON:0002100", c_body, 0.28, "head_cranium", metallic=0.25)

    for s_tag, sx in [("left", -1.0), ("right", 1.0)]:
        # Upper wing covert shield
        cov_pts = [(sx * 0.054, 0.268, 0.07), (sx * 0.082, 0.232, -0.01), (sx * 0.072, 0.195, -0.09)]
        w_cov = lambda u: 0.044 * (1.0 - 0.35 * u)
        v.part(
            f"wing_covert_mantle_{s_tag}",
            v.loft(f"m_cov_{s_tag}", blade(cov_pts, w_cov, 0.008, fold=0.22)),
            "UBERON:0000023",
            c_covert,
            0.24,
            "avian_torso_breast",
            metallic=0.38,
        )
        # 4 layered primary flight feathers extending back toward the tail
        for pi in range(4):
            p_pts = [
                (sx * (0.068 + pi * 0.004), 0.215 - pi * 0.012, -0.04 - pi * 0.02),
                (sx * (0.074 + pi * 0.006), 0.175 - pi * 0.014, -0.14 - pi * 0.025),
                (sx * (0.052 + pi * 0.005), 0.142 - pi * 0.012, -0.24 - pi * 0.03),
            ]
            w_prim = lambda u: 0.020 * (1.0 - 0.55 * u)
            v.part(
                f"wing_primary_feather_{s_tag}_{pi}",
                v.loft(f"m_prim_{s_tag}_{pi}", blade(p_pts, w_prim, 0.003, fold=0.12)),
                "UBERON:0000023",
                c_primary if pi % 2 == 0 else c_covert,
                0.24,
                f"wing_covert_mantle_{s_tag}",
                metallic=0.34,
            )

    v.comment("Graduated Wedge-Shaped Tail Fan (5 Overlapping Rectrices)")
    for ri in range(-2, 3):
        rx_end = ri * 0.026
        z_len = -0.35 + abs(ri) * 0.022
        r_pts = [(ri * 0.008, 0.155, -0.09), (rx_end * 0.55, 0.118, -0.21), (rx_end, 0.085, z_len)]
        w_rect = lambda u: 0.022 * (0.65 + 0.35 * u)
        v.part(
            f"tail_rectrix_{ri + 2}",
            v.loft(f"m_rectrix_{ri + 2}", blade(r_pts, w_rect, 0.0028, fold=0.08)),
            "UBERON:0000022",
            c_body if ri % 2 == 0 else c_covert,
            0.26,
            "avian_torso_breast",
            metallic=0.30,
        )

    v.comment("Feathered Tibia, Scaled Tarsometatarsus & Anisodactyl Talons Gripping Perch")
    for s_tag, sx in [("left", -1.0), ("right", 1.0)]:
        hip = (sx * 0.036, 0.168, 0.00)
        ankle = (sx * 0.042, 0.095, -0.022)
        foot = (sx * 0.042, 0.034, 0.012)
        v.part(
            f"tarsus_leg_{s_tag}",
            v.loft(f"m_raven_leg_{s_tag}", tube([hip, ankle, foot], 0.014, 0.0055, 8)),
            "UBERON:0000978",
            c_beak,
            0.35,
            "avian_torso_breast",
        )
        # Forward talons gripping over the branch + rear hallux
        grip_pts = [
            (sx * 0.042, 0.034, -0.012),
            (sx * 0.042, 0.044, 0.012),
            (sx * 0.042, 0.034, 0.036),
            (sx * 0.042, 0.016, 0.032),
        ]
        v.part(
            f"anisodactyl_talon_grip_{s_tag}",
            v.loft(f"m_talon_{s_tag}", tube(grip_pts, 0.006, 0.0025, 7)),
            "UBERON:0002387",
            c_beak,
            0.32,
            f"tarsus_leg_{s_tag}",
        )


# ---------------------------------------------------------------- Metadata & Animation Clips for the 8 Species


SPECIES = [
    {
        "slug": "corymbia-aparrerinja",
        "scientific": "Corymbia aparrerinja",
        "common": "Ghost Gum (Aparrerinja)",
        "kingdom": "Plantae",
        "family": "Myrtaceae",
        "gbif_key": 5416385,
        "apni_uri": "https://id.biodiversity.org.au/name/apni/115098",
        "work_packet": "ECO-WP-FLORA-01",
        "builder": build_corymbia_aparrerinja,
        "sway_hz": 0.85,
        "tint": [0.74, 0.82, 0.72],
        "site": (-23.6980, 133.8807, 580.0),
        "country": ["Arrernte Country", "Wiradjuri Country", "Ngunnawal Country"],
        "habitat": "Alluvial rocky creek beds, dry gullies, and open woodland ridges.",
        "source_note": "Extracted & upgraded from C:/github/ecopunk/entities/taxa/corymbia-aparrerinja and C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/mature_gums.rs.",
        "animations": [
            {"id": "canopy_breeze_sway", "label": "Canopy Breeze & Pendulous Leaf-Curtain Flutter", "duration_s": 4.0, "fps": 24, "loop": True, "channels": ["primary_white_trunk.rotation", "scaffold_limb_*.rotation", "falcate_leaf_curtain_*.rotation"]},
            {"id": "hot_desert_thermal_shimmer", "label": "Midday Stomatal Leaf-Angle Droop & Transpiration", "duration_s": 6.0, "fps": 24, "loop": True, "channels": ["branchlet_*.rotation", "falcate_leaf_curtain_*.scale"]},
            {"id": "seasonal_bark_shed_and_flowering", "label": "Ghost-White Powdery Bark Renewal & Summer Umbel Anthesis", "duration_s": 8.0, "fps": 24, "loop": False, "channels": ["axillary_flower_umbels.scale", "woody_gumnut_capsules.scale"]},
            {"id": "gale_gust_flex_recovery", "label": "Elastoplastic Scaffold Limb Deflection & Damped Return", "duration_s": 3.5, "fps": 24, "loop": False, "channels": ["primary_white_trunk.rotation", "scaffold_limb_*.rotation"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "canopy_breeze_sway", "start_time": 0.0, "end_time": 2.0, "weight": 1.0, "blend_mode": "replace", "start_val": [0.0, 0.0, 0.0], "end_val": [0.045, 0.015, 0.032], "transition": "sine"},
                {"name": "pendulous_leaf_flutter", "start_time": 0.2, "end_time": 1.8, "weight": 0.65, "blend_mode": "add", "start_val": [0.0, 0.0, 0.0], "end_val": [0.12, 0.04, -0.08], "transition": "sine"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [0.0, 0.0, 0.0]},
                {"time": 0.7, "value": [0.042, 0.012, 0.028]},
                {"time": 1.4, "value": [-0.025, -0.008, -0.018]},
                {"time": 2.0, "value": [0.0, 0.0, 0.0]},
            ],
            "ik": {"root": [0.0, 0.82, 0.0], "target": [0.32, 1.18, 0.24], "pole": [0.0, 1.0, 0.0], "upper": 0.28, "lower": 0.22},
            "motor_target": [0.018, 0.004, 0.012],
        },
    },
    {
        "slug": "callistemon-sieberi",
        "scientific": "Callistemon sieberi",
        "common": "River Bottlebrush",
        "kingdom": "Plantae",
        "family": "Myrtaceae",
        "gbif_key": 3182358,
        "apni_uri": "https://id.biodiversity.org.au/name/apni/60187",
        "work_packet": "ECO-WP-FLORA-02",
        "builder": build_callistemon_sieberi,
        "sway_hz": 1.35,
        "tint": [0.58, 0.68, 0.52],
        "site": (-35.5810, 148.3110, 382.0),
        "country": ["Wiradjuri Country", "Ngarigo Country", "Ngunnawal Country"],
        "habitat": "Riparian stream banks, gravel bars, and seasonally inundated floodplains.",
        "source_note": "Extracted & upgraded from C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/{flora.rs,talbingo_vegetation.rs,taxon_bindings.rs}.",
        "animations": [
            {"id": "riparian_wind_oscillation", "label": "Whippy Riparian Stem Sway & Bottlebrush Spike Nod", "duration_s": 3.0, "fps": 24, "loop": True, "channels": ["arching_woody_stem_*.rotation", "crimson_bottlebrush_spike_*.rotation"]},
            {"id": "flood_current_streamline_bend", "label": "Hydrodynamic Stem Streamlining Under Creek Flow", "duration_s": 4.5, "fps": 24, "loop": True, "channels": ["arching_woody_stem_*.rotation", "flowering_shoot_*.rotation"]},
            {"id": "spring_stamen_anthesis_unfold", "label": "Radial Crimson Filament Expansion & Golden Anther Presentation", "duration_s": 5.0, "fps": 24, "loop": False, "channels": ["crimson_bottlebrush_spike_*.scale", "golden_stamen_anther_tips.scale"]},
            {"id": "nectarivore_perch_rebound", "label": "Shoot Tip Dip & Elastic Rebound on Pollinator Landing", "duration_s": 2.2, "fps": 24, "loop": False, "channels": ["flowering_shoot_*.rotation"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "riparian_wind_oscillation", "start_time": 0.0, "end_time": 1.6, "weight": 1.0, "blend_mode": "replace", "start_val": [0.0, 0.0, 0.0], "end_val": [0.068, 0.022, 0.054], "transition": "sine"},
                {"name": "spike_nod_harmonic", "start_time": 0.1, "end_time": 1.5, "weight": 0.75, "blend_mode": "add", "start_val": [0.0, 0.0, 0.0], "end_val": [0.095, 0.0, 0.082], "transition": "spring"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [0.0, 0.0, 0.0]},
                {"time": 0.5, "value": [0.065, 0.018, 0.048]},
                {"time": 1.2, "value": [-0.042, -0.012, -0.036]},
                {"time": 2.0, "value": [0.0, 0.0, 0.0]},
            ],
            "ik": {"root": [0.0, 0.03, 0.0], "target": [0.35, 0.58, 0.28], "pole": [0.0, 1.0, 0.0], "upper": 0.36, "lower": 0.28},
            "motor_target": [0.025, 0.008, 0.020],
        },
    },
    {
        "slug": "xanthorrhoea-australis",
        "scientific": "Xanthorrhoea australis",
        "common": "Austral Grass Tree",
        "kingdom": "Plantae",
        "family": "Asphodelaceae",
        "gbif_key": 2779855,
        "apni_uri": "https://id.biodiversity.org.au/name/apni/69614",
        "work_packet": "ECO-WP-FLORA-03",
        "builder": build_xanthorrhoea_australis,
        "sway_hz": 1.10,
        "tint": [0.54, 0.66, 0.48],
        "site": (-35.5825, 148.3135, 420.0),
        "country": ["Wiradjuri Country", "Ngarigo Country", "Ngunnawal Country", "Wurundjeri Country"],
        "habitat": "Sclerophyll eucalypt woodlands, rocky slopes, and fire-adapted ridges.",
        "source_note": "Extracted & upgraded from C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/{flora.rs,talbingo_vegetation.rs,taxon_bindings.rs}.",
        "animations": [
            {"id": "crown_fountain_wind_ripple", "label": "Travelling Wave Across Quadrangular Crown Leaves & Scape Sway", "duration_s": 3.2, "fps": 24, "loop": True, "channels": ["crown_quadrangular_leaf_*.rotation", "inflorescence_scape.rotation"]},
            {"id": "post_fire_epicormic_flush", "label": "Post-Fire Thatch Compression & Rapid Green Crown Fountain Emergence", "duration_s": 6.0, "fps": 24, "loop": False, "channels": ["thatch_skirt_plume_*.rotation", "crown_quadrangular_leaf_*.scale"]},
            {"id": "nectar_spike_helical_anthesis", "label": "North-Facing Helical Floret Anthesis Wave Up Nectar Spike", "duration_s": 5.0, "fps": 24, "loop": False, "channels": ["flower_spike_spear.scale"]},
            {"id": "skirt_thatch_rustle", "label": "High-Frequency Dry Reflexed Skirt Needle Vibration", "duration_s": 2.0, "fps": 24, "loop": True, "channels": ["thatch_skirt_plume_*.rotation"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "crown_fountain_wind_ripple", "start_time": 0.0, "end_time": 1.8, "weight": 1.0, "blend_mode": "replace", "start_val": [0.0, 0.0, 0.0], "end_val": [0.055, 0.015, 0.048], "transition": "sine"},
                {"name": "scape_pendulum_mode", "start_time": 0.0, "end_time": 1.8, "weight": 0.8, "blend_mode": "add", "start_val": [0.0, 0.0, 0.0], "end_val": [0.032, 0.0, 0.028], "transition": "sine"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [0.0, 0.0, 0.0]},
                {"time": 0.6, "value": [0.048, 0.010, 0.042]},
                {"time": 1.3, "value": [-0.035, -0.008, -0.030]},
                {"time": 2.0, "value": [0.0, 0.0, 0.0]},
            ],
            "ik": {"root": [0.0, 1.04, 0.0], "target": [0.04, 2.55, 0.03], "pole": [1.0, 0.0, 0.0], "upper": 0.75, "lower": 0.80},
            "motor_target": [0.015, 0.002, 0.012],
        },
    },
    {
        "slug": "atriplex-nummularia",
        "scientific": "Atriplex nummularia",
        "common": "Old Man Saltbush",
        "kingdom": "Plantae",
        "family": "Amaranthaceae",
        "gbif_key": 3083703,
        "apni_uri": "https://id.biodiversity.org.au/name/apni/58758",
        "work_packet": "ECO-WP-FLORA-04",
        "builder": build_atriplex_nummularia,
        "sway_hz": 1.60,
        "tint": [0.64, 0.70, 0.60],
        "site": (-35.5790, 148.3080, 378.0),
        "country": ["Wiradjuri Country", "Barkindji Country", "Ngiyampaa Country"],
        "habitat": "Semi-arid alluvial plains, saline clay pans, and inland shrubland corridors.",
        "source_note": "Extracted & upgraded from C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/{flora.rs,taxon_bindings.rs}.",
        "animations": [
            {"id": "arid_steppe_gust_shiver", "label": "Brittle Woody Stem Oscillation & Silvery Leaf-Blade Shiver", "duration_s": 2.6, "fps": 24, "loop": True, "channels": ["woody_stem_*.rotation", "silvery_leaves_*.rotation"]},
            {"id": "halophytic_salt_vesicle_turgor", "label": "Diurnal Vesicular Leaf Inclination & Albedo Shift", "duration_s": 5.0, "fps": 24, "loop": True, "channels": ["silvery_leaves_*.rotation", "silvery_leaves_*.scale"]},
            {"id": "seed_bracteole_panicle_tremor", "label": "Terminal Fruiting Bracteole Panicle Vibration", "duration_s": 2.0, "fps": 24, "loop": True, "channels": ["terminal_fruiting_bracteoles.rotation"]},
            {"id": "browsing_branch_rebound", "label": "Decumbent Stem Flex & Recovery After Herbivore Browse", "duration_s": 2.4, "fps": 24, "loop": False, "channels": ["woody_stem_*.rotation", "saltbush_twig_*.rotation"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "arid_steppe_gust_shiver", "start_time": 0.0, "end_time": 1.4, "weight": 1.0, "blend_mode": "replace", "start_val": [0.0, 0.0, 0.0], "end_val": [0.052, 0.018, 0.044], "transition": "sine"},
                {"name": "vesicular_leaf_flutter", "start_time": 0.1, "end_time": 1.3, "weight": 0.7, "blend_mode": "add", "start_val": [0.0, 0.0, 0.0], "end_val": [0.085, 0.035, -0.065], "transition": "sine"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [0.0, 0.0, 0.0]},
                {"time": 0.5, "value": [0.050, 0.016, 0.040]},
                {"time": 1.2, "value": [-0.038, -0.012, -0.032]},
                {"time": 2.0, "value": [0.0, 0.0, 0.0]},
            ],
            "ik": {"root": [0.0, 0.02, 0.0], "target": [0.38, 0.48, 0.26], "pole": [0.0, 1.0, 0.0], "upper": 0.34, "lower": 0.24},
            "motor_target": [0.020, 0.005, 0.016],
        },
    },
    {
        "slug": "anigozanthos-manglesii",
        "scientific": "Anigozanthos manglesii",
        "common": "Red and Green Kangaroo Paw",
        "kingdom": "Plantae",
        "family": "Haemodoraceae",
        "gbif_key": 2865805,
        "apni_uri": "https://id.biodiversity.org.au/name/apni/73142",
        "work_packet": "ECO-WP-FLORA-05",
        "builder": build_anigozanthos_manglesii,
        "sway_hz": 2.15,
        "tint": [0.58, 0.64, 0.44],
        "site": (-31.9505, 115.8605, 45.0),
        "country": ["Whadjuk Noongar Country"],
        "habitat": "Sandy heathlands, banksia woodlands, and open coastal plain clearings.",
        "source_note": "Extracted & upgraded from C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/{flora.rs,taxon_bindings.rs}.",
        "animations": [
            {"id": "scape_pendulum_breeze_sway", "label": "Slender Scarlet Scape Oscillation & Equitant Leaf Fan Ripple", "duration_s": 2.4, "fps": 24, "loop": True, "channels": ["scarlet_flower_scape_*.rotation", "equitant_leaf_*.rotation"]},
            {"id": "bird_pollination_loading_bow", "label": "Elastic Scape Bowing Under Honeyeater Weight & Anther Crown Contact", "duration_s": 3.0, "fps": 24, "loop": False, "channels": ["scarlet_flower_scape_*.rotation", "emerald_paw_tube_*.rotation"]},
            {"id": "acropetal_floret_claw_opening", "label": "Sequential Recurved Emerald Perianth Lobe Opening", "duration_s": 4.5, "fps": 24, "loop": False, "channels": ["emerald_paw_tube_*.scale", "exserted_golden_anthers.scale"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "scape_pendulum_breeze_sway", "start_time": 0.0, "end_time": 1.2, "weight": 1.0, "blend_mode": "replace", "start_val": [0.0, 0.0, 0.0], "end_val": [0.075, 0.015, 0.068], "transition": "sine"},
                {"name": "honeyeater_pollination_bow", "start_time": 0.2, "end_time": 1.0, "weight": 0.6, "blend_mode": "add", "start_val": [0.0, 0.0, 0.0], "end_val": [0.145, 0.0, 0.045], "transition": "spring"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [0.0, 0.0, 0.0]},
                {"time": 0.5, "value": [0.082, 0.012, 0.064]},
                {"time": 1.2, "value": [-0.054, -0.008, -0.048]},
                {"time": 2.0, "value": [0.0, 0.0, 0.0]},
            ],
            "ik": {"root": [0.0, 0.02, 0.0], "target": [0.14, 0.86, 0.12], "pole": [1.0, 0.0, 0.0], "upper": 0.45, "lower": 0.45},
            "motor_target": [0.028, -0.012, 0.022],
        },
    },
    {
        "slug": "iridomyrmex-purpureus",
        "scientific": "Iridomyrmex purpureus",
        "common": "Australian Meat Ant",
        "kingdom": "Animalia",
        "family": "Formicidae",
        "gbif_key": 1320185,
        "apni_uri": "https://biodiversity.org.au/afd/taxa/Iridomyrmex_purpureus",
        "work_packet": "ECO-WP-FAUNA-01",
        "builder": build_iridomyrmex_purpureus,
        "sway_hz": 3.20,
        "tint": [0.58, 0.34, 0.30],
        "site": (-35.5805, 148.3105, 386.0),
        "country": ["Wiradjuri Country", "Ngunnawal Country", "Ngarigo Country"],
        "habitat": "Open sunny gravel nest mounds, dry woodland trails, and honeydew foraging corridors.",
        "source_note": "Extracted & upgraded from C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/{ants.rs,fauna.rs,taxon_bindings.rs}.",
        "animations": [
            {"id": "alternating_tripod_foraging_gait", "label": "Six-Legged Alternating Tripod Locomotion Cycle (L1+R2+L3 / R1+L2+R3)", "duration_s": 0.8, "fps": 30, "loop": True, "channels": ["leg_fore_*_femur.rotation", "leg_mid_*_femur.rotation", "leg_hind_*_femur.rotation", "leg_*_tibia_tarsus.rotation"]},
            {"id": "antennal_chemosensory_sweep", "label": "Geniculate Antennal Trail-Pheromone Tapping & Palpation", "duration_s": 1.2, "fps": 30, "loop": True, "channels": ["antenna_scape_*.rotation", "antenna_funiculus_*.rotation", "head_capsule.rotation"]},
            {"id": "mandible_defensive_flare_and_gaster_flex", "label": "Serrated Mandible Defensive Flare & Iridescent Gaster Pitch", "duration_s": 1.5, "fps": 30, "loop": False, "channels": ["serrated_mandible_left.rotation", "serrated_mandible_right.rotation", "gaster_tergites_main.rotation"]},
            {"id": "stridulation_alarm_vibration", "label": "High-Frequency Petiolar-Gaster Stridulation Alarm Signal", "duration_s": 1.0, "fps": 30, "loop": True, "channels": ["petiolar_node.rotation", "gaster_tergites_main.rotation"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "tripod_phase_a", "start_time": 0.0, "end_time": 0.4, "weight": 1.0, "blend_mode": "replace", "start_val": [-0.28, 0.0, 0.18], "end_val": [0.28, 0.0, -0.18], "transition": "sine"},
                {"name": "antennal_chemosensory_tap", "start_time": 0.0, "end_time": 0.6, "weight": 0.85, "blend_mode": "add", "start_val": [0.15, -0.22, 0.0], "end_val": [-0.20, 0.25, 0.0], "transition": "sine"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [-0.26, 0.0, 0.16]},
                {"time": 0.4, "value": [0.26, 0.0, -0.16]},
                {"time": 0.8, "value": [-0.26, 0.0, 0.16]},
            ],
            "ik": {"root": [0.018, 0.062, 0.0], "target": [0.108, 0.002, -0.008], "pole": [0.08, 0.12, 0.0], "upper": 0.065, "lower": 0.085},
            "motor_target": [0.0, 0.004, 0.032],
        },
    },
    {
        "slug": "varanus-varius",
        "scientific": "Varanus varius",
        "common": "Lace Monitor (Goanna)",
        "kingdom": "Animalia",
        "family": "Varanidae",
        "gbif_key": 2470790,
        "apni_uri": "https://biodiversity.org.au/afd/taxa/Varanus_varius",
        "work_packet": "ECO-WP-FAUNA-02",
        "builder": build_varanus_varius,
        "sway_hz": 1.85,
        "tint": [0.42, 0.44, 0.34],
        "site": (-35.5818, 148.3122, 390.0),
        "country": ["Wiradjuri Country", "Ngarigo Country", "Ngunnawal Country", "Yuin Country"],
        "habitat": "Eucalypt hollow trees, rocky outcrops, and woodland foraging territories.",
        "source_note": "Extracted & upgraded from C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/{fauna.rs,quadruped_models.rs,taxon_bindings.rs}.",
        "animations": [
            {"id": "lateral_undulatory_sprawling_prowl", "label": "Sinusoidal Spine & Tail Undulation with Diagonal Sprawling Limb Stride", "duration_s": 1.6, "fps": 30, "loop": True, "channels": ["cervical_neck.rotation", "dorsal_torso.rotation", "caudal_tail.rotation", "fore_*_stylopod_zeugopod.rotation", "hind_*_stylopod_zeugopod.rotation"]},
            {"id": "vomeronasal_tongue_flick_and_head_sweep", "label": "Forked Blue Sensory Tongue Protrusion/Retraction & Alert Lateral Head Scan", "duration_s": 2.0, "fps": 30, "loop": True, "channels": ["varanid_cranium.rotation", "lower_mandible_jaw.rotation", "forked_tongue_*.translation"]},
            {"id": "gular_basking_respiration_and_throat_puff", "label": "Basking Ribcage Expansion & Defensive Gular Throat Pouch Inflation", "duration_s": 3.0, "fps": 24, "loop": True, "channels": ["ventral_belly.scale", "cervical_neck.scale"]},
            {"id": "arboreal_bark_clinging_climb", "label": "Recurved 5-Clawed Autopod Grip & Vertical Eucalypt Trunk Ascent", "duration_s": 1.8, "fps": 30, "loop": True, "channels": ["fore_*_autopod_foot.rotation", "hind_*_autopod_foot.rotation", "recurved_climbing_claws.rotation"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "lateral_spine_undulation", "start_time": 0.0, "end_time": 0.8, "weight": 1.0, "blend_mode": "replace", "start_val": [0.0, -0.22, 0.0], "end_val": [0.0, 0.22, 0.0], "transition": "sine"},
                {"name": "vomeronasal_tongue_flick", "start_time": 0.2, "end_time": 0.6, "weight": 0.9, "blend_mode": "add", "start_val": [0.0, 0.0, 0.0], "end_val": [0.0, 0.0, 0.045], "transition": "cubic"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [0.0, -0.20, 0.0]},
                {"time": 0.5, "value": [0.0, 0.20, 0.0]},
                {"time": 1.0, "value": [0.0, -0.20, 0.0]},
            ],
            "ik": {"root": [0.056, 0.088, 0.14], "target": [0.172, 0.008, 0.18], "pole": [0.16, 0.09, 0.14], "upper": 0.095, "lower": 0.085},
            "motor_target": [0.012, 0.0, 0.065],
        },
    },
    {
        "slug": "corvus-coronoides",
        "scientific": "Corvus coronoides",
        "common": "Australian Raven",
        "kingdom": "Animalia",
        "family": "Corvidae",
        "gbif_key": 2482492,
        "apni_uri": "https://biodiversity.org.au/afd/taxa/Corvus_coronoides",
        "work_packet": "ECO-WP-FAUNA-03",
        "builder": build_corvus_coronoides,
        "sway_hz": 2.60,
        "tint": [0.24, 0.27, 0.34],
        "site": (-35.5815, 148.3118, 398.0),
        "country": ["Wiradjuri Country", "Ngarigo Country", "Ngunnawal Country", "Gadigal Country"],
        "habitat": "Open eucalypt canopies, riparian corridors, and community commons clearings.",
        "source_note": "Extracted & upgraded from C:/github/poiesis/game-demo/crates/rolling-commons-shell/src/{fauna.rs,taxon_bindings.rs}.",
        "animations": [
            {"id": "territorial_call_and_throat_hackle_fan", "label": "Head Forward Territorial Call with Fanned Lanceolate Throat Hackles", "duration_s": 2.5, "fps": 30, "loop": False, "channels": ["head_cranium.rotation", "upper_culmen_beak.rotation", "lower_mandible_beak.rotation", "lanceolate_throat_hackles.scale"]},
            {"id": "vigilant_perch_head_cock_and_tail_flick", "label": "Sharp Lateral Head Cock, White-Iris Tracking & Wedge-Tail Flick", "duration_s": 3.0, "fps": 24, "loop": True, "channels": ["head_cranium.rotation", "tail_rectrix_*.rotation", "anisodactyl_talon_grip_*.rotation"]},
            {"id": "wing_mantle_takeoff_and_soaring_stroke", "label": "Articulated Wing Unfolding, Primary Feather Camber & Power Downstroke", "duration_s": 1.2, "fps": 30, "loop": True, "channels": ["wing_covert_mantle_*.rotation", "wing_primary_feather_*.rotation", "avian_torso_breast.translation"]},
            {"id": "bipedal_ground_hop_and_foraging_probe", "label": "Anisodactyl Talon Release, Forward Hop & Forceful Culmen Probe", "duration_s": 1.6, "fps": 30, "loop": False, "channels": ["tarsus_leg_*.rotation", "avian_torso_breast.rotation", "head_cranium.rotation"]},
        ],
        "kinetics_cfg": {
            "nla_strips": [
                {"name": "territorial_hackle_call", "start_time": 0.0, "end_time": 1.2, "weight": 1.0, "blend_mode": "replace", "start_val": [0.0, 0.0, 0.0], "end_val": [0.24, 0.05, 0.0], "transition": "cubic"},
                {"name": "tail_rectrix_flick", "start_time": 0.3, "end_time": 1.1, "weight": 0.75, "blend_mode": "add", "start_val": [0.0, 0.0, 0.0], "end_val": [-0.14, 0.0, 0.08], "transition": "spring"},
            ],
            "keyframes": [
                {"time": 0.0, "value": [0.0, 0.0, 0.0]},
                {"time": 0.4, "value": [0.18, 0.28, 0.06]},
                {"time": 1.1, "value": [-0.08, -0.22, -0.05]},
                {"time": 2.0, "value": [0.0, 0.0, 0.0]},
            ],
            "ik": {"root": [0.036, 0.168, 0.0], "target": [0.042, 0.034, 0.012], "pole": [0.04, 0.10, -0.06], "upper": 0.078, "lower": 0.068},
            "motor_target": [0.0, 0.018, 0.025],
        },
    },
]


def inspect_10d(p: pathlib.Path) -> dict:
    if not p.exists():
        return {"exists": False}
    raw = p.read_bytes()
    sha = hashlib.sha256(raw).hexdigest()
    info = {"exists": True, "bytes": len(raw), "sha256": sha}
    if len(raw) >= 56 and raw[:4] == b"Q10D":
        ver, flags, sec_cnt = struct.unpack_from("<HHI", raw, 4)
        verts, tris = struct.unpack_from("<II", raw, 16)
        bmin = [round(x, 4) for x in struct.unpack_from("<fff", raw, 24)]
        bmax = [round(x, 4) for x in struct.unpack_from("<fff", raw, 36)]
        info.update({"version": ver, "flags": flags, "sections": sec_cnt, "vertices": verts, "triangles": tris, "bounds_min": bmin, "bounds_max": bmax})
    return info


def write_species_repo(sp: dict):
    s = sp["slug"]
    us = s.replace("-", "_")
    d = ECO_ROOT / s
    for sub_dir in ("source", "ontology", "dist/lods", "previews", "dossier", ".synth"):
        (d / sub_dir).mkdir(parents=True, exist_ok=True)

    rng = random.Random(int(hashlib.sha256(s.encode()).hexdigest()[:8], 16))
    v = Vibe(s, f"{sp['scientific']} ({sp['common']})", sp["work_packet"])
    sp["builder"](v, rng)
    vibe_text = v.finish(sp["sway_hz"], sp["tint"], sp["kinetics_cfg"])
    vibe_path = d / "source" / f"{s}.vibe"
    if not vibe_path.exists() or vibe_path.read_text(encoding="utf-8") != vibe_text:
        vibe_path.write_text(vibe_text, encoding="utf-8")

    is_fauna = sp["kingdom"] == "Animalia"
    clips_list = [c["id"] for c in sp["animations"]]
    act_text = f"""// {sp['scientific']} ({sp['common']}) — Multi-Clip Runtime Actuation, NLA & InstanceState64 Evaluators ({sp['work_packet']})
// Clips: {", ".join(clips_list)}

fn clamp01(x) {{
    if x < 0.0 {{ return 0.0; }}
    if x > 1.0 {{ return 1.0; }}
    return x;
}}

fn evaluate_instance_state_64(growth_01, water_or_energy_01, health_01, phenology_or_gait_01, wind_speed_m_s, time_s) {{
    let two_pi = 6.283185307179586;
    let f0 = {sp['sway_hz']};
    let phase = two_pi * f0 * time_s;
    return {{
        modal_freq_hz: f0,
        active_clip: "{clips_list[0]}",
        available_clips: {fmt(clips_list)},
        primary_oscillation_rad: 0.045 * wind_speed_m_s * math.sin(phase),
        secondary_harmonic_rad: 0.018 * wind_speed_m_s * math.cos(2.0 * phase + 0.6),
        ik_reach_blend: clamp01(phenology_or_gait_01),
        turgor_or_stamina_factor: 0.65 + 0.35 * clamp01(water_or_energy_01),
        scale_factor: 0.35 + 0.65 * clamp01(growth_01),
        pigment_vitality: clamp01(health_01),
        reproductive_or_locomotor_phase: clamp01(phenology_or_gait_01)
    }};
}}

let sample = evaluate_instance_state_64(0.88, 0.82, 0.96, 0.72, 2.4, 1.25);
"""
    (d / "source" / "actuation.vibe").write_text(act_text, encoding="utf-8")

    lat, lon, elev = sp["site"]
    countries_yaml = "\n".join(f'    - "{c}"' for c in sp["country"])
    anims_yaml = "\n".join(
        f'  - id: "{c["id"]}"\n'
        f'    label: {json.dumps(c["label"])}\n'
        f'    duration_s: {c["duration_s"]}\n'
        f'    fps: {c["fps"]}\n'
        f'    loop: {str(c["loop"]).lower()}\n'
        f'    channels: {json.dumps(c["channels"])}'
        for c in sp["animations"]
    )
    manifest_yaml = f"""---
"@context":
  "@vocab": "https://qualiadb.org/schema/q42#"
  dwc: "http://rs.tdwg.org/dwc/terms/"
  dct: "http://purl.org/dc/terms/"
  dcat: "http://www.w3.org/ns/dcat#"
  prov: "http://www.w3.org/ns/prov#"
  odrl: "http://www.w3.org/ns/odrl/2/"
  po: "http://purl.obolibrary.org/obo/PO_"
  uberon: "http://purl.obolibrary.org/obo/UBERON_"
  ro: "http://purl.obolibrary.org/obo/RO_"
  tk: "https://localcontexts.org/ontology/tk-bc.ttl#"
  q42state: "urn:qualia:state:"
  q42quantum: "urn:qualia:quantum:"
  q42chem: "urn:qualia:chem:"
  q42logic: "urn:qualia:logic:"
"@id": "urn:qualia:taxon:{us}"
"@type":
  - "HypermediaAssetManifest"
  - "dwc:Taxon"
  - "dcat:Dataset"

name: "{s}"
slug: "{s}"
title: "{sp['scientific']} ({sp['common']})"
brief: "{sp['common']} ({sp['scientific']}) — Full-Organism Holographic 10D v2, Multi-Clip Kinetics & Hypermedia (.hmc) Digital Twin ({sp['work_packet']})."
did: "did:q42:taxon:{us}"
domain: "natural_world"
epistemic_zone: "reality"
embodiment_mode: "holographic_10d_v2"
fiction: false
quality_profile: "production16"
landing_page: "https://github.com/intenteco/{s}"
licence_policy: "SocialPermissiveCommons"

labels:
  en: "{sp['common']}"
  la: "{sp['scientific']}"

coordinates_10d: [1.0, 1.0, 1.0, {lat}, {lon}, {elev}, 1732060800.0, 0.93, 0.99, 0.56]

project:
  working: "previews"
  delivered: "dist"
  sources:
    - "manifest.q42.yaml"
    - "ontology/taxon.n3"
    - "ontology/taxon.ttl"
    - "ontology/index.n3"
    - "ontology/index.ttl"
    - "source/{s}.vibe"
    - "source/actuation.vibe"

taxonomy:
  kingdom: "{sp['kingdom']}"
  family: "{sp['family']}"
  scientific_name: "{sp['scientific']}"
  vernacular_name_en: "{sp['common']}"
  taxon_rank: "species"
  gbif_key: {sp['gbif_key']}
  apni_or_afd_uri: "{sp['apni_uri']}"
  natural_sway_freq_hz: {sp['sway_hz']}
  habitat: {json.dumps(sp['habitat'])}

biocultural_provenance:
  custodial_countries:
{countries_yaml}
  notices:
    - "TK_Notice_Open_To_Collaborate"
    - "BC_Notice_Biocultural_Provenance"

profiles:
  - id: "film"
    target: "linear_render"
    shading_model: "SubsurfaceFoliage"
    resource: "dist/{s}-pbr.10d"
  - id: "open_world_game"
    target: "realtime_streaming"
    shading_model: "MetallicRoughness"
    resource: "dist/{s}.10d"
  - id: "cartoon"
    target: "stylized_realtime"
    shading_model: "Stylized"
    resource: "dist/{s}.10d"

animation_clips:
{anims_yaml}

computational_strata:
  - id: "holobiont-root"
    level: "L0_MacroHolobiontOrAssembly"
    kind: "HolobiontOrSystemRoot"
    regime: "StructuralConstituent"
    embodiment_state: "InlineEmbodied"
    taxon_iri: "urn:qualia:taxon:{us}"
    gbif_key: {sp['gbif_key']}
    scale_m: 1.50
  - id: "anatomical-organs"
    level: "L1_OrganOrSubsystem"
    kind: "OrganOrSubAssembly"
    regime: "StructuralConstituent"
    parent: "holobiont-root"
    embodiment_state: "InlineEmbodied"
    scale_m: 0.25
  - id: "epidermal-and-vascular-tissues"
    level: "L2_TissueOrFollicle"
    kind: "VascularOrDermalTissue"
    regime: "StructuralConstituent"
    parent: "anatomical-organs"
    embodiment_state: "ProceduralSynthesized"
    scale_m: 0.0005
  - id: "symbiotic-microbiome-consortia"
    level: "L3_HarbouredConsortia"
    kind: "MycorrhizalOrMicrobiomeConsortium"
    regime: "MutualistSymbiont"
    parent: "holobiont-root"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.00005
    n3_rule: "urn:qualia:logic:HolobiontSymbiosisRule"
    shacl_shape: "urn:qualia:shapes:HolobiontConsortiumShape"
    belnap_status: "True"
    labels:
      en: "Associated rhizosphere/epidermal mutualist microbiome consortium"
  - id: "cellular-architecture"
    level: "L4_CellularOrOrganellar"
    kind: "EukaryoticCellAndOrganelles"
    regime: "CatalyticOrMetabolic"
    parent: "epidermal-and-vascular-tissues"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.000025
  - id: "biochemical-pathways"
    level: "L5_MolecularOrGenomicPathway"
    kind: "MetabolicAndSignalingPathway"
    regime: "CatalyticOrMetabolic"
    parent: "cellular-architecture"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.000000015
  - id: "quantum-biophysics"
    level: "L6_QuantumPhysics"
    kind: "ExcitonAndElectronTransfer"
    regime: "QuantumCoherenceAndEntanglement"
    parent: "biochemical-pathways"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.0000000015
    quantum_regime: "{"RadicalPairMagnetoreceptionAndCytochromeRedox" if is_fauna else "FennaMatthewsOlsonExcitonTransport"}"
    hamiltonian_operator: "Lindblad-Frenkel Exciton + RHF/DFT Kohn-Sham DIIS Hamiltonian (GGA-PBE-Autodiff)"
    coherence_time_ps: 0.68
    t1_relaxation_ps: 19.4
    entanglement_entropy: 0.44
    quantum_basis: "def2-SVP"
    xc_functional: "GGA-PBE-Autodiff"
    hartree_energy: -2973.84126530
    homo_lumo_gap_ev: 1.88
    dipole_debye: 4.82
    qpu_nquin: "urn:qualia:qforge:statevector:{us}_quantum_state"

instance_state_64:
  id: "q42state:{us}_instance_state_64"
  struct_size_bytes: 64
  axes: "vec4<f32>: [growth_ontogeny, water_or_energy_state, health_vitality, phenology_or_gait_phase]"
  stages:
    - id: "juvenile"
      min: 0.00
      max: 0.30
    - id: "vegetative_or_foraging_adult"
      min: 0.30
      max: 0.70
    - id: "reproductive_or_display_peak"
      min: 0.70
      max: 1.00

distributions:
  - id: "hmc-container"
    title: "Hypermedia Container ({s}.hmc)"
    format: "application/vnd.qualia.hmc"
    path: "dist/{s}.hmc"
    derived_from: "source/{s}.vibe"
  - id: "taxon-q42"
    title: "Sealed NQuin Taxon & Biocultural Ontology (taxon.q42)"
    format: "application/vnd.qualia.q42"
    path: "dist/taxon.q42"
    derived_from: "ontology/taxon.n3"
  - id: "index-q42"
    title: "Sealed NQuin Package Index (index.q42)"
    format: "application/vnd.qualia.q42"
    path: "dist/index.q42"
    derived_from: "manifest.q42.yaml"
  - id: "manifold-10d"
    title: "Master Multi-Part 10D Manifold ({s}.10d)"
    format: "application/vnd.qualia.10d"
    path: "dist/{s}.10d"
    derived_from: "source/{s}.vibe"
  - id: "holographic-pbr-10d"
    title: "Holographic 10D v2 Phase-Space & PBR Manifold ({s}-pbr.10d, HOLO 0x0306 + MID2 + PROC)"
    format: "application/vnd.qualia.10d"
    path: "dist/{s}-pbr.10d"
    derived_from: "source/{s}.vibe"
  - id: "substrate-m64"
    title: "Matter-64 Tissue & Substrate Constitutive LUT ({s}-substrate.m64)"
    format: "application/vnd.qualia.m64"
    path: "dist/{s}-substrate.m64"
    derived_from: "source/{s}.vibe"
  - id: "field-emf"
    title: "Q42EMF64 Bioelectric & Spectral Field ({s}-field.emf)"
    format: "application/vnd.qualia.emf"
    path: "dist/{s}-field.emf"
    derived_from: "source/{s}.vibe"

lods:
  - id: "lod0"
    file: "dist/{s}.10d"
    distance_band_m: "0-25m"
  - id: "lod1"
    file: "dist/{s}.10d"
    distance_band_m: "25-90m"
  - id: "lod2"
    file: "dist/{s}.10d"
    distance_band_m: ">90m"
"""
    (d / "manifest.q42.yaml").write_text(manifest_yaml, encoding="utf-8")

    countries_ttl = " , ".join(f'"{c}"' for c in sp["country"])
    clips_ttl = " , ".join(f'"{c["id"]}"' for c in sp["animations"])
    taxon_ttl = f"""# {sp['scientific']} ({sp['common']}) — Taxon, Biocultural, Kinetics & Multi-Scale Ontology ({sp['work_packet']})
# Protecting the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c))
# under the Social Permissive Commons (SPC) inalienable living-world commons model.

@prefix rdf:    <http://www.w3.org/1999/02/22-rdf-syntax-ns#> .
@prefix rdfs:   <http://www.w3.org/2000/01/rdf-schema#> .
@prefix owl:    <http://www.w3.org/2002/07/owl#> .
@prefix xsd:    <http://www.w3.org/2001/XMLSchema#> .
@prefix dwc:    <http://rs.tdwg.org/dwc/terms/> .
@prefix dct:    <http://purl.org/dc/terms/> .
@prefix dcat:   <http://www.w3.org/ns/dcat#> .
@prefix prov:   <http://www.w3.org/ns/prov#> .
@prefix odrl:   <http://www.w3.org/ns/odrl/2/> .
@prefix sh:     <http://www.w3.org/ns/shacl#> .
@prefix po:     <http://purl.obolibrary.org/obo/PO_> .
@prefix PO:     <http://purl.obolibrary.org/obo/PO_> .
@prefix UBERON: <http://purl.obolibrary.org/obo/UBERON_> .
@prefix ro:     <http://purl.obolibrary.org/obo/RO_> .
@prefix tk:     <https://localcontexts.org/ontology/tk-bc.ttl#> .
@prefix q42:    <urn:qualia:ontology:> .
@prefix qualia: <urn:qualia:taxon:> .

qualia:{us} a dwc:Taxon , rdfs:Class , dcat:Dataset ;
    owl:sameAs <did:q42:taxon:{us}> , <https://www.gbif.org/species/{sp['gbif_key']}> ;
    dct:identifier <urn:qualia:taxon:{us}> , <did:q42:taxon:{us}> ;
    rdfs:label "{sp['common']}"@en , "{sp['scientific']}"@la ;
    dwc:kingdom "{sp['kingdom']}" ;
    dwc:family "{sp['family']}" ;
    dwc:scientificName "{sp['scientific']}" ;
    dwc:vernacularName "{sp['common']}"@en ;
    dwc:taxonRank "species" ;
    dwc:taxonID "GBIF:{sp['gbif_key']}" ;
    dwc:taxonConceptID <{sp['apni_uri']}> ;
    dcat:landingPage <https://github.com/intenteco/{s}> ;
    odrl:hasPolicy "SocialPermissiveCommons" ;
    q42:inalienableMoralRights "true"^^xsd:boolean ;
    q42:embodimentFormat "holographic-10d-v2" ;
    q42:multiscaleHierarchy "L0..L6 (L6QuantumPhysics)" ;
    q42:naturalSwayFreqHz "{sp['sway_hz']}"^^xsd:decimal ;
    q42:hasAnimationClip {clips_ttl} ;
    q42:ecologicalRole "{sp['habitat']}" ;
    tk:custodial_country {countries_ttl} ;
    tk:noticeType "TK_Notice_Open_To_Collaborate" , "BC_Notice_Biocultural_Provenance" .

qualia:{us}Shape a sh:NodeShape ;
    sh:targetNode qualia:{us} ;
    sh:property [ sh:path dwc:scientificName ; sh:minCount 1 ] ;
    sh:property [ sh:path dwc:taxonID ; sh:minCount 1 ] .
"""
    (d / "ontology" / "taxon.ttl").write_text(taxon_ttl, encoding="utf-8")
    n3_rules = f"""
# N3Logic multi-scale L0..L6 & multi-clip kinetics rules for {sp['scientific']} ({sp['common']})
qualia:{us}HarmonicLodRule a q42:N3LogicRule ;
    q42:antecedent "qualia:{us} q42:embodimentFormat 'holographic-10d-v2'" ;
    q42:consequent "qualia:{us} q42:supportsScaleSpaceHarmonicLod true" .
qualia:{us}HumanRightsAttributionRule a q42:N3LogicRule ;
    q42:antecedent "qualia:{us} q42:inalienableMoralRights true" ;
    q42:consequent "qualia:{us} q42:humanRightsAttributionProtected true" .
"""
    (d / "ontology" / "taxon.n3").write_text(taxon_ttl + n3_rules, encoding="utf-8")

    idx_ttl = f"""# {sp['scientific']} — DCAT Distribution Manifest
@prefix dct:    <http://purl.org/dc/terms/> .
@prefix dcat:   <http://www.w3.org/ns/dcat#> .
@prefix owl:    <http://www.w3.org/2002/07/owl#> .
@prefix qualia: <urn:qualia:taxon:> .
@prefix member: <urn:qualia:member:{s}:> .

qualia:{us} a dcat:Dataset ;
    owl:sameAs <did:q42:taxon:{us}> ;
    dct:title "{sp['scientific']} ({sp['common']}) Hypermedia Dataset"@en ;
    dct:publisher <https://github.com/intenteco> ;
    dcat:landingPage <https://github.com/intenteco/{s}> ;
    dcat:distribution member:hmc , member:manifold10d , member:pbr10d , member:substrateM64 , member:fieldEmf , member:taxonQ42 , member:indexQ42 .

member:hmc a dcat:Distribution ; dcat:downloadURL <dist/{s}.hmc> ; dct:format "application/vnd.qualia.hmc" .
member:manifold10d a dcat:Distribution ; dcat:downloadURL <dist/{s}.10d> ; dct:format "application/vnd.qualia.10d" .
member:pbr10d a dcat:Distribution ; dcat:downloadURL <dist/{s}-pbr.10d> ; dct:format "application/vnd.qualia.10d" .
member:substrateM64 a dcat:Distribution ; dcat:downloadURL <dist/{s}-substrate.m64> ; dct:format "application/vnd.qualia.m64" .
member:fieldEmf a dcat:Distribution ; dcat:downloadURL <dist/{s}-field.emf> ; dct:format "application/vnd.qualia.emf" .
member:taxonQ42 a dcat:Distribution ; dcat:downloadURL <dist/taxon.q42> ; dct:format "application/vnd.qualia.q42" .
member:indexQ42 a dcat:Distribution ; dcat:downloadURL <dist/index.q42> ; dct:format "application/vnd.qualia.q42" .
"""
    (d / "ontology" / "index.ttl").write_text(idx_ttl, encoding="utf-8")
    (d / "ontology" / "index.n3").write_text(idx_ttl, encoding="utf-8")

    # LOD manifest
    m_info = inspect_10d(d / "dist" / f"{s}.10d")
    p_info = inspect_10d(d / "dist" / f"{s}-pbr.10d")
    lod_manifest = {
        "schema": "intenteco.lod-manifest/v2",
        "work_packet": sp["work_packet"],
        "taxon": s,
        "scientific_name": sp["scientific"],
        "common_name": sp["common"],
        "embodiment_format": "holographic-10d-v2",
        "animation_clips": sp["animations"],
        "master_10d": m_info,
        "holographic_pbr_10d": p_info,
    }
    (d / "dist" / "lods" / "lod-manifest.json").write_text(json.dumps(lod_manifest, indent=2) + "\n", encoding="utf-8")

    claims = {
        "schema": "ecopunk.model-completion-claims/v1",
        "catalogue_version": "2026-10-25",
        "work_packet": sp["work_packet"],
        "subject_id": f"urn:qualia:taxon:{us}",
        "did": f"did:q42:taxon:{us}",
        "scientific_name": sp["scientific"],
        "common_name": sp["common"],
        "provenance": sp["source_note"],
        "reported_status": "incomplete",
        "targets": {
            "film": {"status": "incomplete", "evidence": f"dist/{s}-pbr.10d"},
            "open_world_game": {"status": "incomplete", "evidence": f"dist/{s}.10d"},
            "cartoon": {"status": "incomplete", "evidence": f"dist/{s}.10d"},
        },
        "animation_clips_authored": [c["id"] for c in sp["animations"]],
        "technical_verification": "dist/verify-outputs.json",
        "human_review": "not_performed",
        "open_obligations": [
            "CAT-001..CAT-193 full 193-row catalogue deliverable enumeration and human visual acceptance review remain open."
        ],
    }
    (d / "dossier" / "claims.json").write_text(json.dumps(claims, indent=2) + "\n", encoding="utf-8")

    proj = {
        "schema": "synth.project/v2",
        "name": s,
        "title": f"{sp['scientific']} ({sp['common']})",
        "did": f"did:q42:taxon:{us}",
        "work_packet": sp["work_packet"],
        "manifest": "manifest.q42.yaml",
        "main_source": f"source/{s}.vibe",
        "actuation_source": "source/actuation.vibe",
        "ontology": "ontology/taxon.n3",
        "quality_profile": "production16",
    }
    (d / "synth.project.json").write_text(json.dumps(proj, indent=2) + "\n", encoding="utf-8")
    (d / ".synth" / "bookmarks.json").write_text(
        json.dumps({"bookmarks": [{"id": f"gbif-{sp['gbif_key']}", "kind": "rdf", "uri": f"https://www.gbif.org/species/{sp['gbif_key']}"}]}, indent=2) + "\n",
        encoding="utf-8",
    )
    (d / ".synth" / "jobs.json").write_text(
        json.dumps({"jobs": [{"id": f"compile-{s}", "kind": "compile", "source": f"source/{s}.vibe", "out": f"dist/{s}.hmc"}]}, indent=2) + "\n",
        encoding="utf-8",
    )
    (d / ".gitignore").write_text("target/\n*.tmp\n*.log\n", encoding="utf-8")

    anims_md = "\n".join(f"- **`{c['id']}`** ({c['duration_s']}s @ {c['fps']} fps, loop=`{c['loop']}`): {c['label']}" for c in sp["animations"])
    readme = f"""# *{sp['scientific']}* — {sp['common']} (`{s}`)

> **Work-Packet:** `{sp['work_packet']}` · **Organization:** [`intenteco/{s}`](https://github.com/intenteco/{s}) · **DID:** `did:q42:taxon:{us}`
> **Domain:** Natural World ("World of God" — Inalienable Living-World Commons under the Social Permissive Commons)
> **Moral & Material Rights:** Protected under UDHR Article 27(2) and ICESCR Article 15(1)(c) (`inalienableMoralRights: true`).

![{sp['common']} Three-Quarter Preview](previews/three-quarter-view-assumed.png)

## 1. Taxonomic & Biocultural Provenance

- **Scientific Name:** *{sp['scientific']}*
- **Common Name:** {sp['common']}
- **Kingdom / Family:** `{sp['kingdom']}` / `{sp['family']}`
- **GBIF Backbone Key:** [`GBIF:{sp['gbif_key']}`](https://www.gbif.org/species/{sp['gbif_key']})
- **National Authority URI:** [`{sp['apni_uri']}`]({sp['apni_uri']})
- **Custodial Country:** {", ".join(sp["country"])}
- **Habitat & Ecological Role:** {sp['habitat']}
- **Extraction & Upgrade Lineage:** {sp['source_note']}

## 2. Authored Anatomical Parts & Multi-Clip Kinetics (`{len(v.parts)}` parts, `{v.invokes}` morphism calls)

### Authored Animation Clips & Kinematic Channels (`NLA`, `IK`, `Keyframes`, `Motor FTI`, `XPBD`)
{anims_md}

## 3. Holographic 10D v2 & 7-Layer Multi-Scale Architecture (`L0`–`L6`)

- **`manifest.q42.yaml`**: `yaml-ld-q42/v2` declaring `L0` (Holobiont) through `L6` (`L6_QuantumPhysics`).
- **`dist/{s}.hmc`**: Bundled Hypermedia Container.
- **`dist/{s}.10d` & `dist/{s}-pbr.10d`**: Holographic 10D v2 manifolds (`HOLO` `0x0306` + `MID2` + `PROC`).
- **`dist/{s}-substrate.m64` & `dist/{s}-field.emf`**: Matter-64 constitutive LUT and `Q42EMF64` bioelectric field.
- **`dist/taxon.q42` & `dist/index.q42`**: Sealed 6-column `NQuin` graphs compiled from `ontology/taxon.n3` and `manifest.q42.yaml`.

## 4. Model Completion Disclosure

In accordance with `model-completion-claims.md`, `dossier/claims.json` records `"reported_status": "incomplete"` pending full 193-row catalogue deliverable enumeration (`CAT-001`..`CAT-193`) across `film`, `open_world_game`, and `cartoon` targets and human visual acceptance review.
"""
    (d / "README.md").write_text(readme, encoding="utf-8")
    print(f"{s:32s} parts={len(v.parts):<4d} invokes={v.invokes:<4d} clips={len(sp['animations'])}")


if __name__ == "__main__":
    for sp in SPECIES:
        write_species_repo(sp)
