"""Generates the 1924 (warm, hand-carved) furniture GLBs for Cutaway.

    /Applications/Blender.app/Contents/MacOS/Blender --factory-startup -b -P tools/blender/models_1924.py [-- name ...]

Writes assets/models/<name>.glb. Everything is authored in Blender space: x right, -y front, z up, base centre at the
origin. The exporter turns that into glTF +Y up with the front facing +Z.
"""
import math
import os
import random
import sys
from contextlib import contextmanager

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

OUT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../assets/models"))
PI = math.pi
TAU = math.tau

# name: (sRGB hex, metallic, roughness[, emission strength])
PALETTE = {
    "honey": ("966A3E", 0.0, 0.62),
    "honey_light": ("B5854F", 0.0, 0.66),
    "dark_oak": ("5E3E24", 0.0, 0.55),
    "shadow_oak": ("3B2617", 0.0, 0.85),
    "plaster": ("EEE093", 0.0, 0.9),
    "moss": ("627962", 0.0, 0.97),
    "brass": ("E3A535", 0.75, 0.35),
    "oxblood": ("7A3B2E", 0.0, 0.5),
    "ox_felt": ("8C4636", 0.0, 0.95),
    "iron": ("45434A", 0.55, 0.5),
    "steel": ("7E7B80", 0.6, 0.38),
    "ink": ("1F1D22", 0.0, 0.35),
    "feather": ("2E3140", 0.0, 0.6),
    "feather_dark": ("1E202B", 0.0, 0.5),
    "sea": ("47727A", 0.0, 0.45),
    "slate": ("48586B", 0.0, 0.7),
    "terracotta": ("B8633C", 0.0, 0.88),
    "leaf": ("5F7F45", 0.0, 0.75),
    "leaf_dark": ("41613C", 0.0, 0.75),
    "wax": ("F3E8C2", 0.0, 0.55),
    "glass": ("A9CBC6", 0.0, 0.08),
    "amber_eye": ("F0A226", 0.0, 0.06),
    "white": ("FFF9E8", 0.0, 0.2),
    "flame": ("FFB347", 0.0, 0.6, 3.0),
}
DOUBLE_SIDED = {"leaf", "leaf_dark"}

rng = random.Random(1924)
_parts = []
_xf = [Matrix.Identity(4)]


# ---------------------------------------------------------------------------------------------------------- toolkit

def linear(hexa):
    out = []
    for i in (0, 2, 4):
        c = int(hexa[i:i + 2], 16) / 255
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*out, 1.0)


def material(name):
    m = bpy.data.materials.get(name)
    if m:
        return m
    spec = PALETTE[name]
    m = bpy.data.materials.new(name)
    if m.node_tree is None:
        m.use_nodes = True
    m.use_backface_culling = name not in DOUBLE_SIDED
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    b.inputs["Base Color"].default_value = linear(spec[0])
    b.inputs["Metallic"].default_value = spec[1]
    b.inputs["Roughness"].default_value = spec[2]
    if len(spec) > 3:
        b.inputs["Emission Color"].default_value = linear(spec[0])
        b.inputs["Emission Strength"].default_value = spec[3]
    m.diffuse_color = linear(spec[0])
    return m


@contextmanager
def at(x=0, y=0, z=0, rx=0, ry=0, rz=0, s=1):
    """Everything built inside is moved / rotated (degrees) / scaled."""
    sc = Matrix.Diagonal((*(s if isinstance(s, tuple) else (s, s, s)), 1))
    rot = Euler([math.radians(a) for a in (rx, ry, rz)]).to_matrix().to_4x4()
    _xf.append(_xf[-1] @ Matrix.Translation((x, y, z)) @ rot @ sc)
    try:
        yield
    finally:
        _xf.pop()


def mesh(mat, verts, faces, bevel=0.0, seg=1, angle=38, solid=True, mats=None):
    """Adds a part. `bevel` > 0 gets a bevel modifier with hardened normals, otherwise smooth-by-angle shading."""
    me = bpy.data.meshes.new("part")
    me.from_pydata([_xf[-1] @ Vector(v) for v in verts], [], faces)
    names = mat if isinstance(mat, (list, tuple)) else [mat]
    for n in names:
        me.materials.append(material(n))
    if mats:
        for p, i in zip(me.polygons, mats):
            p.material_index = i
    if solid:
        bm = bmesh.new()
        bm.from_mesh(me)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me)
        bm.free()
    me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    ob = bpy.data.objects.new("part", me)
    bpy.context.scene.collection.objects.link(ob)
    if bevel > 0:
        mod = ob.modifiers.new("bevel", "BEVEL")
        mod.width = bevel
        mod.segments = seg
        mod.limit_method = "ANGLE"
        mod.angle_limit = math.radians(32)
        mod.harden_normals = True
        mod.use_clamp_overlap = True
    else:
        me.set_sharp_from_angle(angle=math.radians(angle))
    _parts.append(ob)
    return ob


def loft(mat, rings, cap=True, **kw):
    """Skins equal-length closed rings. A one-point ring closes to a tip."""
    verts, faces, idx = [], [], []
    for r in rings:
        idx.append(list(range(len(verts), len(verts) + len(r))))
        verts += r
    for a, b in zip(idx, idx[1:]):
        n = max(len(a), len(b))
        for i in range(n):
            j = (i + 1) % n
            if len(a) == 1:
                faces.append((a[0], b[j], b[i]))
            elif len(b) == 1:
                faces.append((a[i], a[j], b[0]))
            else:
                faces.append((a[i], a[j], b[j], b[i]))
    if cap:
        for r in (idx[0], idx[-1]):
            if len(r) > 2:
                faces.append(tuple(r))
    return mesh(mat, verts, faces, **kw)


def box(mat, w, d, h, x=0, y=0, z=0, bevel=0.03, seg=1, taper=1.0, rx=0, ry=0, rz=0, wonk=0.012):
    """Box standing on (x, y, z), rotated about that point. `taper` scales the top, `wonk` is hand-carved wobble."""
    tx, ty = taper if isinstance(taper, tuple) else (taper, taper)
    k = min(w, d, h) * wonk * 2

    def j(v):
        return v + rng.uniform(-k, k)
    lo = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    with at(x, y, z, rx, ry, rz):
        return loft(mat, [[(j(a * w / 2), j(b * d / 2), 0) for a, b in lo],
                          [(j(a * w / 2 * tx), j(b * d / 2 * ty), h) for a, b in lo]],
                    bevel=min(bevel, min(w, d, h) * 0.45), seg=seg)


def lathe(mat, prof, n=16, x=0, y=0, z=0, rx=0, ry=0, rz=0, phase=0.0, **kw):
    """Revolves [(radius, height)] about z."""
    with at(x, y, z, rx, ry, rz):
        rings = [[(0, 0, h)] if r <= 1e-6 else
                 [(r * math.cos(TAU * (i + phase) / n), r * math.sin(TAU * (i + phase) / n), h) for i in range(n)]
                 for r, h in prof]
        return loft(mat, rings, **kw)


def cyl(mat, r, h, x=0, y=0, z=0, r2=None, n=16, bevel=0.015, **kw):
    r2 = r if r2 is None else r2
    b = min(bevel, h * 0.4, min(r, r2) * 0.5)
    prof = [(r - b, 0), (r, b), (r2, h - b), (r2 - b, h)] if b > 0 else [(r, 0), (r2, h)]
    return lathe(mat, prof, n, x, y, z, **kw)


def ring(mat, R, r, x=0, y=0, z=0, n=24, m=8, rx=0, ry=0, rz=0, h=1.0, arc=1.0):
    """Torus about z; `h` stretches the tube vertically."""
    full = arc >= 1
    k = n if full else n + 1
    verts = []
    with at(x, y, z, rx, ry, rz):
        for i in range(k):
            a = TAU * arc * i / n
            for q in range(m):
                b = TAU * (q + 0.5) / m
                rr = R + r * math.cos(b)
                verts.append((rr * math.cos(a), rr * math.sin(a), r * h * math.sin(b)))
        faces = [(i * m + q, ((i + 1) % k) * m + q, ((i + 1) % k) * m + (q + 1) % m, i * m + (q + 1) % m)
                 for i in range(n) for q in range(m)]
        if not full:
            faces += [tuple(range(m)), tuple(range(n * m, n * m + m))]
        return mesh(mat, verts, faces, angle=50)


def ball(mat, r, x=0, y=0, z=0, s=(1, 1, 1), n=14, m=8, rx=0, ry=0, rz=0):
    with at(x, y, z, rx, ry, rz, s):
        return lathe(mat, [(r * math.sin(PI * i / m), -r * math.cos(PI * i / m)) for i in range(m + 1)], n, angle=60)


def extrude(mat, poly, depth, x=0, y=0, z=0, bevel=0.03, seg=1, rx=0, ry=0, rz=0):
    """Polygon [(x, z)] given depth along y, centred on y."""
    with at(x, y, z, rx, ry, rz):
        return loft(mat, [[(a, -depth / 2, b) for a, b in poly], [(a, depth / 2, b) for a, b in poly]],
                    bevel=bevel, seg=seg)


def spline(pts, steps):
    """Catmull-Rom through tuples of any size."""
    p = [tuple(2 * a - b for a, b in zip(pts[0], pts[1])), *pts, tuple(2 * a - b for a, b in zip(pts[-1], pts[-2]))]
    out = []
    for i in range(1, len(p) - 2):
        for k in range(steps):
            t = k / steps
            out.append(tuple(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t
                                    + (3 * b - a - 3 * c + d) * t ** 3)
                             for a, b, c, d in zip(p[i - 1], p[i], p[i + 1], p[i + 2])))
    out.append(tuple(pts[-1]))
    return out


def tube(mat, pts, n=8, steps=4, side=None, lobes=0, flute=0.0, wall=0.0, **kw):
    """Sweeps an ellipse along [(x, y, z, half_width[, half_height])]. `side` fixes the width axis.
    `lobes`/`flute` scallop the cross-section towards the end; `wall` makes it a hollow horn."""
    q = spline([p if len(p) == 5 else (*p, p[3]) for p in pts], steps) if steps > 1 else \
        [p if len(p) == 5 else (*p, p[3]) for p in pts]
    c = [Vector(p[:3]) for p in q]
    rings, u = [], Vector(side) if side else None
    for i, p in enumerate(q):
        t = (c[min(i + 1, len(c) - 1)] - c[max(i - 1, 0)]).normalized()
        if u is None:
            u = t.orthogonal()
        u = (u - t * u.dot(t)).normalized()
        v = t.cross(u)
        f = flute * (i / (len(q) - 1)) ** 3
        rings.append([(k, u, v, c[i], p[3] * (1 + f * abs(math.cos(lobes * PI * k / n))),
                       p[4] * (1 + f * abs(math.cos(lobes * PI * k / n)))) for k in range(n)])

    def pt(e, inset=0.0):
        k, uu, vv, cc, a, b = e
        an = TAU * k / n
        return tuple(cc + uu * math.cos(an) * max(a - inset, 0.002) + vv * math.sin(an) * max(b - inset, 0.002))
    out = [[pt(e) for e in r] for r in rings]
    if wall:
        out += [[pt(e, wall) for e in r] for r in reversed(rings)]
    kw.setdefault("angle", 55)
    return loft(mat, out, **kw)


def star(points, r1, r2, phase=0.25):
    return [((r1 if i % 2 == 0 else r2) * math.cos(TAU * (i / (2 * points) + phase)),
             (r1 if i % 2 == 0 else r2) * math.sin(TAU * (i / (2 * points) + phase))) for i in range(points * 2)]


def arc_pts(cx, cz, r, a0, a1, n, rz=None):
    rz = r if rz is None else rz
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
             cz + rz * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


def knob(x, y, z, r=0.045):
    """Brass knob pointing at the viewer (-y)."""
    lathe("brass", [(r * 0.75, 0), (r * 0.4, r * 0.35), (r * 0.5, r * 0.6), (r, r * 1.1), (r * 0.75, r * 1.75), (0, r * 1.95)],
          10, x, y, z, rx=90, angle=50)


def drawer(mat, w, h, x, y, z, knobs=1, trim="dark_oak", r=0.045):
    """Drawer front on plane y (facing -y); z is its bottom."""
    box(trim, w, 0.05, h, x, y, z, bevel=0.015)
    box(mat, w - 0.07, 0.05, h - 0.07, x, y - 0.03, z + 0.035, bevel=0.022)
    for i in range(knobs):
        knob(x + (i - (knobs - 1) / 2) * w * 0.5, y - 0.052, z + h / 2, r)


def bun_foot(mat, r, h, x, y, z=0):
    lathe(mat, [(r * 0.6, 0), (r, h * 0.3), (r, h * 0.62), (r * 0.62, h * 0.85), (r * 0.75, h)], 12, x, y, z, angle=50)


# ----------------------------------------------------------------------------------------------------------- models

def armchair():
    for sx in (-1, 1):
        for sy in (-1, 1):
            bun_foot("dark_oak", 0.1, 0.19, sx * 0.55, 0.02 + sy * 0.46)
    box("oxblood", 1.36, 1.12, 0.27, 0, 0.03, 0.17, bevel=0.06, seg=2)
    box("dark_oak", 1.22, 0.05, 0.06, 0, -0.545, 0.2, bevel=0.015)
    box("ox_felt", 0.88, 0.94, 0.24, 0, -0.09, 0.42, bevel=0.1, seg=3)
    # winged, arched back leaning away
    with at(0, 0.36, 0.38, rx=-9):
        back = [(-0.52, 0), (0.52, 0), (0.6, 0.78)] + arc_pts(0, 0.8, 0.6, 8, 172, 10, 0.42) + [(-0.6, 0.78)]
        extrude("oxblood", back, 0.3, 0, 0.06, 0, bevel=0.09, seg=3)
        inner = [(-0.38, 0.12), (0.38, 0.12), (0.44, 0.76)] + arc_pts(0, 0.78, 0.44, 8, 172, 8, 0.3) + [(-0.44, 0.76)]
        extrude("ox_felt", inner, 0.14, 0, -0.1, 0, bevel=0.055, seg=2)
        for bx, bz in ((-0.22, 0.88), (0, 0.88), (0.22, 0.88), (-0.11, 0.66), (0.11, 0.66)):
            ball("brass", 0.032, bx, -0.175, bz, n=8, m=5)
        for sx in (-1, 1):
            with at(sx * 0.6, -0.12, 0.42, rz=sx * -8):
                wing = [(0.12, 0), (0.14, 0.62), (0.02, 0.68), (-0.16, 0.56), (-0.2, 0.36), (-0.12, 0.1), (-0.14, 0)]
                with at(rz=90):
                    extrude("oxblood", [(a, b) for a, b in wing], 0.16, bevel=0.06, seg=2)
    for sx in (-1, 1):
        box("oxblood", 0.24, 1.0, 0.42, sx * 0.59, -0.02, 0.36, bevel=0.05, seg=2)
        cyl("oxblood", 0.17, 1.08, sx * 0.61, 0.5, 0.8, n=16, bevel=0.05, rx=90)
        cyl("brass", 0.1, 0.03, sx * 0.61, -0.575, 0.8, n=14, bevel=0.012, rx=90)
        cyl("dark_oak", 0.055, 0.03, sx * 0.61, -0.595, 0.8, n=10, bevel=0.012, rx=90)
        for i in range(4):
            ball("brass", 0.024, sx * 0.59, -0.525, 0.3 + i * 0.1, n=8, m=4)
    with at(0.2, 0.1, 0.62, rx=-24, ry=10, rz=-14):
        box("moss", 0.44, 0.17, 0.42, bevel=0.08, seg=2)
        ball("plaster", 0.035, 0, -0.09, 0.21, n=8, m=4)


def bookcase():
    W, H, D = 1.8, 3.4, 0.6
    box("dark_oak", W, D, 0.2, bevel=0.035)
    box("honey", W - 0.1, D - 0.06, 0.05, 0, 0, 0.19, bevel=0.015)
    box("shadow_oak", W - 0.2, 0.06, 2.8, 0, 0.22, 0.2, bevel=0)
    for sx in (-1, 1):
        box("dark_oak", 0.13, D - 0.1, 2.82, sx * 0.79, 0.01, 0.22, bevel=0.03)
        box("honey", 0.07, 0.04, 2.5, sx * 0.79, -0.25, 0.38, bevel=0.018)
        ball("brass", 0.045, sx * 0.79, -0.265, 2.95, n=10, m=5)
    box("dark_oak", W - 0.04, D - 0.04, 0.12, 0, 0, 3.0, bevel=0.03)
    box("honey", W + 0.0, D, 0.09, 0, 0, 3.11, bevel=0.035)
    crest = [(-0.82, 0), (0.82, 0), (0.8, 0.07), (0.5, 0.09), (0.3, 0.18), (0, 0.21), (-0.3, 0.18), (-0.5, 0.09), (-0.8, 0.07)]
    extrude("dark_oak", crest, 0.4, 0, 0.03, 3.19, bevel=0.025)
    cyl("brass", 0.065, 0.04, 0, -0.165, 3.29, n=12, rx=90)
    pitch = 0.69
    covers = ["oxblood", "moss", "honey_light", "slate", "ox_felt", "plaster"]
    last = None

    def book(x, z, w, h, d, lean=0.0, colour=None):
        nonlocal last
        c = colour or rng.choice([k for k in covers if k != last])
        last = c
        with at(x, -0.2, z, ry=lean):
            box(c, w, d, h, 0, d / 2, 0, bevel=0.018, wonk=0)
            box("honey" if c == "plaster" else "plaster", w * 0.62, d * 0.8, 0.02, 0, d * 0.56, h - 0.01, bevel=0, wonk=0)
            if rng.random() < 0.55 and w > 0.09:
                box("brass", w * 0.9, 0.02, 0.035, 0, -0.004, h * rng.choice((0.2, 0.72)), bevel=0, wonk=0)
    for s in range(4):
        z = 0.24 + s * pitch
        if s:
            box("honey", W - 0.28, D - 0.12, 0.07, 0, 0.01, z - 0.07, bevel=0.018)
        x, end = -0.71, 0.71
        gap = {0: 0.42, 1: -0.1, 2: 0.1, 3: -0.35}[s]     # where an ornament or a flat stack sits
        gw = {0: 0.42, 1: 0.32, 2: 0.44, 3: 0.32}[s]
        done = False
        while x < end - 0.07:
            if not done and x > gap - gw / 2 - 0.06:
                cx = x + gw / 2
                if s in (0, 2):
                    zz = z
                    for _ in range(3):
                        h = rng.uniform(0.08, 0.12)
                        bw = rng.uniform(0.32, 0.4)
                        c = rng.choice([k for k in covers if k != last])
                        last = c
                        box(c, bw, 0.34, h, cx, 0, zz, bevel=0.018, rz=rng.uniform(-7, 7))
                        zz += h
                    if s == 0:
                        lathe("brass", [(0.07, 0), (0.03, 0.05), (0.09, 0.12), (0.06, 0.2), (0.075, 0.22), (0.05, 0.22), (0, 0.18)], 10, cx, 0, zz)
                    else:
                        ball("sea", 0.105, cx, 0, zz + 0.1, n=12, m=7)
                        cyl("brass", 0.07, 0.03, cx, 0, zz, n=10)
                elif s == 1:   # hourglass
                    for dz in (0, 0.38):
                        cyl("brass", 0.115, 0.045, cx, -0.04, z + dz, n=12)
                    lathe("glass", [(0.08, 0.04), (0.085, 0.1), (0.018, 0.21), (0.085, 0.32), (0.08, 0.385)], 12, cx, -0.04, z)
                    for a in (0.5, 2.6, 4.7):
                        cyl("dark_oak", 0.012, 0.35, cx + 0.095 * math.cos(a), -0.04 + 0.095 * math.sin(a), z + 0.04, n=5, bevel=0)
                else:           # little urn
                    lathe("terracotta", [(0.07, 0), (0.06, 0.03), (0.13, 0.16), (0.12, 0.27), (0.055, 0.34), (0.08, 0.39), (0.05, 0.39), (0, 0.33)], 12, cx, -0.04, z)
                x += gw
                done = True
                continue
            w = min(rng.choice((0.085, 0.1, 0.12, 0.15, 0.17)), end - x)
            h = rng.uniform(0.4, 0.57)
            lean = 9 if (rng.random() < 0.12 and end - x > 0.3) else 0
            book(x + w / 2, z, w - 0.006, h, rng.uniform(0.3, 0.38), lean)
            x += w + (0.085 if lean else 0)


def workbench():
    for i, m in enumerate(("honey", "honey_light", "honey")):
        box(m, 2.6, 0.325, 0.15, 0, (i - 1) * 0.335, 0.9, bevel=0.03)
    for sx in (-1, 1):
        for sy in (-1, 1):
            box("dark_oak", 0.2, 0.2, 0.9, sx * 1.05, sy * 0.36, 0, bevel=0.035)
        box("dark_oak", 0.14, 0.6, 0.14, sx * 1.05, 0, 0.16, bevel=0.025)
    box("dark_oak", 2.2, 0.08, 0.2, 0, 0.36, 0.7, bevel=0.025)
    box("dark_oak", 2.0, 0.08, 0.24, 0, -0.38, 0.66, bevel=0.025)
    drawer("honey", 0.62, 0.21, 0.55, -0.43, 0.675)
    for i in range(3):
        box("honey", 2.2, 0.22, 0.06, 0, (i - 1) * 0.235, 0.27, bevel=0.02)
    # vise on the left front
    with at(-0.72, -0.5, 0):
        box("iron", 0.4, 0.1, 0.27, 0, -0.01, 0.75, bevel=0.03)
        box("iron", 0.4, 0.1, 0.27, 0, -0.17, 0.75, bevel=0.03)
        cyl("iron", 0.04, 0.3, 0, 0, 0.84, n=10, rx=90)
        cyl("brass", 0.065, 0.07, 0, -0.27, 0.84, n=12, rx=90)
        cyl("honey_light", 0.022, 0.34, -0.12, -0.31, 0.72, n=8, ry=45)
        for e in (-1, 1):
            ball("brass", 0.035, e * 0.12, -0.31, 0.84 + e * 0.12, n=8, m=5)
    # stores under the bench: toolbox, paint tins, offcuts
    with at(-0.45, 0, 0.33):
        box("ox_felt", 0.62, 0.36, 0.24, bevel=0.03)
        for sx in (-1, 1):
            box("ox_felt", 0.05, 0.3, 0.2, sx * 0.27, 0, 0.2, bevel=0.015, taper=(1, 0.4))
        cyl("honey_light", 0.028, 0.6, -0.3, 0, 0.36, n=8, ry=90)
        box("brass", 0.1, 0.03, 0.08, 0, -0.185, 0.12, bevel=0.012)
    for x, y, c in ((0.22, -0.1, "moss"), (0.5, 0.06, "slate")):
        cyl(c, 0.12, 0.23, x, y, 0.33, n=14)
        ring("brass", 0.12, 0.012, x, y, 0.55, n=14, m=5)
        cyl("plaster", 0.1, 0.02, x, y, 0.545, n=14, bevel=0)
    for i in range(3):
        box("honey_light", 0.09, 0.56, 0.07, 0.78 + (i % 2) * 0.1, 0, 0.33 + i * 0.07, rz=(i - 1) * 7, bevel=0.015)


CONTINENTS = [(52, -105, 20, 32), (38, -95, 14, 20), (68, -90, 10, 40), (18, -98, 8, 9), (72, -42, 10, 16),
              (-8, -60, 16, 17), (-32, -66, 20, 8), (14, 8, 18, 24), (-14, 26, 22, 13), (50, 15, 12, 20),
              (55, 60, 17, 40), (58, 110, 14, 36), (34, 95, 16, 26), (18, 78, 12, 8), (22, 46, 10, 10),
              (10, 104, 12, 7), (-3, 118, 6, 16), (-25, 134, 12, 19), (-86, 0, 14, 180), (37, 138, 7, 5)]


def globe():
    lathe("dark_oak", [(0.33, 0), (0.35, 0.03), (0.35, 0.07), (0.26, 0.11), (0.12, 0.14), (0.075, 0.18), (0.11, 0.215),
                       (0.06, 0.25), (0.05, 0.28)], 20, angle=45)
    ring("brass", 0.3, 0.022, 0, 0, 0.095, n=24, m=6)
    lathe("brass", [(0.055, 0.26), (0.085, 0.29), (0.05, 0.33), (0.03, 0.34)], 12)
    cz = 0.7
    with at(0, 0, cz, ry=23):
        with at(rx=90):
            ring("brass", 0.385, 0.026, n=36, m=6, h=1.3)
        for s in (-1, 1):
            cyl("brass", 0.03, 0.07, 0, 0, s * 0.37 - 0.035, n=8)
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=4, radius=0.34)
        # coarse enough to look whittled, fine enough to recognise the continents
        bmesh.ops.unsubdivide(bm, verts=bm.verts, iterations=1)
        verts = [v.co.normalized() for v in bm.verts]
        faces = [[v.index for v in f.verts] for f in bm.faces]
        bm.free()

        def land(p):
            lat, lon = math.degrees(math.asin(max(-1, min(1, p.z)))), math.degrees(math.atan2(p.y, p.x)) - 100 + 180
            for la, lo, dla, dlo in CONTINENTS:
                dl = (lon - lo + 540) % 360 - 180
                if ((lat - la) / dla) ** 2 + (dl / dlo) ** 2 < 1:
                    return True
            return False
        up = [land(p) for p in verts]
        mats = [1 if sum(up[i] for i in f) * 2 > len(f) else 0 for f in faces]
        mesh(["sea", "plaster"], [p * (0.35 if u else 0.337) for p, u in zip(verts, up)], faces, mats=mats, angle=30)


def gramophone():
    box("dark_oak", 0.7, 0.7, 0.07, bevel=0.025)
    box("honey", 0.6, 0.6, 0.2, 0, 0, 0.06, bevel=0.025)
    box("dark_oak", 0.68, 0.68, 0.06, 0, 0, 0.25, bevel=0.025)
    for sx in (-1, 1):
        for sy in (-1, 1):
            box("dark_oak", 0.08, 0.08, 0.22, sx * 0.29, sy * 0.29, 0.05, bevel=0.02)
    extrude("brass", star(4, 0.085, 0.035, 0), 0.03, 0, -0.305, 0.16, bevel=0.008)
    cyl("brass", 0.275, 0.03, -0.02, -0.02, 0.31, n=28, bevel=0.01)
    lathe("ink", [(0.26, 0.33), (0.265, 0.345), (0.25, 0.357), (0.2, 0.352), (0.15, 0.357), (0.1, 0.352), (0, 0.352)], 28,
          -0.02, -0.02, 0, angle=12)
    cyl("oxblood", 0.09, 0.012, -0.02, -0.02, 0.35, n=16, bevel=0.004)
    ball("brass", 0.02, -0.02, -0.02, 0.37, n=8, m=5)
    # crank
    tube("iron", [(0.3, 0.05, 0.17, 0.022), (0.44, 0.05, 0.17, 0.022), (0.45, 0.05, 0.07, 0.022)], 8, steps=1)
    cyl("dark_oak", 0.035, 0.13, 0.42, 0.05, 0.07, n=10, ry=90)
    # horn: rises at the back, swoops forward and flares like a morning glory
    with at(0, 0, 0, rz=16):
        path = [(0, 0.3, 0.3, 0.035), (0, 0.33, 0.46, 0.035), (0, 0.29, 0.6, 0.045), (0, 0.17, 0.665, 0.065),
                (0, 0.02, 0.665, 0.105), (0, -0.12, 0.65, 0.175), (0, -0.2, 0.64, 0.29)]
        tube("brass", path, 24, steps=2, side=(1, 0, 0), lobes=8, flute=0.13, wall=0.016, angle=60)
        inner = [(x, y - 0.006, z, r - 0.02) for x, y, z, r in path[3:]]
        tube("oxblood", inner, 24, steps=2, side=(1, 0, 0), lobes=8, flute=0.1, wall=0.008, angle=60)
        lathe("dark_oak", [(0.07, 0), (0.07, 0.04), (0.045, 0.07)], 12, 0, 0.3, 0.3)
        # tone arm and needle head
        tube("brass", [(0, 0.27, 0.4, 0.022), (0.02, 0.17, 0.42, 0.02), (0.02, 0.1, 0.385, 0.018)], 8, steps=3)
        cyl("brass", 0.045, 0.035, 0.0, 0.09, 0.385, n=12, ry=90)


def rug_round():
    bands = [(1.7, 1.52, "oxblood", 0.04), (1.52, 1.45, "plaster", 0.036), (1.45, 1.08, "moss", 0.036),
             (1.08, 1.0, "brass_felt", 0.04), (1.0, 0.62, "oxblood", 0.036), (0.62, 0.54, "plaster", 0.04),
             (0.54, 0.0, "moss", 0.036)]
    for r1, r0, m, h in bands:
        m = "honey_light" if m == "brass_felt" else m
        prof = [(r1, 0.0), (r1, h - 0.008), (r1 - 0.012, h)]
        prof += [(r0 + 0.004, h), (r0, h - 0.008), (r0, 0.0)] if r0 else [(0, h)]
        lathe(m, prof, 36, cap=not r0, angle=30)

    def flat(m, poly, a, r, h=0.04):
        with at(rz=a):
            with at(r, 0, 0, rz=-90):
                loft(m, [[(x, y, 0.02) for x, y in poly], [(x, y, h) for x, y in poly]], angle=20)
    for i in range(16):
        flat("plaster" if i % 2 else "honey_light", [(-0.13, 0), (0, -0.12), (0.13, 0), (0, 0.12)], i * 22.5, 1.265)
        flat("oxblood", [(-0.055, 0), (0, -0.05), (0.055, 0), (0, 0.05)], i * 22.5, 1.265, 0.043)
        flat("moss", [(-0.05, 0), (0, -0.05), (0.05, 0), (0, 0.05)], i * 22.5 + 11.25, 1.61, 0.043)
    for i in range(12):
        flat("plaster", [(-0.075, -0.1), (0.075, -0.1), (0, 0.12)], i * 30, 0.8)
        flat("honey_light", [(-0.04, 0.0), (0, -0.04), (0.04, 0), (0, 0.04)], i * 30 + 15, 0.82)
    flat("honey_light", star(8, 0.42, 0.2), 0, 0)
    flat("oxblood", star(8, 0.24, 0.12, 0.25 + 1 / 16), 0, 0, 0.043)
    for i in range(44):
        with at(rz=(i + 0.5) * 360 / 44):
            box("plaster", 0.12, 0.12, 0.024, 1.742, 0, 0, bevel=0, rz=rng.uniform(-6, 6))


def potted_fern():
    lathe("terracotta", [(0.2, 0), (0.22, 0.02), (0.29, 0.3), (0.34, 0.31), (0.36, 0.34), (0.36, 0.42), (0.34, 0.44),
                         (0.3, 0.44), (0.29, 0.39), (0, 0.4)], 20, angle=40)
    ring("plaster", 0.262, 0.016, 0, 0, 0.17, n=20, m=6)
    ring("plaster", 0.247, 0.01, 0, 0, 0.115, n=20, m=5)
    cyl("shadow_oak", 0.29, 0.03, 0, 0, 0.385, n=16, bevel=0)

    def frond(a, reach, top, droop, mat, tilt):
        with at(0, 0, 0.4, rz=a):
            pts = spline([(0.03, 0, 0.0, 0.017), (reach * 0.3, 0, top * 0.72, 0.015), (reach * 0.7, 0, top, 0.012),
                          (reach, 0, top - droop, 0.005)], 5)
            tube(mat, pts, 4, steps=1, side=(0, 1, 0))
            n = 10
            for i in range(n):
                t = 0.24 + 0.76 * i / (n - 1)
                k = t * (len(pts) - 1)
                j = min(int(k), len(pts) - 2)
                p = Vector(pts[j][:3]).lerp(Vector(pts[j + 1][:3]), k - j)
                d = (Vector(pts[j + 1][:3]) - Vector(pts[j][:3])).normalized()
                ln = 0.2 * math.sin(PI * min(1, (t - 0.12) * 1.02)) ** 0.7 + 0.03
                up = d.cross(Vector((0, 1, 0))) * -1
                for s in (-1, 1):
                    out = (Vector((0, s, 0)) + d * 0.45 - up * 0.18).normalized()
                    wv = d * 0.042
                    mid = p + out * ln * 0.45
                    mesh(mat, [p, mid - wv - up * 0.012, p + out * ln, mid + wv - up * 0.012, mid + up * 0.014],
                         [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], solid=False, angle=180)
    for i in range(8):
        frond(i * 45 + rng.uniform(-8, 8), rng.uniform(0.56, 0.66), rng.uniform(0.34, 0.46), rng.uniform(0.2, 0.32),
              "leaf" if i % 2 else "leaf_dark", 0)
    for i in range(6):
        frond(i * 60 + 20 + rng.uniform(-8, 8), rng.uniform(0.28, 0.4), rng.uniform(0.66, 0.78), rng.uniform(0.02, 0.1),
              "leaf_dark" if i % 3 == 0 else "leaf", 0)


def holed_plate(mat, w, h, r, d, x, y, z, n=32, bevel=0.012):
    """Upright w x h plate centred on (x, y, z) with a round hole, thickness d along y."""
    def edge(a):
        c, s = math.cos(a), math.sin(a)
        k = min(w / 2 / abs(c) if abs(c) > 1e-6 else 9, h / 2 / abs(s) if abs(s) > 1e-6 else 9)
        return c * k, s * k
    corner = math.atan2(h, w)
    angs = sorted([TAU * i / n for i in range(n)], key=lambda v: v)
    for ca in (corner, PI - corner, PI + corner, TAU - corner):      # snap the closest spoke to each corner
        i = min(range(n), key=lambda q: abs(angs[q] - ca))
        angs[i] = ca
    with at(x, y, z):
        inn = [(r * math.cos(a), r * math.sin(a)) for a in angs]
        out = [edge(a) for a in angs]
        loops = [[(a, -d / 2, b) for a, b in out], [(a, -d / 2, b) for a, b in inn],
                 [(a, d / 2, b) for a, b in inn], [(a, d / 2, b) for a, b in out]]
        loops.append(loops[0])
        verts = sum(loops[:4], [])
        faces = [(p * n + i, p * n + (i + 1) % n, ((p + 1) % 4) * n + (i + 1) % n, ((p + 1) % 4) * n + i)
                 for p in range(4) for i in range(n)]
        return mesh(mat, verts, faces, bevel=bevel)


def grandfather_body():
    # base
    box("dark_oak", 1.1, 0.7, 0.16, bevel=0.035)
    box("honey", 0.98, 0.62, 0.62, 0, 0, 0.15, bevel=0.03)
    box("dark_oak", 0.72, 0.04, 0.42, 0, -0.315, 0.25, bevel=0.018)
    extrude("honey_light", [(-0.27, 0), (0, -0.14), (0.27, 0), (0, 0.14)], 0.05, 0, -0.335, 0.46, bevel=0.018)
    ball("brass", 0.035, 0, -0.365, 0.46, n=10, m=5)
    box("dark_oak", 1.06, 0.68, 0.09, 0, 0, 0.76, bevel=0.03)
    box("honey", 0.92, 0.6, 0.06, 0, 0, 0.84, bevel=0.025)
    # trunk: an open box, window 0.5 x 1.25 looking onto a dark back board
    z0, z1 = 0.88, 2.34
    for sx in (-1, 1):
        box("honey", 0.13, 0.54, z1 - z0, sx * 0.34, 0.0, z0, bevel=0.025)
        box("dark_oak", 0.055, 0.05, 1.18, sx * 0.355, -0.275, z0 + 0.15, bevel=0.018)
        for z in (z0 + 0.09, z1 - 0.11):
            ball("brass", 0.036, sx * 0.355, -0.275, z, n=10, m=5)
    box("shadow_oak", 0.6, 0.05, z1 - z0, 0, 0.22, z0, bevel=0)
    box("honey", 0.6, 0.5, 0.09, 0, 0.0, z0, bevel=0.02)
    arch = [(-0.29, 0.2), (-0.29, -0.06), (-0.26, -0.07)] + arc_pts(0, -0.07, 0.25, 180, 0, 10, 0.17) + \
           [(0.26, -0.07), (0.29, -0.06), (0.29, 0.2)]
    extrude("honey", arch, 0.09, 0, -0.215, z1 - 0.17, bevel=0.012)
    box("brass", 0.52, 0.03, 0.03, 0, -0.255, z0 + 0.09, bevel=0.01)
    # hood
    box("dark_oak", 1.0, 0.64, 0.07, 0, 0, 2.3, bevel=0.025)
    box("honey", 1.08, 0.69, 0.07, 0, 0, 2.355, bevel=0.03)
    box("honey", 0.98, 0.5, 0.96, 0, 0.06, 2.41, bevel=0.02)
    holed_plate("honey_light", 0.98, 0.96, 0.42, 0.13, 0, -0.255, 2.9)
    cyl("shadow_oak", 0.44, 0.02, 0, -0.2, 2.9, n=32, bevel=0, rx=90)
    with at(0, -0.325, 2.9, rx=90):
        ring("brass", 0.445, 0.03, n=36, m=8, h=1.0)
    for sx in (-1, 1):
        for sz in (-1, 1):
            extrude("brass", star(4, 0.055, 0.022, 0), 0.02, sx * 0.405, -0.325, 2.9 + sz * 0.395, bevel=0.005)
        lathe("dark_oak", [(0.05, 0), (0.05, 0.06), (0.03, 0.09), (0.04, 0.45), (0.03, 0.82), (0.05, 0.85), (0.05, 0.92)],
              10, sx * 0.5, -0.29, 2.42, angle=45)
    box("dark_oak", 1.08, 0.69, 0.07, 0, 0, 3.36, bevel=0.028)
    crown = [(-0.52, 0), (0.52, 0), (0.5, 0.06), (0.36, 0.06)] + arc_pts(0, 0.05, 0.31, 0, 180, 10, 0.13) + \
            [(-0.36, 0.06), (-0.5, 0.06)]
    extrude("honey", crown, 0.56, 0, 0.0, 3.41, bevel=0.022)
    for x, z, s in ((-0.45, 3.45, 0.8), (0.45, 3.45, 0.8), (0, 3.56, 0.32)):
        with at(x, -0.18, z, s=s):
            lathe("brass", [(0.045, 0), (0.025, 0.03), (0.06, 0.08), (0.045, 0.12), (0, 0.19)] if x else
                  [(0.16, 0), (0.15, 0.05), (0, 0.12)], 12, angle=50)


def cabriole(mat, x, y, h, r, out=0.09):
    sx, sy = math.copysign(1, x), math.copysign(1, y)
    k = 0.707
    tube(mat, [(x, y, h, r * 1.25), (x + sx * out * 0.45 * k, y + sy * out * 0.45 * k, h * 0.76, r * 1.2),
               (x - sx * out * 0.3 * k, y - sy * out * 0.3 * k, h * 0.38, r * 0.7),
               (x - sx * out * 0.2 * k, y - sy * out * 0.2 * k, h * 0.12, r * 0.55),
               (x + sx * out * 0.35 * k, y + sy * out * 0.35 * k, h * 0.035, r * 0.95),
               (x + sx * out * 0.35 * k, y + sy * out * 0.35 * k, 0.02, r * 0.8)], 10, steps=3)


def vanity():
    top = [(-0.75, -0.24), (-0.64, -0.35), (-0.3, -0.35), (-0.18, -0.29), (0.18, -0.29), (0.3, -0.35), (0.64, -0.35),
           (0.75, -0.24), (0.75, 0.35), (-0.75, 0.35)]
    loft("dark_oak", [[(x, y, 0.92) for x, y in top], [(x, y, 1.0) for x, y in top]], bevel=0.03, seg=2)
    loft("honey", [[(x * 0.93, y * 0.92, 0.88) for x, y in top], [(x * 0.93, y * 0.92, 0.93) for x, y in top]], bevel=0.012)
    box("honey", 1.3, 0.05, 0.3, 0, 0.27, 0.6, bevel=0.02)
    for sx in (-1, 1):
        box("honey", 0.44, 0.58, 0.36, sx * 0.44, 0, 0.54, bevel=0.03)
        drawer("honey_light", 0.36, 0.145, sx * 0.44, -0.295, 0.72, r=0.034)
        drawer("honey_light", 0.36, 0.145, sx * 0.44, -0.295, 0.565, r=0.034)
        for sy in (-1, 1):
            cabriole("dark_oak", sx * 0.59, sy * 0.24, 0.58, 0.062)
    apron = [(-0.24, 0.0), (-0.24, -0.16)] + arc_pts(-0.12, -0.15, 0.1, 180, 0, 5, -0.07)[1:] + \
            arc_pts(0.12, -0.15, 0.1, 180, 0, 5, -0.07)[:-1] + [(0.24, -0.16), (0.24, 0.0)]
    extrude("honey", apron, 0.05, 0, -0.2, 0.9, bevel=0.012)
    extrude("brass", star(4, 0.06, 0.026, 0), 0.025, 0, -0.235, 0.82, bevel=0.006)


def desk_victorian():
    box("dark_oak", 2.4, 1.1, 0.09, 0, 0, 0.9, bevel=0.035, seg=2)
    box("honey", 2.28, 1.0, 0.05, 0, 0, 0.86, bevel=0.018)
    box("moss", 2.0, 0.74, 0.02, 0, 0, 0.98, bevel=0.006, wonk=0)
    for sy in (-1, 1):
        box("brass", 2.08, 0.035, 0.022, 0, sy * 0.385, 0.98, bevel=0.008, wonk=0)
    for sx in (-1, 1):
        box("brass", 0.035, 0.8, 0.022, sx * 1.022, 0, 0.98, bevel=0.008, wonk=0)
        with at(sx * 0.8, 0, 0):
            box("dark_oak", 0.7, 0.96, 0.1, 0, 0, 0.07, bevel=0.028)
            box("honey", 0.62, 0.9, 0.72, 0, 0, 0.15, bevel=0.03)
            for i, h in enumerate((0.25, 0.22, 0.18)):
                drawer("honey_light", 0.46, h, 0, -0.45, (0.17, 0.43, 0.66)[i], r=0.04)
            for px in (-1, 1):
                lathe("dark_oak", [(0.045, 0), (0.045, 0.05), (0.028, 0.08), (0.042, 0.35), (0.028, 0.6), (0.045, 0.63), (0.045, 0.7)],
                      8, px * 0.285, -0.45, 0.16, angle=50)
                for sy in (-1, 1):
                    bun_foot("dark_oak", 0.075, 0.09, px * 0.25, sy * 0.36)
            box("dark_oak", 0.03, 0.6, 0.44, sx * 0.31, 0, 0.29, bevel=0.012)
    box("honey", 0.94, 0.72, 0.17, 0, 0.04, 0.71, bevel=0.02)
    drawer("honey_light", 0.8, 0.15, 0, -0.33, 0.72, r=0.038)
    box("honey", 0.94, 0.06, 0.6, 0, 0.36, 0.2, bevel=0.02)


def stool():
    lathe("dark_oak", [(0.27, 0.52), (0.3, 0.54), (0.3, 0.58), (0.27, 0.6)], 20)
    lathe("oxblood", [(0.27, 0.58), (0.3, 0.6), (0.305, 0.64), (0.27, 0.68), (0.16, 0.695), (0, 0.69)], 20, angle=70)
    for i in range(16):
        a = TAU * i / 16
        ball("brass", 0.018, 0.3 * math.cos(a), 0.3 * math.sin(a), 0.598, n=6, m=4)
    ball("brass", 0.03, 0, 0, 0.685, s=(1, 1, 0.6), n=8, m=5)
    for i in range(4):
        with at(rz=45 + i * 90):
            with at(0.27, 0, 0.007, ry=-11):
                lathe("honey", [(0.035, 0), (0.05, 0.03), (0.034, 0.08), (0.04, 0.14), (0.058, 0.19), (0.058, 0.22),
                                (0.038, 0.27), (0.052, 0.4), (0.042, 0.545)], 10, angle=50)
    for a, z in ((45, 0.19), (135, 0.22)):
        with at(0, 0, z, rz=a):
            cyl("dark_oak", 0.026, 0.46, -0.23, 0, 0, n=8, ry=90)
    ball("brass", 0.04, 0, 0, 0.205, n=8, m=5)


def crate():
    s = 0.9
    box("shadow_oak", 0.78, 0.78, 0.8, 0, 0, 0.05, bevel=0)
    for f in range(4):
        with at(rz=f * 90):
            for i in range(4):
                box("honey_light" if (i + f) % 3 == 0 else "honey", 0.8, 0.05, 0.19, 0, -0.395, 0.055 + i * 0.2, bevel=0.018, wonk=0.03)
            box("dark_oak", 0.15, 0.15, s, -0.375, -0.375, 0, bevel=0.024)
            for z in (0.0, 0.77):
                box("dark_oak", 0.66, 0.06, 0.13, 0, -0.415, z, bevel=0.022)
            box("dark_oak", 0.1, 0.045, 0.86, -0.3, -0.415, 0.12, ry=43, bevel=0.018)
            for sx in (-1, 1):
                for z in (0.065, 0.835):
                    ball("brass", 0.024, sx * 0.375, -0.45, z, n=8, m=4)
    for i in range(4):
        box("honey" if i % 2 else "honey_light", 0.19, 0.78, 0.05, -0.3 + i * 0.2, 0, 0.82, bevel=0.018, wonk=0.03)


def candelabra():
    lathe("brass", [(0.2, 0), (0.215, 0.02), (0.2, 0.045), (0.11, 0.07), (0.05, 0.11), (0.035, 0.15), (0.065, 0.19),
                    (0.065, 0.215), (0.03, 0.25), (0.026, 0.34), (0.06, 0.385), (0.06, 0.41), (0.028, 0.45), (0.03, 0.52)], 18, angle=50)

    def candle(x, z, h):
        lathe("brass", [(0.03, -0.03), (0.09, 0.0), (0.1, 0.022), (0.085, 0.022), (0.055, 0.012), (0.05, 0.05), (0, 0.05)], 14, x, 0, z, angle=45)
        lathe("wax", [(0.042, 0.02), (0.04, h - 0.01), (0.032, h), (0, h - 0.012)], 12, x, 0, z, angle=45)
        for a, l in ((0.4, 0.07), (2.4, 0.11), (4.4, 0.05)):
            tube("wax", [(x + 0.038 * math.cos(a), 0.038 * math.sin(a), z + h - 0.005, 0.012),
                         (x + 0.043 * math.cos(a), 0.043 * math.sin(a), z + h - l, 0.015)], 6, steps=1)
        cyl("ink", 0.005, 0.03, x, 0, z + h - 0.015, n=5, bevel=0)
        lathe("flame", [(0, 0.0), (0.02, 0.022), (0.021, 0.036), (0.011, 0.065), (0, 0.095)], 8, x, 0, z + h + 0.004, angle=70)
    candle(0, 0.55, 0.255)
    for s in (-1, 1):
        tube("brass", [(0, 0, 0.4, 0.024), (s * 0.12, 0, 0.32, 0.022), (s * 0.25, 0, 0.35, 0.02), (s * 0.29, 0, 0.47, 0.022)], 8, steps=4)
        tube("brass", [(s * 0.12, 0, 0.33, 0.012), (s * 0.15, 0, 0.42, 0.014), (s * 0.1, 0, 0.45, 0.018)], 6, steps=3)
        candle(s * 0.29, 0.48, (0.21, 0.17)[s > 0])


def telescope():
    hub = 1.18
    for i in range(3):
        with at(rz=90 + i * 120):
            tube("honey", [(0.1, 0, hub - 0.02, 0.07, 0.05), (0.62, 0, 0.06, 0.05, 0.04)], 4, steps=1, side=(0, 1, 0), bevel=0.012)
            tube("dark_oak", [(0.085, 0, hub - 0.1, 0.095, 0.065), (0.27, 0, 0.74, 0.088, 0.06)], 4, steps=1, side=(0, 1, 0), bevel=0.015)
            lathe("brass", [(0.045, 0), (0.075, 0.03), (0.075, 0.08), (0.05, 0.12)], 10, 0.62, 0, 0)
            tube("brass", [(0.03, 0, 0.62, 0.02), (0.36, 0, 0.62, 0.02)], 6, steps=1)
    cyl("brass", 0.06, 0.05, 0, 0, 0.595, n=12)
    lathe("brass", [(0.09, hub - 0.12), (0.15, hub - 0.08), (0.15, hub), (0.09, hub + 0.04), (0.05, hub + 0.08), (0.05, hub + 0.2)], 16, angle=45)
    for sx in (-1, 1):
        box("brass", 0.04, 0.12, 0.26, sx * 0.21, 0, hub + 0.14, bevel=0.015)
        cyl("dark_oak", 0.06, 0.05, sx * 0.25 - 0.025, 0, hub + 0.34, n=12, ry=90)
    box("brass", 0.46, 0.12, 0.05, 0, 0, hub + 0.1, bevel=0.018)
    # barrel: +z of this frame looks up and out of the front
    with at(0, 0, hub + 0.34, rx=58, s=(1.3, 1.3, 1)):
        lathe("oxblood", [(0.125, -0.42), (0.135, 0.42)], 20)
        for z, r in ((-0.44, 0.14), (-0.08, 0.145), (0.05, 0.147), (0.36, 0.152)):
            cyl("brass", r, 0.06, 0, 0, z, n=20)
        lathe("brass", [(0.135, 0.42), (0.14, 0.72), (0.18, 0.76), (0.185, 0.9), (0.155, 0.9), (0.15, 0.84), (0.0, 0.84)], 20)
        lathe("glass", [(0.15, 0.84), (0.1, 0.875), (0, 0.89)], 20, angle=70)
        lathe("brass", [(0.09, -0.74), (0.09, -0.42)], 16)
        lathe("dark_oak", [(0.06, -0.9), (0.085, -0.88), (0.07, -0.78), (0.1, -0.74), (0.1, -0.68), (0.07, -0.66)], 14, angle=45)
        # finder scope
        cyl("brass", 0.035, 0.42, 0, 0.215, -0.3, n=10)
        cyl("dark_oak", 0.045, 0.06, 0, 0.215, 0.1, n=10)
        for z in (-0.22, 0.02):
            box("brass", 0.03, 0.09, 0.04, 0, 0.165, z, bevel=0.008)
        cyl("brass", 0.05, 0.04, 0.11, 0, -0.56, n=10, ry=90)


def anvil():
    lathe("honey", [(0.4, 0), (0.37, 0.05), (0.345, 0.2), (0.34, 0.27), (0.315, 0.3)], 11, angle=20)
    lathe("honey_light", [(0.3, 0.295), (0.3, 0.306), (0.0, 0.306)], 11, angle=20)
    for r in (0.21, 0.11):
        ring("dark_oak", r, 0.012, 0, 0, 0.303, n=14, m=4, h=0.7)
    ring("iron", 0.36, 0.022, 0, 0, 0.13, n=22, m=6, h=1.8)
    # front view silhouette, horn towards +x
    foot = [(-0.25, 0), (0.25, 0), (0.25, 0.06), (0.13, 0.12), (0.11, 0.18), (0.19, 0.24), (-0.23, 0.24), (-0.12, 0.18), (-0.13, 0.12), (-0.25, 0.06)]
    extrude("iron", foot, 0.25, 0, 0, 0.3, bevel=0.022)
    box("iron", 0.58, 0.27, 0.15, -0.11, 0, 0.53, bevel=0.028)
    box("steel", 0.54, 0.23, 0.02, -0.11, 0, 0.67, bevel=0.008)
    tube("iron", [(0.14, 0, 0.605, 0.12, 0.07), (0.3, 0, 0.615, 0.095, 0.058), (0.42, 0, 0.635, 0.055, 0.036), (0.5, 0, 0.652, 0.014, 0.012)],
         10, steps=2, side=(0, 1, 0))
    box("ink", 0.05, 0.05, 0.006, -0.32, 0, 0.687, bevel=0)
    box("brass", 0.2, 0.02, 0.07, -0.11, -0.137, 0.57, bevel=0.008)


def barrel():
    H, n = 1.1, 14

    def rad(t):
        return 0.36 + 0.105 * math.sin(PI * t) ** 0.85
    for i in range(n):
        m = ("honey", "honey_light", "honey", "honey", "honey_light")[i % 5]
        half = PI / n * 0.965
        rings = []
        dz = rng.uniform(-0.012, 0.012)
        for k in range(7):
            t = k / 6
            z = H * t + (dz if k == 6 else 0) - (0.012 if k == 6 else 0)
            r = rad(t)
            a = TAU * i / n
            rings.append([(q * math.cos(a + b), q * math.sin(a + b), z)
                          for q, b in ((r, -half), (r * 1.015, 0), (r, half), (r - 0.055, half), (r - 0.055, -half))])
        loft(m, rings, angle=24)
    lathe("shadow_oak", [(0.33, 0.02), (0.4, 0.55), (0.325, 1.0), (0, 1.0)], 14)
    for i in range(4):                                              # lid boards cut to the circle
        x0, x1 = -0.33 + i * 0.165 + 0.004, -0.33 + (i + 1) * 0.165 - 0.004
        xs = [x0 + (x1 - x0) * k / 3 for k in range(4)]
        half = [max(0.05, math.sqrt(max(0, 0.335 ** 2 - q * q))) for q in xs]
        poly = [(q, -e) for q, e in zip(xs, half)] + [(q, e) for q, e in reversed(list(zip(xs, half)))]
        loft("honey_light" if i % 2 else "honey", [[(*q, 0.99) for q in poly], [(*q, 1.03) for q in poly]], bevel=0.012)
    for t, m in ((0.07, "iron"), (0.27, "iron"), (0.73, "iron"), (0.93, "iron")):
        h = 0.075
        r0, r1 = rad(t - h / 2 / H) + 0.014, rad(t + h / 2 / H) + 0.014
        lathe(m, [(r0 - 0.03, H * t - h / 2), (r0, H * t - h / 2), (r1, H * t + h / 2), (r1 - 0.03, H * t + h / 2)], 28, cap=False)
        a = -PI / 2 + 0.5
        ball("brass", 0.024, (rad(t) + 0.018) * math.cos(a), (rad(t) + 0.018) * math.sin(a), H * t, n=8, m=4)
    # tap on the front
    with at(0, -0.44, 0.36):
        cyl("brass", 0.05, 0.04, 0, 0, 0, n=12, rx=90)
        cyl("brass", 0.028, 0.17, 0, 0, 0, n=10, rx=90)
        cyl("brass", 0.032, 0.12, 0, -0.14, -0.08, n=10)
        box("oxblood", 0.15, 0.035, 0.045, 0, -0.14, 0.06, bevel=0.014)


def coat_stand():
    with at(s=(1.3, 1.3, 1)):
        lathe("dark_oak", [(0.09, 0.16), (0.1, 0.22), (0.06, 0.3), (0.05, 0.36), (0.075, 0.42), (0.05, 0.48), (0.045, 1.1), (0.075, 1.16),
                           (0.075, 1.2), (0.045, 1.26), (0.04, 1.95), (0.07, 2.0), (0.07, 2.06), (0.035, 2.12), (0.035, 2.18)], 14, angle=50)
    ring("brass", 0.08, 0.018, 0, 0, 1.23, n=14, m=6)
    for i in range(4):
        with at(rz=45 + 90 * i):
            tube("dark_oak", [(0.03, 0, 0.3, 0.06), (0.17, 0, 0.3, 0.06), (0.3, 0, 0.13, 0.052), (0.42, 0, 0.055, 0.05)], 8, steps=3)
            ball("dark_oak", 0.065, 0.43, 0, 0.065, n=8, m=5)
            tube("brass", [(0.03, 0, 1.92, 0.03), (0.17, 0, 1.86, 0.028), (0.27, 0, 1.95, 0.026), (0.29, 0, 2.05, 0.028)], 8, steps=3)
            ball("brass", 0.04, 0.29, 0, 2.07, n=8, m=5)
    ring("honey", 0.27, 0.028, 0, 0, 0.66, n=20, m=6)
    for i in range(4):
        with at(rz=45 + 90 * i):
            tube("honey", [(0.04, 0, 0.66, 0.018), (0.26, 0, 0.66, 0.018)], 6, steps=1)
    # bowler hat perched on top
    with at(0.02, 0, 2.13, ry=9, rx=5):
        lathe("ink", [(0.13, 0.02), (0.22, 0.0), (0.25, 0.03), (0.24, 0.045), (0.155, 0.03), (0.158, 0.13), (0.14, 0.2), (0.09, 0.24), (0, 0.255)], 16, angle=55)
        lathe("oxblood", [(0.158, 0.035), (0.164, 0.04), (0.164, 0.085), (0.158, 0.09)], 18, cap=False)
    # scarf over the front-right hook
    with at(0.19, 0.19, 1.93, rz=45):
        for dx, l, r in ((-0.07, 0.95, -4), (0.055, 0.68, 5)):
            with at(dx, -0.03 if dx < 0 else 0.03, 0, ry=r):
                box("moss", 0.17, 0.06, l, 0, 0, -l, bevel=0.022)
                for k in range(3):
                    box("plaster", 0.178, 0.068, 0.045, 0, 0, -l + 0.1 + k * 0.085, bevel=0.012)
                for k in range(4):
                    box("plaster", 0.028, 0.03, 0.08, -0.06 + k * 0.04, 0, -l - 0.07, bevel=0)
        box("moss", 0.27, 0.15, 0.08, -0.01, 0, -0.05, bevel=0.035, seg=2)
    # umbrella leaning in the ring
    with at(-0.14, -0.14, 0.06, rx=4, ry=-3):
        lathe("oxblood", [(0.012, 0), (0.035, 0.1), (0.075, 0.5), (0.05, 0.62), (0.06, 0.66), (0.02, 0.72)], 8, angle=20)
        cyl("dark_oak", 0.016, 0.3, 0, 0, 0.7, n=8, bevel=0)
        tube("honey_light", [(0, 0, 0.98, 0.024), (0, 0, 1.06, 0.024), (-0.06, 0, 1.11, 0.024), (-0.12, 0, 1.06, 0.024), (-0.12, 0, 1.0, 0.024)], 6, steps=2)


def crow():
    lathe("dark_oak", [(0.25, 0), (0.26, 0.02), (0.26, 0.05), (0.215, 0.07), (0.205, 0.12), (0.22, 0.135), (0.21, 0.155), (0, 0.155)], 20, angle=40)
    box("brass", 0.17, 0.03, 0.05, 0, -0.215, 0.07, bevel=0.01, rx=8)
    with at(0, 0.02, 0, rz=14):
        for sx in (-1, 1):
            tube("brass", [(sx * 0.07, 0.0, 0.33, 0.026), (sx * 0.075, 0.01, 0.24, 0.018), (sx * 0.075, -0.005, 0.165, 0.018)], 7, steps=2)
            for a in (-30, 0, 30, 180):
                with at(sx * 0.075, -0.005, 0.165, rz=a):
                    tube("brass", [(0, 0, 0.0, 0.018), (0, -0.045, 0.008, 0.016), (0, -0.09, -0.006, 0.006)], 5, steps=1)
        # body and head: one plump sweep from the tail to the crown (side axis = x)
        tube("feather", [(0, 0.21, 0.285, 0.05, 0.03), (0, 0.13, 0.33, 0.12, 0.09), (0, 0.03, 0.4, 0.165, 0.135), (0, -0.05, 0.48, 0.15, 0.135),
                         (0, -0.07, 0.56, 0.115, 0.115), (0, -0.075, 0.63, 0.12, 0.125), (0, -0.075, 0.7, 0.115, 0.12), (0, -0.07, 0.765, 0.05, 0.05)],
             14, steps=2, side=(1, 0, 0), angle=60)
        for i, a in enumerate((-14, 0, 14)):
            with at(0, 0.16, 0.31, rx=-24, rz=a):
                box("feather_dark", 0.085, 0.26, 0.03, 0, 0.12, -0.012 + 0.012 * (i == 1), bevel=0.012)
        for sx in (-1, 1):
            with at(sx * 0.145, 0.02, 0.44, rx=-38, rz=sx * -6, ry=sx * 10):
                for k, (l, dz, w) in enumerate(((0.2, 0.05, 0.13), (0.28, 0.0, 0.12), (0.35, -0.05, 0.1))):
                    tube("feather_dark", [(sx * (0.012 - k * 0.004), -0.1 + k * 0.02, dz, 0.012, 0.02), (sx * (0.022 - k * 0.004), -0.02, dz, 0.024, w * 0.5),
                                          (sx * 0.005, l * 0.6, dz * 0.7, 0.018, w * 0.4), (0, l, dz * 0.5, 0.006, 0.012)], 8, steps=2, side=(1, 0, 0))
        for i, (x, a) in enumerate(((-0.035, -18), (0, 6), (0.035, 24))):   # ruffled crest
            tube("feather_dark", [(x * 0.6, -0.06, 0.745, 0.02), (x, -0.03, 0.785, 0.014), (x * 1.7, 0.02, 0.812 - abs(x) * 0.5, 0.003)], 5, steps=2)
        # beak
        tube("ink", [(0, -0.165, 0.655, 0.06, 0.045), (0, -0.25, 0.655, 0.042, 0.034), (0, -0.33, 0.63, 0.008, 0.01)], 8, steps=3, side=(1, 0, 0))
        tube("iron", [(0, -0.165, 0.615, 0.045, 0.02), (0, -0.24, 0.612, 0.028, 0.014), (0, -0.285, 0.61, 0.006, 0.006)], 8, steps=2, side=(1, 0, 0))
        # the one oversized glass eye
        with at(0.088, -0.137, 0.685, rz=48, rx=90):
            ring("brass", 0.068, 0.016, n=18, m=6)
            lathe("amber_eye", [(0.068, -0.02), (0.066, 0.012), (0.045, 0.038), (0, 0.05)], 16, angle=80)
            lathe("ink", [(0.034, 0.036), (0.031, 0.05), (0, 0.057)], 12, angle=80)
            ball("white", 0.013, 0.02, 0.022, 0.05, n=6, m=4)
        # and the other one, sewn shut
        with at(-0.1, -0.135, 0.685, rz=-48):
            for a in (45, -45):
                box("plaster", 0.014, 0.016, 0.08, 0.04 * math.sin(math.radians(-a)), 0, -0.04 * math.cos(math.radians(a)), ry=a, bevel=0.004)


# ----------------------------------------------------------------------------------------------------------- export

MODELS = [armchair, bookcase, workbench, globe, gramophone, rug_round, potted_fern, grandfather_body, vanity, desk_victorian,
          stool, crate, candelabra, telescope, anvil, barrel, coat_stand, crow]


def finish(name):
    """Applies every modifier, joins the parts into one mesh and writes the GLB."""
    dg = bpy.context.evaluated_depsgraph_get()
    done = []
    for ob in _parts:
        me = bpy.data.meshes.new_from_object(ob.evaluated_get(dg), depsgraph=dg)
        new = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(new)
        done.append(new)
    for ob in _parts:
        bpy.data.objects.remove(ob)
    _parts.clear()
    bpy.ops.object.select_all(action="DESELECT")
    for ob in done:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = done[0]
    bpy.ops.object.join()
    ob = bpy.context.view_layer.objects.active
    ob.name = ob.data.name = name
    low = min(v.co.z for v in ob.data.vertices)
    for v in ob.data.vertices:
        v.co.z = max(v.co.z, 0.0)       # swept feet dip a hair below the floor: sand them flat
    ob.data.calc_loop_triangles()
    lo = [min(v.co[i] for v in ob.data.vertices) for i in range(3)]
    hi = [max(v.co[i] for v in ob.data.vertices) for i in range(3)]
    print(f"MODEL {name:17} tris {len(ob.data.loop_triangles):5}  x {lo[0]:.2f}..{hi[0]:.2f}  front {-lo[1]:.2f} back {-hi[1]:.2f}"
          f"  h {hi[2]:.2f}  low {low:+.3f}  mats {len(ob.data.materials)}")
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, name + ".glb"), export_format="GLB", use_selection=True, export_yup=True,
                              export_apply=True, export_texcoords=False, export_animations=False, export_materials="EXPORT")
    bpy.data.objects.remove(ob)


def main():
    want = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    os.makedirs(OUT, exist_ok=True)
    for f in MODELS:
        if want and f.__name__ not in want:
            continue
        bpy.ops.wm.read_factory_settings(use_empty=True)
        rng.seed(f.__name__)
        f()
        finish(f.__name__)


main()
