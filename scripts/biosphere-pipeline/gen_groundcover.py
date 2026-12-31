"""Parametric groundcover vibe generator (WEB-WP-16G).

Reads species-registry.json (+ sources/<slug>.json when present) and writes, per species,
C:/github/eco-intent/<slug>/{source/<slug>.vibe, source/actuation.vibe, ontology/*.ttl,
.synth/*.json, synth.project.json, dossier/claims.json, README.md, .gitignore}.

Geometry is authored only with catalog morphisms (loft, revolve, evaluate_field,
instance_on_points, realize_instances, sweep_assembly_profile). No botanical-organ
scaffolds are used. Deterministic: the RNG is seeded from the slug.

Usage: python tools/gen_groundcover.py [slug ...]
"""
import json, math, random, struct, sys, hashlib, pathlib, datetime

PIPE = pathlib.Path(__file__).resolve().parents[1]
ECO = PIPE.parent
REG = json.loads((PIPE / "species-registry.json").read_text(encoding="utf-8-sig"))
UP = (0.0, 1.0, 0.0)


# ---------------------------------------------------------------- vector helpers
def add(a, b): return (a[0] + b[0], a[1] + b[1], a[2] + b[2])
def sub(a, b): return (a[0] - b[0], a[1] - b[1], a[2] - b[2])
def mul(a, s): return (a[0] * s, a[1] * s, a[2] * s)
def dot(a, b): return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def norm(a):
    l = math.sqrt(dot(a, a)) or 1e-9
    return (a[0] / l, a[1] / l, a[2] / l)
def dirv(az, phi, down=False):
    """phi = angle from vertical (0 = straight up / straight down when down=True)."""
    y = -math.cos(phi) if down else math.cos(phi)
    return (math.sin(phi) * math.cos(az), y, math.sin(phi) * math.sin(az))
def fmt(p): return "[%.4f, %.4f, %.4f]" % p
def f2(p): return "[%.5f, %.5f]" % p


def grow(base, az, length, n, phi0, droop, down=False, floor=0.0015, wobble=0.0, rng=None):
    """Integrate a gravitropic arc: phi(t) = phi0 + droop * t^2 (clamped)."""
    pts, p = [base], base
    for i in range(n):
        t = (i + 0.5) / n
        phi = max(0.0, min(2.7, phi0 + droop * t * t))
        a = az + (rng.uniform(-wobble, wobble) if rng and wobble else 0.0)
        p = add(p, mul(dirv(a, phi, down), length / n))
        if not down and p[1] < floor:
            p = (p[0], floor, p[2])
        pts.append(p)
    return pts


def frame(pts, i):
    a = pts[max(0, i - 1)]
    b = pts[min(len(pts) - 1, i + 1)]
    t = norm(sub(b, a))
    s = cross(t, UP)
    if dot(s, s) < 1e-8:
        s = (1.0, 0.0, 0.0)
    s = norm(s)
    n = norm(cross(s, t))
    return t, s, n


def tube(pts, r0, r1, k=6):
    secs = []
    for i, p in enumerate(pts):
        u = i / (len(pts) - 1)
        r = r0 + (r1 - r0) * u
        _, s, n = frame(pts, i)
        secs.append([add(p, add(mul(s, r * math.cos(2 * math.pi * j / k)), mul(n, r * math.sin(2 * math.pi * j / k))))
                     for j in range(k)])
    return secs


def blade(pts, wfun, thick, fold=0.25, wfun_r=None):
    """Flat lens ribbon. wfun(t) half-width on the left, wfun_r on the right (default symmetric)."""
    secs = []
    for i, p in enumerate(pts):
        u = i / (len(pts) - 1)
        wl = max(wfun(u), 0.00025)
        wr = max((wfun_r or wfun)(u), 0.00025)
        th = max(thick * (1.0 - 0.7 * u), 0.00015)
        _, s, n = frame(pts, i)
        loc = [(-wl, fold * wl), (-0.5 * wl, th), (0.5 * wr, th), (wr, fold * wr), (0.5 * wr, -th), (-0.5 * wl, -th)]
        secs.append([add(p, add(mul(s, a), mul(n, b))) for a, b in loc])
    return secs


def transverse_leaf(c, fwd_az, R, back, front, k=11, thick=0.0005, cup=0.12):
    """Flat leaf lofted across its width (side axis); back(x)/front(x) give the outline along forward axis."""
    f = (math.cos(fwd_az), 0.0, math.sin(fwd_az))
    s = (-math.sin(fwd_az), 0.0, math.cos(fwd_az))
    secs = []
    for i in range(k):
        x = -R * 0.98 + 1.96 * R * i / (k - 1)
        zb, zf = back(x), front(x)
        if zf - zb < 0.0006:
            m = 0.5 * (zf + zb); zb, zf = m - 0.0003, m + 0.0003
        d = zf - zb
        y = cup * R * (x / R) ** 2
        loc = [(zb, 0.0), (zb + 0.25 * d, thick), (zb + 0.75 * d, thick), (zf, 0.0), (zb + 0.75 * d, -thick), (zb + 0.25 * d, -thick)]
        secs.append([add(add(c, mul(s, x)), add(mul(f, a), (0.0, y + b, 0.0))) for a, b in loc])
    return secs


# ---------------------------------------------------------------- vibe emitter
class Vibe:
    def __init__(self, slug):
        self.slug = slug
        self.lines = []
        self.parts = []
        self.n = 0

    def _sec(self, secs):
        return "[" + ", ".join("[" + ", ".join(fmt(p) for p in ring) + "]" for ring in secs) + "]"

    def loft(self, name, secs, interp="cubic"):
        self.lines.append(f'let {name} = capability.invoke("hypermedia.manifold.loft", {{\n'
                          f'    interpolation: "{interp}", samples: 1, caps: true,\n    sections: {self._sec(secs)}\n}});\n')
        return name

    def revolve(self, name, prof, segments=20):
        # Revolve rejects non-positive radii; close the axis with a hairline radius and caps: true.
        pts = ", ".join(f2((max(p[0], 0.00008), p[1])) for p in prof)
        self.lines.append(f'let {name} = capability.invoke("hypermedia.manifold.revolve", {{ points: [{pts}], segments: {segments}, caps: true }});\n')
        return name

    def field(self, name, mesh, amp, freq):
        self.lines.append(f'let {name}_f = capability.invoke("hypermedia.manifold.evaluate_field", {{ mesh: {mesh}, domain: "point", '
                          f'expression: "radial_wave", amplitude: {amp}, frequency: {freq}, apply_displacement: true }});\n'
                          f'let {name} = {name}_f.mesh;\n')
        return name

    def instance(self, name, proto, points, scales=None):
        pts = ", ".join(fmt(p) for p in points)
        sc = ""
        if scales:
            sc = ", scales: [" + ", ".join(fmt((s, s, s)) for s in scales) + "]"
        self.lines.append(f'let {name}_inst = capability.invoke("hypermedia.manifold.instance_on_points", {{ prototype: {proto}, points: [{pts}]{sc} }});\n'
                          f'let {name} = capability.invoke("hypermedia.manifold.realize_instances", {{ instances: {name}_inst }});\n')
        return name

    def part(self, key, mesh, po, color, rough=0.6, parent=None):
        self.parts.append((key, mesh, po, color, rough, parent))

    def comment(self, txt):
        self.lines.append(f"\n// {txt}\n")


def col(c, j=0.0, rng=None):
    if rng and j:
        c = [max(0.0, min(1.0, x + rng.uniform(-j, j))) for x in c]
    return list(c)


# ---------------------------------------------------------------- shared organs
def emit_roots(v, rng, kind, depth, crown_r, n=16, root_col=(0.42, 0.32, 0.22)):
    v.comment(f"Root system ({kind}), depth {depth} m")
    if kind in ("taproot", "tubers"):
        if kind == "taproot":
            pts = grow((0, -0.005, 0), rng.uniform(0, 6.28), depth, 7, 0.05, 0.25, down=True, wobble=0.6, rng=rng)
            v.part("taproot", v.loft("taproot", tube(pts, crown_r * 0.75, 0.0008, 8)), "PO:0020127", [0.72, 0.62, 0.46], 0.85, "crown")
        else:
            for i in range(4):
                az = i * 1.57 + rng.uniform(-0.3, 0.3)
                top = (math.cos(az) * 0.01, -0.02, math.sin(az) * 0.01)
                pts = grow(top, az, depth * rng.uniform(0.8, 1.1), 8, 0.35, 0.1, down=True, rng=rng)
                secs = []
                for j, p in enumerate(pts):
                    u = j / (len(pts) - 1)
                    r = 0.0015 + 0.009 * math.sin(math.pi * min(1.0, u * 1.1)) ** 0.8
                    secs.append(tube([pts[max(0, j - 1)], p, pts[min(len(pts) - 1, j + 1)]], r, r)[1])
                v.part(f"root_tuber_{i}", v.loft(f"root_tuber_{i}", secs), "PO:0025523", [0.86, 0.80, 0.68], 0.7, "crown")
        n = n // 2
    for i in range(n):
        az = 2 * math.pi * i / n + rng.uniform(-0.3, 0.3)
        start = (math.cos(az) * crown_r * 0.7, -0.01, math.sin(az) * crown_r * 0.7)
        L = depth * rng.uniform(0.5, 1.0) * (0.6 if kind != "fibrous" else 1.0)
        pts = grow(start, az, L, 6, rng.uniform(0.3, 0.9), -0.2, down=True, wobble=0.5, rng=rng)
        v.part(f"root_{i}", v.loft(f"root_{i}", tube(pts, 0.0016, 0.0003, 5)), "PO:0000042", list(root_col), 0.92, "crown")


def emit_crown(v, r, y0=-0.03, y1=0.012, c=(0.36, 0.28, 0.18)):
    secs = []
    for y, s in ((y0, 0.6), (y0 * 0.4, 1.0), (0.0, 1.05), (y1, 0.75)):
        secs.append([(r * s * math.cos(2 * math.pi * j / 12), y, r * s * math.sin(2 * math.pi * j / 12)) for j in range(12)])
    v.part("crown", v.loft("crown", secs), "PO:0025025", list(c), 0.9)


def ray_set(v, rng, tag, centre_h, ring_r, n, length, width, phi, colr, po, points, scales, parent, curl=0.15, offset=0.0, thick=0.0003):
    """Radial organ whorl: one prototype per angle, instanced on every head point."""
    for i in range(n):
        az = 2 * math.pi * i / n + offset
        base = (math.cos(az) * ring_r, centre_h, math.sin(az) * ring_r)
        pts = grow(base, az, length, 5, phi, curl)
        w = lambda u, W=width: W * (0.55 + 0.45 * math.sin(math.pi * min(1.0, 0.25 + u))) * (1.0 - 0.25 * u ** 4)
        proto = v.loft(f"{tag}_proto_{i}", blade(pts, w, thick, fold=0.1))
        v.part(f"{tag}_{i}", v.instance(f"{tag}_{i}", proto, points, scales), po, colr, 0.55, parent)


# ---------------------------------------------------------------- archetypes
def arch_tussock(v, sp, rng):
    m = sp["morph"]
    crown_r = 0.02 + 0.0007 * m["n_blades"]
    emit_crown(v, crown_r)
    emit_roots(v, rng, "fibrous", m["root_depth"], crown_r, n=20)
    v.comment("Leaf blades: inner erect / mid arching / outer senescent")
    nb = m["n_blades"]
    for i in range(nb):
        u = i / nb
        cls, phi0, droop, c = ("inner", rng.uniform(0.05, 0.3), rng.uniform(0.3, 0.7), m["c_leaf"]) if u < 0.4 else \
            ("mid", rng.uniform(0.3, 0.55), rng.uniform(0.8, 1.3), m["c_leaf"]) if u < 0.75 else \
            ("outer", rng.uniform(0.5, 0.85), rng.uniform(1.3, 1.9), m["c_dry"])
        az = i * 2.39996 + rng.uniform(-0.2, 0.2)
        base = (math.cos(az) * crown_r * 0.6, 0.01, math.sin(az) * crown_r * 0.6)
        L = m["leaf_len"] * rng.uniform(0.75, 1.25) * (1.15 if cls == "outer" else 1.0)
        pts = grow(base, az, L, 7, phi0, droop, rng=rng, wobble=0.05)
        bw = m["blade_w"] * rng.uniform(0.8, 1.15)
        w = lambda t, W=bw: W * (1.0 - t ** 1.6) + 0.0002
        v.part(f"blade_{cls}_{i}", v.loft(f"blade_{cls}_{i}", blade(pts, w, bw * 0.25, fold=0.35)), "PO:0025034",
               col(c, 0.04, rng), 0.55, "crown")
    v.comment(f"Flowering culms and inflorescence ({m['inflo']})")
    inflo = m["inflo"]
    spk_pts, spk_sc, awn_pts = [], [], []
    for ci in range(m["n_culms"]):
        az = ci * 2.39996 * 1.3 + rng.uniform(-0.3, 0.3)
        base = (math.cos(az) * crown_r * 0.3, 0.01, math.sin(az) * crown_r * 0.3)
        L = m["culm_len"] * rng.uniform(0.82, 1.1)
        droop = {"nodding_raceme": rng.uniform(1.0, 1.5), "panicle_fluffy": 0.25, "awned_panicle": 0.35}.get(inflo, 0.12)
        pts = grow(base, az, L, 10, rng.uniform(0.04, 0.28), droop, rng=rng)
        v.part(f"culm_{ci}", v.loft(f"culm_{ci}", tube(pts, 0.0014, 0.0007, 6)), "PO:0009047", m["c_culm"], 0.6, "crown")
        tip = pts[-1]
        if inflo == "panicle_fluffy":
            for k in range(9):
                t = 1.0 - k * 0.022
                p = add(pts[-1], mul(sub(pts[-2], pts[-1]), k * 0.55))
                off = (rng.uniform(-0.008, 0.008), rng.uniform(-0.004, 0.004), rng.uniform(-0.008, 0.008))
                spk_pts.append(add(p, off)); spk_sc.append(rng.uniform(0.8, 1.15))
        elif inflo == "nodding_raceme":
            for k in range(6):
                p = pts[-1 - k]
                spk_pts.append(add(p, (rng.uniform(-0.003, 0.003), -0.004, rng.uniform(-0.003, 0.003)))); spk_sc.append(rng.uniform(0.85, 1.1))
        elif inflo == "awned_panicle":
            for b in range(4):
                ba = az + rng.uniform(-1.2, 1.2)
                bp = pts[-2 - b]
                br = grow(bp, ba, rng.uniform(0.035, 0.07), 4, rng.uniform(0.35, 0.7), 0.4, rng=rng)
                v.part(f"panicle_branch_{ci}_{b}", v.loft(f"panicle_branch_{ci}_{b}", tube(br, 0.0005, 0.0003, 5)), "PO:0006321", m["c_culm"], 0.6, f"culm_{ci}")
                for q in (br[-1], br[-3]):
                    spk_pts.append(q); spk_sc.append(rng.uniform(0.9, 1.1))
                    seg1 = grow(add(q, (0, 0.009, 0)), ba, 0.018, 3, 0.15, 0.0, rng=rng)
                    seg2 = grow(seg1[-1], ba + rng.uniform(-2.5, 2.5), m.get("awn_len", 0.06) - 0.018, 5, rng.uniform(0.9, 1.6), 0.5, rng=rng)
                    k = len(awn_pts); awn_pts.append(1)
                    v.part(f"awn_{ci}_{k}", v.loft(f"awn_{ci}_{k}", tube(seg1 + seg2[1:], 0.00035, 0.00012, 4)), "PO:0025345", [0.62, 0.50, 0.34], 0.5, f"culm_{ci}")
        elif inflo == "spike_distichous":
            t0 = pts[-1]
            T = norm(sub(pts[-1], pts[-4]))
            s = norm(cross(T, UP))
            for k in range(12):
                p = add(t0, mul(T, -0.013 * k))
                side = 1 if k % 2 == 0 else -1
                d = norm(add(T, mul(s, 0.45 * side)))
                sp_pts = [p, add(p, mul(d, 0.007)), add(p, mul(d, 0.014))]
                w = lambda u: 0.0028 * math.sin(math.pi * min(1.0, 0.12 + u * 0.88))
                v.part(f"spikelet_{ci}_{k}", v.loft(f"spikelet_{ci}_{k}", blade(sp_pts, w, 0.0012, fold=0.0)), "PO:0009051", col(m["c_spikelet"], 0.03, rng), 0.5, f"culm_{ci}")
    if inflo == "panicle_fluffy":
        proto = v.revolve("spikelet_proto", [(0.0, -0.002), (0.0022, 0.0), (0.0034, 0.004), (0.0030, 0.008), (0.0014, 0.011), (0.0, 0.012)], 12)
        proto = v.field("spikelet_hairs", proto, 0.0006, 22.0)
        v.part("spikelets_hairy", v.instance("spikelets", proto, spk_pts, spk_sc), "PO:0009051", m["c_spikelet"], 0.85)
    elif inflo == "nodding_raceme":
        proto = v.revolve("spikelet_proto", [(0.0, 0.0), (0.0009, -0.002), (0.0014, -0.007), (0.0008, -0.012), (0.0, -0.014)], 10)
        v.part("spikelets_pendulous", v.instance("spikelets", proto, spk_pts, spk_sc), "PO:0009051", m["c_spikelet"], 0.6)
        awn = v.revolve("awn_proto", [(0.0, -0.013), (0.00035, -0.014), (0.0001, -0.038), (0.0, -0.039)], 6)
        v.part("awns", v.instance("awns", awn, spk_pts, spk_sc), "PO:0025345", [0.56, 0.48, 0.30], 0.5)
    elif inflo == "awned_panicle":
        proto = v.revolve("floret_proto", [(0.0, 0.0), (0.0008, 0.002), (0.0011, 0.006), (0.0006, 0.009), (0.0, 0.0095)], 10)
        v.part("florets", v.instance("florets", proto, spk_pts, spk_sc), "PO:0009051", m["c_spikelet"], 0.55)


def leaf_widths(form, W, rng):
    def saw(x):
        x = x % 1.0
        return x / 0.18 if x < 0.18 else 1.0 - (x - 0.18) / 0.82
    if form == "runcinate":
        base = lambda t: W * (0.2 + 0.8 * math.sin(math.pi * min(1.0, t ** 0.75)))
        L = lambda t: base(t) * (0.28 + 0.72 * saw(4.5 * t)) if t < 0.78 else W * 0.9 * (1.0 - t) / 0.22 + 0.0004
        R = lambda t: base(t) * (0.28 + 0.72 * saw(4.5 * t + 0.5)) if t < 0.78 else W * 0.9 * (1.0 - t) / 0.22 + 0.0004
        return L, R, 30, "linear"
    if form == "lobed":
        base = lambda t: W * (0.25 + 0.75 * math.sin(math.pi * min(1.0, t ** 0.7)))
        L = lambda t: base(t) * (0.55 + 0.45 * abs(math.sin(3.5 * math.pi * t)))
        R = lambda t: base(t) * (0.55 + 0.45 * abs(math.sin(3.5 * math.pi * t + 0.8)))
        return L, R, 26, "linear"
    if form == "linear":
        f = lambda t: W * (0.6 + 0.4 * math.sin(math.pi * min(1.0, t * 1.4))) * (1.0 - t ** 3) ** 0.5
        return f, None, 9, "cubic"
    f = lambda t: W * math.sin(math.pi * min(1.0, t ** 0.65)) * (1.0 - 0.1 * t)
    return f, None, 9, "cubic"


def capitulum(v, rng, m, head_pts, head_sc, parent="crown"):
    r = m["head_r"]
    inv = v.revolve("involucre_proto", [(0.0, -0.002), (0.25 * r, 0.0), (0.38 * r, 0.25 * r), (0.42 * r, 0.5 * r), (0.4 * r, 0.62 * r), (0.0, 0.6 * r)], 16)
    v.part("involucres", v.instance("involucres", inv, head_pts, head_sc), "PO:0009034", [0.30, 0.44, 0.18], 0.6, parent)
    disc = v.revolve("disc_proto", [(0.0, 0.55 * r), (0.32 * r, 0.6 * r), (0.2 * r, 0.75 * r), (0.0, 0.8 * r)], 16)
    v.part("disc_florets", v.instance("disc_florets", disc, head_pts, head_sc), "PO:0009049", [c * 0.9 for c in m["c_flower"]], 0.7, parent)
    ray_set(v, rng, "ligule_outer", 0.58 * r, 0.32 * r, 22, 0.9 * r, 0.17 * r, 1.42, m["c_flower"], "PO:0009049", head_pts, head_sc, parent, curl=-0.1)
    ray_set(v, rng, "ligule_inner", 0.66 * r, 0.24 * r, 15, 0.62 * r, 0.14 * r, 1.0, m["c_flower"], "PO:0009049", head_pts, head_sc, parent, curl=0.1, offset=0.21)


def arch_rosette(v, sp, rng):
    m = sp["morph"]
    emit_crown(v, 0.012, y0=-0.02, y1=0.008, c=(0.40, 0.34, 0.22))
    emit_roots(v, rng, m["root"], m["root_depth"], 0.012, n=18 if m["root"] == "fibrous" else 10)
    v.comment(f"Rosette leaves ({m['leaf_form']})")
    L_fn, R_fn, ns, interp = leaf_widths(m["leaf_form"], m["leaf_w"], rng)
    for i in range(m["n_leaves"]):
        az = i * 2.39996
        L = m["leaf_len"] * rng.uniform(0.6, 1.15)
        pts = grow((math.cos(az) * 0.006, 0.006, math.sin(az) * 0.006), az, L, ns - 1, m["leaf_tilt"] * rng.uniform(0.85, 1.1), rng.uniform(0.1, 0.35), rng=rng)
        v.part(f"leaf_{i}", v.loft(f"leaf_{i}", blade(pts, L_fn, 0.0007, fold=0.12, wfun_r=R_fn), interp), "PO:0025034", col(m["c_leaf"], 0.035, rng), 0.55, "crown")
    v.comment("Scapes and heads")
    heads, clocks, buds, hs = [], [], [], []
    tips = []
    for si in range(m["n_scapes"]):
        az = si * 2.39996 * 1.7 + 0.4
        L = m["scape_len"] * rng.uniform(0.6, 1.1)
        pts = grow((math.cos(az) * 0.004, 0.005, math.sin(az) * 0.004), az, L, 7, rng.uniform(0.08, 0.35), rng.uniform(-0.15, 0.15), rng=rng)
        rad = 0.0024 if m["leaf_form"] == "runcinate" else 0.0016
        v.part(f"scape_{si}", v.loft(f"scape_{si}", tube(pts, rad, rad * 0.75, 7)), "PO:0025022", m["c_scape"], 0.5, "crown")
        if m["branched"]:
            for b in range(2):
                bp = pts[4]
                br = grow(bp, az + (b - 0.5) * 1.6, L * 0.45, 5, 0.45, -0.3, rng=rng)
                v.part(f"scape_{si}_br{b}", v.loft(f"scape_{si}_br{b}", tube(br, rad * 0.8, rad * 0.6, 6)), "PO:0025022", m["c_scape"], 0.5, f"scape_{si}")
                tips.append(br[-1])
        tips.append(pts[-1])
    rng.shuffle(tips)
    for k, t in enumerate(tips):
        if k < m["n_clocks"]:
            clocks.append(t)
        elif k < m["n_clocks"] + m["n_buds"]:
            buds.append(t)
        else:
            heads.append(t); hs.append(rng.uniform(0.85, 1.15))
    if m["head"] == "ligulate":
        if heads:
            capitulum(v, rng, m, heads, hs)
        if clocks:
            r = m["head_r"] * 0.95
            pap = v.revolve("pappus_proto", [(0.0, 0.0)] + [(r * math.sin(a), r + 0.004 - r * math.cos(a)) for a in [x * math.pi / 10 for x in range(1, 10)]] + [(0.0, 2 * r + 0.004)], 24)
            pap = v.field("pappus_clock", pap, 0.0011, 26.0)
            v.part("seed_clocks", v.instance("seed_clocks", pap, clocks), "PO:0025253", [0.94, 0.94, 0.90], 0.95)
        if buds:
            r = m["head_r"]
            bud = v.revolve("bud_proto", [(0.0, 0.0), (0.3 * r, 0.1 * r), (0.38 * r, 0.6 * r), (0.2 * r, 1.2 * r), (0.0, 1.35 * r)], 14)
            v.part("buds", v.instance("buds", bud, buds), "PO:0000055", [0.30, 0.44, 0.20], 0.6)
    elif m["head"] == "spike":
        r = m["head_r"]
        spk = v.revolve("spike_proto", [(0.0, 0.0), (0.7 * r, 0.002), (r, 0.008), (r, 0.022), (0.7 * r, 0.028), (0.0, 0.031)], 14)
        spk = v.field("spike_florets", spk, 0.0004, 30.0)
        v.part("flower_spikes", v.instance("flower_spikes", spk, heads, hs), "PO:0009049", m["c_flower"], 0.75)
        for i in range(10):
            az = 2 * math.pi * i / 10
            base = (math.cos(az) * r, 0.010 + 0.002 * (i % 2), math.sin(az) * r)
            pts = grow(base, az, 0.006, 3, 1.4, -0.4)
            proto = v.loft(f"stamen_proto_{i}", tube(pts, 0.00035, 0.0007, 5))
            v.part(f"stamen_ring_{i}", v.instance(f"stamen_ring_{i}", proto, heads, hs), "PO:0009029", [0.95, 0.93, 0.82], 0.6)


def arch_stolon(v, sp, rng):
    m = sp["morph"]
    emit_crown(v, 0.006, y0=-0.01, y1=0.005, c=list(m["c_stem"]))
    v.comment("Stolons, nodal roots, petioles and leaves")
    node_pts, idx = [], 0
    for si in range(m["n_stolons"]):
        az = 2 * math.pi * si / m["n_stolons"] + rng.uniform(-0.3, 0.3)
        L = m["stolon_len"] * rng.uniform(0.7, 1.1)
        pts = grow((0, 0.003, 0), az, L, 10, math.pi / 2, 0.0, floor=0.003, wobble=0.25, rng=rng)
        pts = [(p[0], 0.003 + 0.002 * math.sin(j * 1.3), p[2]) for j, p in enumerate(pts)]
        v.part(f"stolon_{si}", v.loft(f"stolon_{si}", tube(pts, 0.0016, 0.0011, 6)), "PO:0003023", m["c_stem"], 0.6, "crown")
        for j in range(2, len(pts), 2):
            node_pts.append((pts[j], az, si))
    for k, (p, az, si) in enumerate(node_pts):
        rp = grow(p, rng.uniform(0, 6.28), m["root_depth"] * rng.uniform(0.25, 0.5), 4, rng.uniform(0.5, 1.0), 0.4, down=True, wobble=0.4, rng=rng)
        v.part(f"nodal_root_{k}", v.loft(f"nodal_root_{k}", tube(rp, 0.0007, 0.0002, 5)), "PO:0000042", [0.70, 0.62, 0.48], 0.9, f"stolon_{si}")
        for q in range(2):
            paz = az + rng.uniform(-1.4, 1.4)
            pet = grow(p, paz, m["petiole_len"] * rng.uniform(0.55, 1.1), 5, rng.uniform(0.15, 0.5), 0.5, rng=rng)
            v.part(f"petiole_{k}_{q}", v.loft(f"petiole_{k}_{q}", tube(pet, 0.0007, 0.0005, 5)), "PO:0020038", m["c_stem"], 0.55, f"stolon_{si}")
            tip = pet[-1]
            R = m["leaf_r"] * rng.uniform(0.7, 1.15)
            laz = paz + rng.uniform(-0.4, 0.4)
            if m["leaf_form"] == "trifoliate":
                for f in range(3):
                    fa = laz + (f - 1) * 2.15
                    lp = grow(tip, fa, R * 1.5, 6, 1.45, 0.15)
                    w = lambda t, R=R: R * 0.62 * (t ** 0.55) * max(0.0, 1.0 - t ** 5) ** 0.5 + 0.0003
                    v.part(f"leaflet_{k}_{q}_{f}", v.loft(f"leaflet_{k}_{q}_{f}", blade(lp, w, 0.0004, fold=0.08)), "PO:0025034", col(m["c_leaf"], 0.03, rng), 0.5, f"petiole_{k}_{q}")
            else:
                cy = 0.85 * R
                back = lambda x, R=R, cy=cy: cy - math.sqrt(max(R * R - x * x, 0)) + 0.38 * R * max(0.0, 1.0 - abs(x) / (0.32 * R))
                front = lambda x, R=R, cy=cy: cy + math.sqrt(max(R * R - x * x, 0))
                c = add(tip, mul((math.cos(laz), 0, math.sin(laz)), -0.15 * R))
                v.part(f"leaf_{k}_{q}", v.loft(f"leaf_{k}_{q}", transverse_leaf(c, laz, R, back, front)), "PO:0025034", col(m["c_leaf"], 0.03, rng), 0.45, f"petiole_{k}_{q}")
    v.comment("Flowers")
    rng.shuffle(node_pts)
    heads = []
    for h, (p, az, si) in enumerate(node_pts[:m["n_heads"]]):
        ped = grow(p, az + rng.uniform(-1, 1), m["peduncle_len"] * rng.uniform(0.8, 1.15), 5, rng.uniform(0.05, 0.3), 0.2, rng=rng)
        v.part(f"peduncle_{h}", v.loft(f"peduncle_{h}", tube(ped, 0.0008, 0.0006, 5)), "PO:0009053", m["c_stem"], 0.55, f"stolon_{si}")
        heads.append(ped[-1])
    r = m["head_r"]
    if m["leaf_form"] == "trifoliate":
        hp = v.revolve("clover_head_proto", [(0.0, 0.0)] + [(r * math.sin(a), r - r * math.cos(a)) for a in [x * math.pi / 8 for x in range(1, 8)]] + [(0.0, 2 * r)], 18)
        hp = v.field("clover_florets", hp, 0.0012, 16.0)
        v.part("flower_heads", v.instance("flower_heads", hp, heads), "PO:0009049", m["c_flower"], 0.6)
    else:
        fp = v.revolve("flower_proto", [(0.0, 0.0), (0.4 * r, 0.3 * r), (r, 1.0 * r), (1.3 * r, 1.4 * r), (0.0, 1.0 * r)], 10)
        v.part("flowers", v.instance("flowers", fp, heads), "PO:0009046", m["c_flower"], 0.6)


def arch_bell(v, sp, rng):
    m = sp["morph"]
    emit_crown(v, 0.008, y0=-0.015, y1=0.006)
    emit_roots(v, rng, "taproot", m["root_depth"], 0.008, n=8)
    v.comment("Basal leaves")
    for i in range(14):
        az = i * 2.39996
        pts = grow((0, 0.004, 0), az, m["leaf_len"] * rng.uniform(0.6, 1.2), 5, rng.uniform(0.5, 1.2), 0.3, rng=rng)
        w = lambda t: 0.0018 * math.sin(math.pi * min(1.0, t ** 0.6)) + 0.0002
        v.part(f"leaf_{i}", v.loft(f"leaf_{i}", blade(pts, w, 0.0003)), "PO:0025034", col(m["c_leaf"], 0.03, rng), 0.55, "crown")
    v.comment("Wiry stems and upturned bells")
    tips = []
    for si in range(m["n_stems"]):
        az = si * 2.39996 * 1.4
        L = m["stem_len"] * rng.uniform(0.7, 1.1)
        pts = grow((0, 0.004, 0), az, L, 8, rng.uniform(0.08, 0.4), rng.uniform(-0.2, 0.25), wobble=0.15, rng=rng)
        v.part(f"stem_{si}", v.loft(f"stem_{si}", tube(pts, 0.0009, 0.0005, 5)), "PO:0009047", m["c_stem"], 0.55, "crown")
        tips.append(pts[-1])
        if rng.random() < 0.4:
            br = grow(pts[5], az + rng.uniform(-1.2, 1.2), L * 0.35, 4, 0.5, -0.3, rng=rng)
            v.part(f"stem_{si}_br", v.loft(f"stem_{si}_br", tube(br, 0.0006, 0.0004, 5)), "PO:0009047", m["c_stem"], 0.55, f"stem_{si}")
            tips.append(br[-1])
        for c in range(2):
            p = pts[1 + c]
            lp = grow(p, az + (1 if c else -1) * 1.2, 0.02, 3, 0.9, 0.1)
            w = lambda t: 0.001 * math.sin(math.pi * min(1.0, t ** 0.6)) + 0.0002
            v.part(f"cauline_leaf_{si}_{c}", v.loft(f"cauline_leaf_{si}_{c}", blade(lp, w, 0.0002)), "PO:0025034", m["c_leaf"], 0.55, f"stem_{si}")
    tips = tips[:m["n_flowers"]]
    r = m["flower_r"]
    sc = [rng.uniform(0.85, 1.15) for _ in tips]
    ov = v.revolve("ovary_proto", [(0.0, 0.0), (0.0012, 0.0015), (0.0022, 0.005), (0.0, 0.0052)], 10)
    v.part("ovaries", v.instance("ovaries", ov, tips, sc), "PO:0009062", [0.36, 0.48, 0.26], 0.55)
    bell = v.revolve("corolla_tube_proto", [(0.0, 0.005), (0.0016, 0.0052), (0.0034, 0.0075), (0.0052, 0.0105), (0.0058, 0.0118), (0.0, 0.0085)], 18)
    v.part("corolla_tubes", v.instance("corolla_tubes", bell, tips, sc), "PO:0009059", m["c_flower"], 0.5)
    ray_set(v, rng, "corolla_lobe", 0.0115, 0.0054, 5, 0.75 * r, 0.32 * r, 0.95, m["c_flower"], "PO:0009059", tips, sc, None, curl=0.35)


def arch_lily(v, sp, rng):
    m = sp["morph"]
    corm = v.revolve("corm_proto", [(0.0, -0.035), (0.010, -0.03), (0.014, -0.018), (0.010, -0.006), (0.004, 0.004), (0.0, 0.006)], 16)
    v.part("crown", v.instance("corm", corm, [(0.0, 0.0, 0.0)]), "PO:0025355", [0.50, 0.40, 0.28], 0.85)
    emit_roots(v, rng, "fibrous", m["root_depth"], 0.012, n=14, root_col=(0.78, 0.70, 0.56))
    v.comment("Fleshy terete leaves")
    for i in range(m["n_leaves"]):
        az = i * 2.39996
        pts = grow((math.cos(az) * 0.004, 0.004, math.sin(az) * 0.004), az, m["leaf_len"] * rng.uniform(0.7, 1.15), 8, rng.uniform(0.12, 0.6), rng.uniform(0.5, 1.1), rng=rng)
        v.part(f"leaf_{i}", v.loft(f"leaf_{i}", tube(pts, 0.0032, 0.0007, 7)), "PO:0025034", col(m["c_leaf"], 0.03, rng), 0.4, "crown")
    v.comment("Scapes, pedicels and outward-facing star flowers")
    fl_by_sec = [[] for _ in range(4)]
    sc_by_sec = [[] for _ in range(4)]
    all_fl, all_sc, buds = [], [], []
    for si in range(m["n_scapes"]):
        az = si * 2.6 + 0.5
        L = m["scape_len"] * rng.uniform(0.85, 1.1)
        pts = grow((0, 0.004, 0), az, L, 10, rng.uniform(0.05, 0.2), 0.1, rng=rng)
        v.part(f"scape_{si}", v.loft(f"scape_{si}", tube(pts, 0.0022, 0.0012, 6)), "PO:0025022", m["c_stem"], 0.45, "crown")
        nf = m["n_flowers"] // m["n_scapes"]
        for k in range(nf + 2):
            p = add(pts[-1], mul(sub(pts[-4], pts[-1]), k / (nf + 2)))
            paz = k * 2.39996
            ped = grow(p, paz, 0.016 if k >= 2 else 0.006, 3, 0.9 if k >= 2 else 0.3, -0.3)
            v.part(f"pedicel_{si}_{k}", v.loft(f"pedicel_{si}_{k}", tube(ped, 0.0006, 0.0005, 5)), "PO:0009053", m["c_stem"], 0.5, f"scape_{si}")
            if k >= 2:
                sec = int(((paz % (2 * math.pi)) / (2 * math.pi)) * 4) % 4
                s_val = rng.uniform(0.85, 1.1)
                fl_by_sec[sec].append(ped[-1])
                sc_by_sec[sec].append(s_val)
                all_fl.append(ped[-1])
                all_sc.append(s_val)
            else:
                buds.append(ped[-1])
    r = m["flower_r"]
    ov = v.revolve("ovary_proto", [(0.0, 0.0), (0.0015, 0.001), (0.0018, 0.003), (0.0, 0.0045)], 10)
    v.part("ovaries", v.instance("ovaries", ov, all_fl, all_sc), "PO:0009062", [0.40, 0.52, 0.22], 0.5)
    # Build outward-tilted star flowers in 4 azimuth sectors around the raceme
    for sec in range(4):
        if not fl_by_sec[sec]:
            continue
        sec_az = (sec + 0.5) * (math.pi / 2.0)
        # Outward normal axis N_fl tilted ~52 deg from vertical toward sec_az
        tilt = 0.90
        nf_axis = (math.sin(tilt) * math.cos(sec_az), math.cos(tilt), math.sin(tilt) * math.sin(sec_az))
        u_axis = (-math.sin(sec_az), 0.0, math.cos(sec_az))
        v_axis = cross(nf_axis, u_axis)
        for i in range(6):
            ang = 2 * math.pi * i / 6
            rad_dir = add(mul(u_axis, math.cos(ang)), mul(v_axis, math.sin(ang)))
            base = add(mul(nf_axis, 0.0015), mul(rad_dir, 0.0012))
            pts = [base]
            p_cur = base
            for step in range(4):
                u = (step + 0.5) / 4
                # Tepal spreads outward in the tilted flower plane with slight reflex curl
                d = norm(add(mul(rad_dir, 0.96), mul(nf_axis, 0.22 - 0.30 * u)))
                p_cur = add(p_cur, mul(d, r / 4))
                pts.append(p_cur)
            w = lambda u, W=0.32 * r: W * (0.55 + 0.45 * math.sin(math.pi * min(1.0, 0.25 + u))) * (1.0 - 0.25 * u ** 4)
            proto = v.loft(f"tepal_s{sec}_proto_{i}", blade(pts, w, 0.0003, fold=0.08))
            v.part(f"tepal_s{sec}_{i}", v.instance(f"tepal_s{sec}_{i}", proto, fl_by_sec[sec], sc_by_sec[sec]), "PO:0009033", m["c_flower"], 0.55)
            # Bearded stamen projecting forward along nf_axis + radial spread
            ang_st = ang + 0.52
            st_rad = add(mul(u_axis, math.cos(ang_st)), mul(v_axis, math.sin(ang_st)))
            st_base = add(mul(nf_axis, 0.0018), mul(st_rad, 0.0008))
            st_pts = [st_base]
            sp_cur = st_base
            for step in range(3):
                u = (step + 0.5) / 3
                d = norm(add(mul(nf_axis, 0.78), mul(st_rad, 0.48 + 0.15 * u)))
                sp_cur = add(sp_cur, mul(d, (0.55 * r) / 3))
                st_pts.append(sp_cur)
            secs = []
            for j, p_st in enumerate(st_pts):
                u = j / (len(st_pts) - 1)
                rr = 0.0003 + 0.0011 * math.sin(math.pi * min(1.0, u * 1.25)) ** 2
                secs.append(tube([st_pts[max(0, j - 1)], p_st, st_pts[min(len(st_pts) - 1, j + 1)]], rr, rr, 6)[1])
            st_proto = v.loft(f"bearded_stamen_s{sec}_proto_{i}", secs)
            v.part(f"bearded_stamen_s{sec}_{i}", v.instance(f"bearded_stamen_s{sec}_{i}", st_proto, fl_by_sec[sec], sc_by_sec[sec]), "PO:0009029", [0.99, 0.88, 0.24], 0.8)
    bud = v.revolve("bud_proto", [(0.0, 0.0), (0.0018, 0.002), (0.0022, 0.005), (0.0, 0.008)], 10)
    v.part("buds", v.instance("buds", bud, buds), "PO:0000055", [0.70, 0.66, 0.24], 0.55)


def arch_everlasting(v, sp, rng):
    m = sp["morph"]
    emit_crown(v, 0.012, y0=-0.02, y1=0.01, c=(0.38, 0.30, 0.20))
    emit_roots(v, rng, "taproot", m["root_depth"], 0.012, n=10)
    v.comment("Decumbent-ascending silvery stems with alternate leaves")
    heads, hs = [], []
    for si in range(m["n_stems"]):
        az = 2 * math.pi * si / m["n_stems"] + rng.uniform(-0.3, 0.3)
        L = m["stem_len"] * rng.uniform(0.7, 1.15)
        pts = grow((0, 0.008, 0), az, L, 9, rng.uniform(1.0, 1.35), -rng.uniform(0.7, 1.1), wobble=0.12, rng=rng)
        v.part(f"stem_{si}", v.loft(f"stem_{si}", tube(pts, 0.0017, 0.0009, 6)), "PO:0009047", m["c_stem"], 0.8, "crown")
        for j in range(1, len(pts) - 1):
            T, S, _ = frame(pts, j)
            side = 1 if j % 2 else -1
            d = norm(add(add(T, mul(S, 1.1 * side)), (0, 0.3, 0)))
            ll = m["leaf_len"] * rng.uniform(0.7, 1.2)
            lp = [pts[j], add(pts[j], mul(d, ll * 0.5)), add(pts[j], mul(d, ll))]
            w = lambda t, ll=ll: 0.2 * ll * math.sin(math.pi * min(1.0, t ** 0.5)) + 0.0002
            v.part(f"leaf_{si}_{j}", v.loft(f"leaf_{si}_{j}", blade(lp, w, 0.0004, fold=0.1)), "PO:0025034", col(m["c_leaf"], 0.02, rng), 0.85, f"stem_{si}")
        if si < m["n_clusters"]:
            tip = pts[-1]
            for h in range(rng.randint(4, 6)):
                a = 2 * math.pi * h / 6 + rng.uniform(-0.25, 0.25)
                rr = rng.uniform(0.005, 0.016) if h > 0 else 0.0
                heads.append(add(tip, (math.cos(a) * rr, 0.004 - rr * 0.22, math.sin(a) * rr)))
                hs.append(rng.uniform(0.85, 1.18))
    r = m["head_r"]
    cup = v.revolve("involucre_cup_proto", [(0.0, -0.001), (0.45 * r, 0.0), (0.72 * r, 0.45 * r), (0.68 * r, 0.85 * r), (0.0, 0.82 * r)], 12)
    v.part("involucre_cups", v.instance("involucre_cups", cup, heads, hs), "PO:0009034", [0.78, 0.64, 0.16], 0.65, "crown")
    disc = v.revolve("disc_florets_proto", [(0.0, 0.75 * r), (0.58 * r, 0.82 * r), (0.52 * r, 1.25 * r), (0.28 * r, 1.48 * r), (0.0, 1.52 * r)], 12)
    disc = v.field("disc_tubules", disc, 0.0003, 26.0)
    v.part("disc_florets", v.instance("disc_florets", disc, heads, hs), "PO:0009049", [0.94, 0.62, 0.08], 0.55, "crown")
    ray_set(v, rng, "bract_outer", 0.65 * r, 0.58 * r, 10, 0.72 * r, 0.26 * r, 1.28, m["c_flower"], "PO:0009034", heads, hs, "crown", curl=-0.18)
    ray_set(v, rng, "bract_inner", 0.82 * r, 0.52 * r, 7, 0.56 * r, 0.24 * r, 0.92, [min(1.0, c * 1.05) for c in m["c_flower"]], "PO:0009034", heads, hs, "crown", curl=0.08, offset=0.22)


ARCH = {"tussock": arch_tussock, "rosette": arch_rosette, "stolon": arch_stolon, "bell": arch_bell, "lily": arch_lily, "everlasting": arch_everlasting}


# ---------------------------------------------------------------- vibe tail
def tail(v, sp):
    s, m = sp["slug"], sp["morph"]
    lat, lon, elev = sp["site"]
    parts = []
    for key, mesh, po, c, rough, parent in v.parts:
        par = f', parent: "{parent}"' if parent and key != parent else ""
        parts.append(f'        {{ key: "{key}"{par}, mesh: {mesh}, semantic_id: "{po}#{key}", color: [{c[0]:.2f}, {c[1]:.2f}, {c[2]:.2f}, 1.0], roughness: {rough:.2f}, metallic: 0.0, shading: "smooth" }}')
    h = max(m.get("culm_len", 0), m.get("scape_len", 0), m.get("stem_len", 0), m.get("peduncle_len", 0) + 0.05, 0.1)
    seed = int(hashlib.sha256(s.encode()).hexdigest()[:6], 16) % 99991
    tint = m["c_leaf"]
    return f'''
let assembly = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {{
    title: "{sp['scientific']} - {sp['common']} (mature flowering specimen)",
    parts: [
{(','+chr(10)).join(parts)}
    ]
}});

let surface_maps = capability.invoke("hypermedia.surface.synthesize_maps", {{
    side: 256, seed: {seed}, tint: [{tint[0]:.2f}, {tint[1]:.2f}, {tint[2]:.2f}], contrast: 0.30, relief: 0.004,
    bands: [24, 2], band_strength: 0.45, roughness: 0.58, metallic: 0.0
}});
let surface_pbr_set = capability.invoke("hypermedia.surface.pack_pbr_set", {{ colour: surface_maps.colour, normal: surface_maps.normal, orm: surface_maps.orm }});
let pbr_10d = capability.invoke("hypermedia.manifold.compile_10d_pbr", {{
    mesh: assembly.mesh, topology: true, spatial_index: true,
    camera_position: [{1.6 * h:.3f}, {0.9 * h:.3f}, {1.8 * h:.3f}], camera_target: [0.0, {0.35 * h:.3f}, 0.0],
    camera_up: [0.0, 1.0, 0.0], camera_fov: 40.0, camera_near: 0.01
}});

let substrate_m64 = capability.invoke("hypermedia.geodesy.compile_m64", {{
    origin_lat_lon: [{lat}, {lon}], base_elevation_m: {elev}, grid_side: 16, record_mode: "strata",
    strokes: [
        {{ op: "raise", x: 8.0, y: 8.0, radius: 4.5, strength: 0.12, falloff: "gaussian" }},
        {{ op: "smooth", x: 8.0, y: 8.0, radius: 7.0, strength: 0.30, falloff: "gaussian" }}
    ]
}});

let field_emf = capability.invoke("hypermedia.electromagnetics.compile_emf", {{
    origin: [-0.5, -0.4, -0.5], voxel_size: 0.1, grid_dims: [3, 3, 3], epoch_s: 1700000000.0,
    sources: [
        {{ position: [0.0, {0.5 * h:.3f}, 0.0], e_amplitude: [2.2, 3.4, 1.4], wavelength_nm: 550.0, phase: 0.0, stokes: [0.16, 0.05, 0.0] }},
        {{ position: [0.0, {0.8 * h:.3f}, 0.0], e_amplitude: [3.2, 2.6, 1.5], wavelength_nm: 850.0, phase: 0.35, stokes: [0.24, 0.08, 0.0] }}
    ],
    dipoles: [
        {{ position: [0.0, -0.1, 0.0], dipole_moment: [0.012, 0.022, -0.008], carrier_hz: 12.0, potential_v: -0.05, label: "rhizosphere_bioelectric_12hz" }}
    ],
    constitutive: {{ epsilon_r: 11.5, mu_r: 1.0, conductivity_s_per_m: 0.05, model: "groundcover_canopy_par_nir", label: "{sp['scientific']} groundcover PAR/NIR profile" }}
}});
let spectral_slice = capability.invoke("hypermedia.electromagnetics.render_spectral_slice", {{ emf: field_emf, axis: "z", slice_index: 1, width: 256, height: 256, exposure: 1.5 }});
let spectral_slice_png = capability.invoke("hypermedia.radiance.encode_rgba_png", {{ image: spectral_slice }});

let xpbd_wind = capability.invoke("hypermedia.kinetics.step_island_xpbd", {{
    bodies: [
        {{ id: "00_crown", position: [0.0, 0.0, 0.0], velocity: [0.0, 0.0, 0.0], radius: 0.03, inv_mass: 0.0 }},
        {{ id: "01_foliage", position: [0.05, {0.3 * h:.3f}, 0.03], velocity: [0.12, 0.0, -0.04], radius: {0.25 * h:.3f}, inv_mass: 0.8 }},
        {{ id: "02_inflorescence", position: [0.04, {0.9 * h:.3f}, -0.03], velocity: [0.3, 0.02, -0.1], radius: {0.12 * h:.3f}, inv_mass: 1.0 }}
    ],
    area_override: {{ bounds_min: [-1.0, -0.5, -1.0], bounds_max: [1.0, 1.2, 1.0], gravity: [0.0, -9.81, 0.0], linear_damping: 0.24, wind: [2.4, 0.1, -0.9] }},
    dt: 0.015625, steps: 8, substeps: 4, ground_y: 0.0
}});

let mut asset = {{ files: [
    {{ key: "{s}.10d", resource: assembly.container_10d }},
    {{ key: "{s}-pbr.10d", resource: pbr_10d }},
    {{ key: "{s}-substrate.m64", resource: substrate_m64 }},
    {{ key: "{s}-field.emf", resource: field_emf }},
    {{ key: "turnaround.png", resource: assembly.turntable_png }},
    {{ key: "blueprint.svg", resource: assembly.blueprint_svg }},
    {{ key: "spectral-slice.png", resource: spectral_slice_png }},
    {{ key: "foliage-albedo.png", resource: surface_pbr_set.colour }},
    {{ key: "foliage-normal.png", resource: surface_pbr_set.normal }},
    {{ key: "foliage-orm.png", resource: surface_pbr_set.orm }}
] }};
'''


# ---------------------------------------------------------------- repo files
def load_sources(slug):
    p = PIPE / "sources" / f"{slug}.json"
    return json.loads(p.read_text(encoding="utf-8")) if p.exists() else None


def ttl_lit(s):
    return '"' + str(s).replace('\\', '\\\\').replace('"', '\\"') + '"'


def write_repo(sp, vibe_text):
    s = sp["slug"]
    us = s.replace("-", "_")
    d = ECO / s
    for sub_ in ("source", "ontology", ".synth", "dossier", "dist", "previews"):
        (d / sub_).mkdir(parents=True, exist_ok=True)
    src = load_sources(s) or {}
    sm = src.get("summary", {})
    m = sp["morph"]
    (d / "source" / f"{s}.vibe").write_text(vibe_text, encoding="utf-8")
    q = sp["query_name"].replace(" ", "+")
    q2 = sp["query_name"].replace(" ", "%20")
    bm = [
        {"id": f"ala-{s}", "url": f"https://bie.ala.org.au/search?q={q}", "kind": "page", "title": f"ALA species page search - {sp['query_name']}"},
        {"id": f"vicflora-{s}", "url": f"https://vicflora.rbg.vic.gov.au/flora/search?q={q}", "kind": "page", "title": f"VicFlora - {sp['query_name']}"},
        {"id": f"plantnet-{s}", "url": f"https://plantnet.rbgsyd.nsw.gov.au/cgi-bin/NSWfl.pl?page=nswfl&lvl=sp&name={q}", "kind": "page", "title": f"PlantNET (NSW Flora) - {sp['query_name']}"},
        {"id": f"austraits-{s}", "url": "https://austraits.org/", "kind": "page", "title": "AusTraits plant trait database (height, leaf, seed traits)"},
        {"id": f"ala-occurrences-{s}", "url": f"https://api.ala.org.au/occurrences/occurrences/search?q=taxon_name:%22{q2}%22&pageSize=0&facets=stateProvince", "kind": "rest", "title": "ALA occurrence facets by state"},
    ]
    if sm.get("apc_taxon_concept"):
        bm.insert(0, {"id": f"apc-{s}", "url": sm["apc_taxon_concept"], "kind": "page", "title": f"APC/APNI taxon concept - {sm.get('ala_matched_name')}"})
    if sm.get("gbif_usage_key"):
        bm.insert(1, {"id": f"gbif-{s}", "url": f"https://www.gbif.org/species/{sm['gbif_usage_key']}", "kind": "page", "title": f"GBIF - {sm.get('gbif_scientific_name')}"})
    (d / ".synth" / "bookmarks.json").write_text(json.dumps({"schema": "synth.semantic-bookmarks/v1", "items": bm}, indent=2), encoding="utf-8")
    (d / ".synth" / "jobs.json").write_text(json.dumps({"schema": "synth.jobs/v1", "items": [
        {"id": f"{s}-taxon-n3", "kind": "compile", "source_path": f"eco-intent/{s}/ontology/taxon.n3", "out_q42": f"{s}-16g-taxon.q42", "ingest_to_graph": False},
        {"id": f"{s}-manifest-yaml", "kind": "compile", "source_path": f"eco-intent/{s}/manifest.q42.yaml", "out_q42": f"{s}-16g-index.q42", "ingest_to_graph": False}]}, indent=2), encoding="utf-8")
    (d / "synth.project.json").write_text(json.dumps({"schema": "synth.project/v1", "name": s,
        "brief": f"{sp['scientific']} ({sp['common']}) - SE Australian groundcover ({sp['group']}, {sp['origin']}) ontology, parametric multi-part CAD and Hypermedia (.hmc) production repository (WEB-WP-16G).",
        "sources": ["manifest.q42.yaml", "ontology", "source", "dossier"], "working": "previews", "delivered": "dist"}, indent=2), encoding="utf-8")
    (d / ".gitignore").write_text(".synth/secrets.json\n.synth/inbox/\n*.tmp\n__pycache__/\n", encoding="utf-8")
    (d / "dossier" / "claims.json").write_text(json.dumps({"document_kind": "claim_ledger", "schema_version": "ecopunk-model-claims-v2",
        "catalogue": {"id": "ecopunk-model-deliverables", "version": "2026-10-24.2", "sha256": "c0cb76151bf5d0776afaae4d59d7427efb65633bf359d3f4c2bda83c361c91cb"},
        "subject": {"entity_id": f"urn:qualia:taxon:{us}", "dossier_id": f"WEB-WP-16G-{s}", "families": ["flora_funga"], "reported_status": "incomplete"},
        "notes": "Rows not yet enumerated. Morphology values in species-registry.json are estimates pending flora-treatment verification; no human review recorded."}, indent=2), encoding="utf-8")
    # ---- manifest.q42.yaml (yaml-ld-q42/v2 asset + 7-layer L0..L6 multiscale strata)
    lat, lon, elev = sp["site"]
    h_est = max(m.get("culm_len", 0), m.get("scape_len", 0), m.get("stem_len", 0), m.get("peduncle_len", 0) + 0.05, 0.1)
    w_est = max(m.get("leaf_len", 0.15) * 1.6, m.get("stolon_len", 0.15) * 1.4, 0.15)
    r_est = m.get("root_depth", 0.25)
    myco_kind = "BacterialBiofilmOrMicrobiome" if s == "trifolium-repens" else "MycorrhizalFungus"
    myco_label = "Rhizobium leguminosarum N2-fixing root nodule symbiosis" if s == "trifolium-repens" else "Arbuscular Mycorrhizal (AM) & Sebacinalean root endophyte guild"
    manifest_yaml = f"""---
"@context":
  "@vocab": "https://qualiadb.org/schema/q42#"
  dct: "http://purl.org/dc/terms/"
  dcat: "http://www.w3.org/ns/dcat#"
  prov: "http://www.w3.org/ns/prov#"
  odrl: "http://www.w3.org/ns/odrl/2/"
  qudt: "http://qudt.org/schema/qudt/"
  dwc: "http://rs.tdwg.org/dwc/terms/"
  po: "http://purl.obolibrary.org/obo/PO_"
  q42bio: "urn:qualia:bio:"
  q42state: "urn:qualia:state:"
  q42quantum: "urn:qualia:quantum:"
  q42chem: "urn:qualia:chem:"
  q42logic: "urn:qualia:logic:"
"@id": "urn:qualia:taxon:{us}"
"@type":
  - "HypermediaAssetManifest"
  - "SpeciesEmbodiment"
  - "bio:DarwinianTaxon"
  - "dcat:Dataset"

name: {json.dumps(s)}
slug: {json.dumps(s)}
title: {json.dumps(f"{sp['scientific']} ({sp['common']})")}
brief: {json.dumps(f"{sp['scientific']} ({sp['common']}) - SE Australian groundcover ({sp['group']}, {sp['origin']}) Holographic 10D v2 & Hypermedia (.hmc) embodiment (WEB-WP-16G).")}
did: "did:q42:taxon:{us}"
domain: "biosphere"
epistemic_zone: "reality"
embodiment_mode: "holographic_10d_v2"
fiction: false
quality_profile: "production16"
landing_page: "https://github.com/intenteco/{s}"
licence_policy: "PermissiveCommons"

labels:
  en: {json.dumps(sp['common'])}
  la: {json.dumps(sp['scientific'])}

coordinates_10d: [1.0, 2.0, 2.0, {lat}, {lon}, {elev}, 1732060800.0, 0.92, 0.99, 0.55]

project:
  working: "previews"
  delivered: "dist"
  sources:
    - "manifest.q42.yaml"
    - "ontology/taxon.n3"
    - "ontology/index.n3"
    - "source/{s}.vibe"
    - "source/actuation.vibe"

dimensions_si:
  height_m: {h_est:.3f}
  canopy_width_m: {w_est:.3f}
  root_depth_m: {r_est:.3f}
  natural_sway_freq_hz: {m['sway_hz']}

profiles:
  - id: "film"
    target: "linear_render"
    shading_model: "MetallicRoughness"
    resource: "dist/{s}-pbr.10d"
  - id: "open_world_game"
    target: "realtime_streaming"
    shading_model: "MetallicRoughness"
    resource: "dist/{s}.10d"
  - id: "cartoon"
    target: "stylized_realtime"
    shading_model: "Stylized"
    resource: "dist/{s}.10d"

organs:
  - id: "root-system"
    did: "urn:qualia:taxon:{us}:organ:root_system"
    class: "po:0025025"
    label: "Root system ({m.get('root', 'fibrous')})"
  - id: "shoot-system"
    did: "urn:qualia:taxon:{us}:organ:shoot_system"
    class: "po:0009006"
    label: "Shoot system (leaves, culms, stems, stolons)"
  - id: "reproductive-system"
    did: "urn:qualia:taxon:{us}:organ:reproductive_system"
    class: "po:0009049"
    label: "Inflorescence, florets & reproductive organs"

computational_strata:
  - id: "holobiont-root"
    level: "L0_MacroHolobiontOrAssembly"
    kind: "HolobiontOrSystemRoot"
    regime: "StructuralConstituent"
    embodiment_state: "InlineEmbodied"
    taxon_iri: "urn:qualia:taxon:{us}"
    scale_m: {max(h_est, w_est):.3f}
  - id: "organ-systems"
    level: "L1_OrganOrSubsystem"
    kind: "OrganOrSubAssembly"
    regime: "StructuralConstituent"
    parent: "holobiont-root"
    embodiment_state: "InlineEmbodied"
    scale_m: {0.35 * h_est:.4f}
  - id: "epidermal-stomata-and-trichomes"
    level: "L2_TissueOrFollicle"
    kind: "StomatalOrPoreComplex"
    regime: "StructuralConstituent"
    parent: "organ-systems"
    embodiment_state: "ProceduralSynthesized"
    scale_m: 0.00012
  - id: "rhizosphere-symbiont-consortia"
    level: "L3_HarbouredConsortia"
    kind: "{myco_kind}"
    regime: "MutualistSymbiont"
    parent: "organ-systems"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.000015
    n3_rule: "urn:qualia:logic:RhizosphereMutualistNutrientExchangeRule"
    shacl_shape: "urn:qualia:shapes:HolobiontMultiScaleShape"
    belnap_status: "True"
    labels:
      en: {json.dumps(myco_label)}
  - id: "mesophyll-chloroplast-organelles"
    level: "L4_CellularOrOrganellar"
    kind: "ChloroplastOrPlastid"
    regime: "CatalyticOrMetabolic"
    parent: "epidermal-stomata-and-trichomes"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.000005
  - id: "rubisco-and-flavonoid-pathways"
    level: "L5_MolecularOrGenomicPathway"
    kind: "EnzymaticReactionCenter"
    regime: "CatalyticOrMetabolic"
    parent: "mesophyll-chloroplast-organelles"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.00000001
  - id: "photosystem-ii-exciton-quantum-physics"
    level: "L6_QuantumPhysics"
    kind: "QuantumTunnelingAndVibronicTransport"
    regime: "QuantumCoherenceAndEntanglement"
    parent: "mesophyll-chloroplast-organelles"
    embodiment_state: "ComputationalOnly"
    scale_m: 0.000000001
    quantum_regime: "VibronicExcitonCoherenceAndDftElectronicStructure"
    hamiltonian_operator: "Fenna-Matthews-Olson / PSII Reaction Center Lindblad + GGA-PBE-Autodiff"
    coherence_time_ps: 0.65
    t1_relaxation_ps: 18.4
    entanglement_entropy: 0.42
    quantum_basis: "def2-SVP"
    xc_functional: "GGA-PBE-Autodiff"
    hartree_energy: -2934.12841797
    homo_lumo_gap_ev: 1.86
    dipole_debye: 4.12
    qpu_nquin: "urn:qualia:qforge:statevector:{us}_ps2_chl_a"

instance_state_64:
  id: "q42state:{us}_instance_state_64"
  struct_size_bytes: 64
  axes: "vec4<f32>: [wind_stress, moisture_deficit, grazing_disturbance, seasonal_phenology]"
  stages:
    - id: "seedling_recruitment"
      min: 0.00
      max: 0.25
    - id: "vegetative_tussock_or_rosette"
      min: 0.25
      max: 0.65
    - id: "flowering_and_seeding"
      min: 0.65
      max: 1.00

distributions:
  - id: "hmc-container"
    title: "Hypermedia Bundle ({s}.hmc)"
    format: "application/vnd.qualia.hmc"
    path: "dist/{s}.hmc"
    derived_from: "source/{s}.vibe"
  - id: "taxon-q42"
    title: "Sealed NQuin Taxon & N3Logic Ontology (taxon.q42)"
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
    title: "Matter-64 Geodesy & Soil Strata Grid ({s}-substrate.m64)"
    format: "application/vnd.qualia.m64"
    path: "dist/{s}-substrate.m64"
  - id: "field-emf"
    title: "Q42EMF64 Canopy PAR/NIR & Rhizosphere Bioelectric Field ({s}-field.emf)"
    format: "application/vnd.qualia.emf"
    path: "dist/{s}-field.emf"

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
  - id: "aboveground_lod1"
    file: "dist/{s}.10d"
    distance_band_m: "25-90m (y >= -0.20m)"
  - id: "rhizosphere"
    file: "dist/{s}.10d"
    distance_band_m: "xray-subterranean (y <= 0.15m)"
"""
    (d / "manifest.q42.yaml").write_text(manifest_yaml, encoding="utf-8")
    # ---- taxon.ttl & taxon.n3
    occ = sm.get("ala_se_state_occurrences") or {}
    seealso = [b["url"] for b in bm if b["kind"] == "page" and "austraits" not in b["id"]]
    lines = [f"# {sp['scientific']} ({sp['common']}) - WEB-WP-16G groundcover cohort",
             "# Identifiers from ALA name matching and GBIF backbone (see groundcover-pipeline/sources). Morphology = registry estimates.",
             "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .", "@prefix owl: <http://www.w3.org/2002/07/owl#> .",
             "@prefix xsd: <http://www.w3.org/2001/XMLSchema#> .", "@prefix dwc: <http://rs.tdwg.org/dwc/terms/> .",
             "@prefix dct: <http://purl.org/dc/terms/> .", "@prefix prov: <http://www.w3.org/ns/prov#> .",
             "@prefix sh: <http://www.w3.org/ns/shacl#> .", "@prefix log: <http://www.w3.org/2000/10/swap/log#> .",
             "@prefix po: <http://purl.obolibrary.org/obo/PO_> .", "@prefix ro: <http://purl.obolibrary.org/obo/RO_> .",
             "@prefix tk: <https://localcontexts.org/ontology/tk-bc.ttl#> .", "@prefix q42: <urn:qualia:ontology:> .",
             "@prefix qualia: <urn:qualia:taxon:> .", f"@prefix organ: <urn:qualia:taxon:{us}:organ:> .", ""]
    lines.append(f"qualia:{us} a dwc:Taxon ;")
    body = [f"owl:sameAs <did:q42:taxon:{us}> , <did:q42:taxon:{s}>",
            f"rdfs:label {ttl_lit(sp['common'])}@en , {ttl_lit(sp['scientific'])}@la",
            f"dwc:kingdom \"Plantae\"",
            f"dwc:scientificName {ttl_lit(sp['scientific'])}",
            f"dwc:family {ttl_lit(sm.get('family') or sp.get('family', ''))}",
            f"dwc:vernacularName {ttl_lit(sp['common'])}@en",
            f"dwc:establishmentMeans {ttl_lit(sp['origin'])}",
            f"q42:groundcoverGroup {ttl_lit(sp['group'])}",
            f"q42:ecologicalRole {ttl_lit(sp['habitat'])}",
            f"q42:naturalSwayFreqHz \"{m['sway_hz']}\"^^xsd:decimal",
            f"q42:embodimentFormat \"holographic-10d-v2\"",
            f"q42:multiscaleHierarchy \"L0..L6 (L6QuantumPhysics)\"",
            f"q42:morphologyStatus \"registry-estimate-unverified\""]
    if sm.get("apc_taxon_concept"):
        body.append(f"dwc:taxonConceptID <{sm['apc_taxon_concept']}>")
        body.append(f"q42:alaMatch {ttl_lit(str(sm.get('ala_matched_name')) + ' [' + str(sm.get('ala_rank')) + '/' + str(sm.get('ala_match_type')) + '/' + str(sm.get('ala_synonym_type')) + ']')}")
    if sm.get("gbif_usage_key"):
        body.append(f"owl:sameAs <https://www.gbif.org/species/{sm['gbif_usage_key']}>")
    if sm.get("ala_total_occurrences") is not None:
        body.append(f"q42:alaOccurrenceRecords \"{sm['ala_total_occurrences']}\"^^xsd:integer")
        for st, n in occ.items():
            body.append(f"q42:alaOccurrenceRecordsIn [ q42:stateProvince {ttl_lit(st)} ; q42:count \"{n}\"^^xsd:integer ]")
    if src.get("retrieved_at"):
        body.append(f"prov:generatedAtTime \"{src['retrieved_at']}\"^^xsd:dateTime")
    if sp["origin"] == "native":
        body.append("tk:custodial_country " + " , ".join(ttl_lit(c) for c in sp["country"]))
        body.append("tk:noticeType \"TK_Notice_Open_To_Collaborate\" , \"BC_Notice_Biocultural_Provenance\"")
    else:
        body.append("tk:custodial_country " + " , ".join(ttl_lit(c) for c in sp["country"]))
        body.append("q42:recordedOnCountry " + " , ".join(ttl_lit(c) for c in sp["country"]))
    body.append("rdfs:seeAlso " + " , ".join(f"<{u}>" for u in seealso))
    body.append("ro:0002180 organ:root_system , organ:shoot_system , organ:reproductive_system")
    lines.append("    " + " ;\n    ".join(body) + " .")
    lines += ["", "organ:root_system a po:0025025 ; rdfs:label \"Root system\"@en .",
              "organ:shoot_system a po:0009006 ; rdfs:label \"Shoot system (leaves, stems, stolons)\"@en .",
              "organ:reproductive_system a po:0009049 ; rdfs:label \"Inflorescence / flowers\"@en .",
              "",
              f"qualia:{us}Shape a sh:NodeShape ;",
              f"    sh:targetNode qualia:{us} ;",
              "    sh:property [ sh:path dwc:scientificName ; sh:minCount 1 ] ;",
              "    sh:property [ sh:path ro:0002180 ; sh:minCount 3 ] .", ""]
    ttl_content = "\n".join(lines)
    (d / "ontology" / "taxon.ttl").write_text(ttl_content, encoding="utf-8")
    n3_rules = f"""
# N3Logic multi-scale L0..L6 coupling rules for {sp['scientific']} ({sp['common']})
{{ qualia:{us} ro:0002180 organ:root_system . organ:root_system a po:0025025 }} => {{ qualia:{us} q42:participatesInRhizosphereExchange true }} .
{{ qualia:{us} q42:embodimentFormat "holographic-10d-v2" }} => {{ qualia:{us} q42:supportsScaleSpaceHarmonicLod true }} .
"""
    (d / "ontology" / "taxon.n3").write_text(ttl_content + n3_rules, encoding="utf-8")
    idx = f"""# {sp['scientific']} - DCAT distribution manifest
@prefix dct: <http://purl.org/dc/terms/> .
@prefix dcat: <http://www.w3.org/ns/dcat#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix qualia: <urn:qualia:taxon:> .
@prefix member: <urn:qualia:member:{s}:> .

qualia:{us} a dcat:Dataset ;
    owl:sameAs <did:q42:taxon:{us}> , <did:q42:taxon:{s}> ;
    dct:title {ttl_lit(sp['scientific'] + ' (' + sp['common'] + ') Hypermedia Dataset')}@en ;
    dct:publisher <https://github.com/intenteco> ;
    dct:license <https://spdx.org/licenses/CC-BY-4.0.html> ;
    dcat:landingPage <https://github.com/intenteco/{s}> ;
    dct:hasPart member:manifest-yaml , member:taxon-n3 , member:taxon-ttl , member:index-n3 , member:vibe-cad , member:actuation-vibe , member:hmc , member:mesh-10d , member:pbr-10d , member:substrate-m64 , member:field-emf .

member:manifest-yaml a dcat:Distribution ; dcat:accessURL <file:manifest.q42.yaml> .
member:taxon-n3 a dcat:Distribution ; dcat:accessURL <file:ontology/taxon.n3> .
member:taxon-ttl a dcat:Distribution ; dcat:accessURL <file:ontology/taxon.ttl> .
member:index-n3 a dcat:Distribution ; dcat:accessURL <file:ontology/index.n3> .
member:vibe-cad a dcat:Distribution ; dcat:accessURL <file:source/{s}.vibe> .
member:actuation-vibe a dcat:Distribution ; dcat:accessURL <file:source/actuation.vibe> .
member:hmc a dcat:Distribution ; dcat:accessURL <file:dist/{s}.hmc> .
member:mesh-10d a dcat:Distribution ; dcat:accessURL <file:dist/{s}.10d> .
member:pbr-10d a dcat:Distribution ; dcat:accessURL <file:dist/{s}-pbr.10d> .
member:substrate-m64 a dcat:Distribution ; dcat:accessURL <file:dist/{s}-substrate.m64> .
member:field-emf a dcat:Distribution ; dcat:accessURL <file:dist/{s}-field.emf> .
"""
    (d / "ontology" / "index.ttl").write_text(idx, encoding="utf-8")
    (d / "ontology" / "index.n3").write_text(idx, encoding="utf-8")
    act = f'''import "vibe:0.1/math" as math;
requires [capability("capability.invoke")];

// {sp['scientific']} ({sp['common']}) - wind sway actuation (WEB-WP-16G)
pure fn clamp01(x: f64) -> f64 {{
    if x < 0.0 {{ return 0.0; }}
    if x > 1.0 {{ return 1.0; }}
    return x;
}}

pure fn evaluate_wind_harmonics(wind_speed_ms: f64, time_s: f64) {{
    let two_pi = 6.283185307179586;
    let w = clamp01(wind_speed_ms / 12.0);
    let f0 = {m['sway_hz']};
    return {{
        natural_sway_hz: f0,
        primary_wave_rad: w * 0.30 * math.sin(two_pi * f0 * time_s),
        tip_flutter_rad: w * 0.16 * math.sin(two_pi * (f0 * 2.9) * time_s + 0.5),
        damping_ratio: 0.22
    }};
}}

let sample = evaluate_wind_harmonics(6.0, 1.5);
'''
    (d / "source" / "actuation.vibe").write_text(act, encoding="utf-8")
    occ_txt = ", ".join(f"{k.replace('Australian Capital Territory','ACT').replace('New South Wales','NSW')}: {v}" for k, v in occ.items()) if occ else "not fetched"
    readme = f"""# *{sp['scientific']}* ({sp['common']})

- **Work packet:** `WEB-WP-16G` (SE Australian groundcover: grasses, herbs, flowers)
- **Group / status in Australia:** {sp['group']} / {sp['origin']}
- **Taxon DID:** `did:q42:taxon:{us}`
- **APC concept (ALA match):** {sm.get('apc_taxon_concept', 'not fetched')} ({sm.get('ala_matched_name')}, {sm.get('ala_rank')}, {sm.get('ala_match_type')}, synonymType {sm.get('ala_synonym_type')})
- **GBIF:** {('https://www.gbif.org/species/' + str(sm['gbif_usage_key'])) if sm.get('gbif_usage_key') else 'not fetched'}
- **ALA occurrence records:** {sm.get('ala_total_occurrences', 'n/a')} total ({occ_txt})
- **Habitat:** {sp['habitat']}
- **Archetype:** `{sp['archetype']}` (generated by `groundcover-pipeline/tools/gen_groundcover.py`)

Morphology parameters are working estimates from flora descriptions and are
marked `registry-estimate-unverified` in `ontology/taxon.ttl`. Check them against
the VicFlora/PlantNET treatment and AusTraits before accepting the model.
The model is **incomplete** (see `dossier/claims.json`); film / open-world / cartoon
targets and human review are outstanding.

Rebuild: see [`../groundcover-pipeline/README.md`](../groundcover-pipeline/README.md).
"""
    (d / "README.md").write_text(readme, encoding="utf-8")
    p_10d = d / "dist" / f"{s}.10d"
    p_pbr = d / "dist" / f"{s}-pbr.10d"
    if p_10d.is_file():
        b_10d = p_10d.read_bytes()
        sha_10d = hashlib.sha256(b_10d).hexdigest()
        sec_off, sec_cnt = struct.unpack_from("<II", b_10d, 56)
        nv, nt, bmin, bmax = 0, 0, [-0.2, -0.3, -0.2], [0.2, 0.5, 0.2]
        for idx_s in range(sec_cnt):
            o = sec_off + idx_s * 24
            stype, _, _, boff, blen, _, _, _ = struct.unpack_from("<BBHIIIII", b_10d, o)
            if stype == 1:
                _, _, nv, nt, minx, miny, minz, maxx, maxy, maxz, _ = struct.unpack_from("<HHIIffffffI", b_10d, boff)
                bmin = [round(minx, 6), round(miny, 6), round(minz, 6)]
                bmax = [round(maxx, 6), round(maxy, 6), round(maxz, 6)]
                break
        lods_dir = d / "dist" / "lods"
        lods_dir.mkdir(parents=True, exist_ok=True)
        tier_entry = lambda band: {
            "bytes": len(b_10d),
            "sha256": sha_10d,
            "vertices": nv,
            "triangles": nt,
            "bounds_min": bmin,
            "bounds_max": bmax,
            "sections": ["QuantizedMesh", "FieldSidecar", "SurfaceReading", "Materials"],
            "holographic_10d_v2_pbr": f"{s}-pbr.10d" if p_pbr.is_file() else f"{s}.10d",
            "file": f"{s}.10d",
            "distance_band_m": band,
            "local_url": f"/intenteco/{s}/dist/{s}.10d",
            "remote_url": f"https://raw.githubusercontent.com/intenteco/{s}/main/dist/{s}.10d",
        }
        lod_manifest = {
            "schema": "intenteco.lod-manifest/v2-holographic",
            "slug": s,
            "did": f"did:q42:taxon:{us}",
            "kingdom": "flora",
            "embodiment_format": "holographic-10d-v2",
            "source_10d": {
                "file": f"{s}.10d",
                "bytes": len(b_10d),
                "sha256": sha_10d,
                "vertices": nv,
                "triangles": nt,
                "bounds_min": bmin,
                "bounds_max": bmax,
            },
            "lods": {
                "lod0": tier_entry("0-25m"),
                "lod1": tier_entry("25-90m"),
                "lod2": tier_entry(">90m"),
                "aboveground_lod1": tier_entry("25-90m (y >= -0.20m)"),
                "rhizosphere": tier_entry("xray-subterranean (y <= 0.15m)"),
            },
        }
        (lods_dir / "lod-manifest.json").write_text(json.dumps(lod_manifest, indent=2) + "\n", encoding="utf-8")


def build(sp):
    rng = random.Random(int(hashlib.sha256(sp["slug"].encode()).hexdigest()[:12], 16))
    src = load_sources(sp["slug"]) or {}
    sm = src.get("summary", {})
    sp = dict(sp)
    sp["scientific"] = sp["query_name"] + (" " + sm["gbif_scientific_name"].split(sp["query_name"], 1)[1].strip() if sm.get("gbif_scientific_name", "").startswith(sp["query_name"]) else "")
    sp["scientific"] = sp["scientific"].strip()
    v = Vibe(sp["slug"])
    v.lines.append(f'requires [capability("capability.invoke")];\n\n// {sp["scientific"]} ({sp["common"]}) - WEB-WP-16G\n'
                   f'// Generated by groundcover-pipeline/tools/gen_groundcover.py (archetype: {sp["archetype"]}). Edit the registry, not this file.\n')
    ARCH[sp["archetype"]](v, sp, rng)
    text = "".join(v.lines) + tail(v, sp)
    write_repo(sp, text)
    return len(v.parts), text.count("capability.invoke")


def main():
    wanted = set(sys.argv[1:])
    for sp in REG["species"]:
        if wanted and sp["slug"] not in wanted:
            continue
        n, calls = build(sp)
        print(f"{sp['slug']:<28} parts={n:<4} invokes={calls}")


if __name__ == "__main__":
    main()
