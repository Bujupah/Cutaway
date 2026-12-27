"""Cutaway: 1994 (Archivist) prop models.

    Blender -b -t 2 -P tools/blender/models_1994.py                       # export every GLB
    Blender -b -t 2 -P tools/blender/models_1994.py -- fan coffee_mug     # only those
    Blender -b -t 2 -P tools/blender/models_1994.py -- --preview DIR      # also render contact sheets into DIR

Everything is authored in game space (x right, y up, +z front) and rotated to Blender's Z-up at the very end, so the
numbers below are the numbers the game sees.
"""
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
OUT = os.path.join(ROOT, "assets", "models")

# name: (sRGB hex, roughness, metallic, emission strength, alpha)
PALETTE = {
    "beige": ("CFC6AE", 0.62, 0, 0, 1),
    "beige_dark": ("A89E85", 0.75, 0, 0, 1),
    "cream": ("E6E0CE", 0.55, 0, 0, 1),
    "slate": ("556067", 0.55, 0, 0, 1),
    "slate_dark": ("36424A", 0.7, 0, 0, 1),
    "teal": ("132025", 0.6, 0, 0, 1),
    "fabric": ("3F6A70", 0.95, 0, 0, 1),
    "mint": ("8A9495", 0.6, 0, 0, 1),
    "mint_light": ("B4C2BD", 0.55, 0, 0, 1),
    "steel": ("9AA3A8", 0.35, 0.85, 0, 1),
    "copper": ("75B8A9", 0.45, 0.25, 0, 1),
    "paper": ("F0EDE2", 0.9, 0, 0, 1),
    "paper_bar": ("A9CDBF", 0.9, 0, 0, 1),
    "amber": ("E0A046", 0.5, 0, 0, 1),
    "coral": ("CF6A50", 0.5, 0, 0, 1),
    "glass": ("0E1D20", 0.12, 0, 0, 1),
    "card": ("B98F62", 0.9, 0, 0, 1),
    "card_dark": ("8E6A47", 0.95, 0, 0, 1),
    "clay": ("B5694C", 0.8, 0, 0, 1),
    "soil": ("4A3A30", 1.0, 0, 0, 1),
    "twig": ("7C6650", 0.9, 0, 0, 1),
    "leaf": ("A9793F", 0.85, 0, 0, 1),
    "coffee": ("3A2218", 0.15, 0, 0, 1),
    "water": ("7FC0D6", 0.12, 0, 0, 1),
    "bottle": ("BFE3EC", 0.08, 0, 0, 0.38),
    "led_green": ("6CF0A0", 0.4, 0, 4, 1),
    "led_amber": ("FFB347", 0.4, 0, 4, 1),
    "led_red": ("FF6048", 0.4, 0, 3, 1),
    "lcd": ("9BD8A0", 0.4, 0, 0.8, 1),
    "tube": ("F2FBFF", 0.4, 0, 3.5, 1),
    "bed": ("FFE9B8", 0.3, 0, 0.45, 1),
}


def linear(hexs):
    c = [int(hexs[i:i + 2], 16) / 255 for i in (0, 2, 4)]
    return [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]


def material(name):
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    hexs, rough, metal, emit, alpha = PALETTE[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.use_backface_culling = True
    b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    rgba = (*linear(hexs), 1)
    b.inputs["Base Color"].default_value = rgba
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    b.inputs["Alpha"].default_value = alpha
    if emit:
        b.inputs["Emission Color"].default_value = rgba
        b.inputs["Emission Strength"].default_value = emit
    return m


# ---------------------------------------------------------------- geometry kit

def smooth_path(pts, n=4):
    """Catmull-Rom through pts."""
    p = [Vector(q) for q in pts]
    p = [p[0] * 2 - p[1]] + p + [p[-1] * 2 - p[-2]]
    out = []
    for i in range(1, len(p) - 2):
        a, b, c, d = p[i - 1:i + 3]
        for k in range(n):
            t = k / n
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t
                              + (3 * b - a - 3 * c + d) * t ** 3))
    return out + [p[-2]]


def rrect(w, h, r, z, cx=0, cy=0, n=2):
    """Rounded rectangle ring in a z plane."""
    out = []
    for sx, sy, a0 in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for k in range(n + 1):
            a = math.radians(a0 + 90 * k / n)
            out.append((cx + sx * (w / 2 - r) + r * math.cos(a), cy + sy * (h / 2 - r) + r * math.sin(a), z))
    return out


class Model:
    def __init__(self, name):
        self.name, self.bm, self.mats = name, bmesh.new(), []

    def add(self, bm, mat, at=(0, 0, 0), rot=(0, 0, 0), flat=False, recalc=True):
        if mat not in self.mats:
            self.mats.append(mat)
        idx = self.mats.index(mat)
        if recalc:
            bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.transform(Matrix.Translation(at) @ Euler([math.radians(a) for a in rot]).to_matrix().to_4x4())
        for f in bm.faces:
            f.material_index = idx
            f.smooth = not flat
        tmp = bpy.data.meshes.new("tmp")
        bm.to_mesh(tmp)
        bm.free()
        self.bm.from_mesh(tmp)
        bpy.data.meshes.remove(tmp)

    @staticmethod
    def _bevel(bm, width, seg, angle=40):
        if width <= 0:
            return
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        es = [e for e in bm.edges if e.is_manifold and e.calc_face_angle(0) > math.radians(angle)]
        bmesh.ops.bevel(bm, geom=es, offset=width, segments=seg, profile=0.5, affect="EDGES", clamp_overlap=True)

    def box(self, mat, size, at, rot=(0, 0, 0), bevel=0.03, seg=1, top=(1, 1)):
        """size (w,h,d), centre at; top scales the upper face in (x, z)."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1)
        for v in bm.verts:
            k = top if v.co.y > 0 else (1, 1)
            v.co = Vector((v.co.x * size[0] * k[0], v.co.y * size[1], v.co.z * size[2] * k[1]))
        self._bevel(bm, bevel, seg)
        self.add(bm, mat, at, rot)

    def lathe(self, mat, prof, at=(0, 0, 0), rot=(0, 0, 0), n=20, flat=False, closed=False):
        """prof [(radius, y)]: revolved around y. closed joins the last point to the first."""
        bm = bmesh.new()
        rings = [[bm.verts.new((r * math.sin(2 * math.pi * k / n), y, r * math.cos(2 * math.pi * k / n)))
                  for k in range(n)] for r, y in prof]
        pairs = list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else [])
        for a, b in pairs:
            for k in range(n):
                bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
        if not closed:
            for ring, (r, _) in ((rings[0], prof[0]), (rings[-1], prof[-1])):
                if r > 1e-6:
                    bm.faces.new(ring)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        self.add(bm, mat, at, rot, flat)

    def cyl(self, mat, r, h, at, rot=(0, 0, 0), n=16, bevel=0.02, r2=None):
        """Cylinder along y, centre at; r2 is the top radius."""
        r2 = r if r2 is None else r2
        b = min(bevel, h / 2.01)
        prof = [(r - b, -h / 2), (r, -h / 2 + b), (r2, h / 2 - b), (r2 - b, h / 2)] if b > 0 else \
            [(r, -h / 2), (r2, h / 2)]
        self.lathe(mat, prof, at, rot, n)

    def loft(self, mat, rings, at=(0, 0, 0), rot=(0, 0, 0), caps=(True, True)):
        bm = bmesh.new()
        vs = [[bm.verts.new(p) for p in ring] for ring in rings]
        for a, b in zip(vs, vs[1:]):
            for k in range(len(a)):
                j = (k + 1) % len(a)
                bm.faces.new((a[k], a[j], b[j], b[k]))
        if caps[0]:
            bm.faces.new(vs[0])
        if caps[1]:
            bm.faces.new(vs[-1])
        self.add(bm, mat, at, rot)

    def prism(self, mat, poly, depth, at=(0, 0, 0), rot=(0, 0, 0), bevel=0.02, seg=1):
        """2D polygon in xy extruded along z, centred."""
        bm = bmesh.new()
        a = [bm.verts.new((x, y, -depth / 2)) for x, y in poly]
        b = [bm.verts.new((x, y, depth / 2)) for x, y in poly]
        bm.faces.new(a)
        bm.faces.new(b)
        for k in range(len(a)):
            j = (k + 1) % len(a)
            bm.faces.new((a[k], a[j], b[j], b[k]))
        self._bevel(bm, bevel, seg)
        self.add(bm, mat, at, rot)

    def tube(self, mat, pts, r, n=6, closed=False, at=(0, 0, 0), rot=(0, 0, 0), taper=1.0):
        pts = [Vector(p) for p in pts]
        bm, rings, m = bmesh.new(), [], len(pts)
        normal = None
        for i, p in enumerate(pts):
            if closed:
                t = (pts[(i + 1) % m] - pts[i - 1]).normalized()
            else:
                t = (pts[min(i + 1, m - 1)] - pts[max(i - 1, 0)]).normalized()
            if normal is None:
                normal = t.cross(Vector((0.123, 0.95, 0.27))).normalized()
            normal = (normal - t * normal.dot(t)).normalized()
            side = t.cross(normal)
            rr = r * (1 + (taper - 1) * i / max(m - 1, 1))
            rings.append([bm.verts.new(p + rr * (normal * math.cos(2 * math.pi * k / n)
                                                 + side * math.sin(2 * math.pi * k / n))) for k in range(n)])
        for a, b in list(zip(rings, rings[1:])) + ([(rings[-1], rings[0])] if closed else []):
            for k in range(n):
                bm.faces.new((a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]))
        if not closed:
            bm.faces.new(rings[0])
            bm.faces.new(rings[-1])
        self.add(bm, mat, at, rot)

    def ring(self, mat, radius, r, at=(0, 0, 0), rot=(0, 0, 0), n=24, sides=5):
        """Torus whose axis is z."""
        self.tube(mat, [(radius * math.cos(2 * math.pi * k / n), radius * math.sin(2 * math.pi * k / n), 0)
                        for k in range(n)], r, sides, True, at, rot)

    def ball(self, mat, r, at, jitter=0.0, seed=0, sub=2, flat=False, squash=1.0):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=r)
        rnd = random.Random(seed)
        for v in bm.verts:
            v.co *= 1 + rnd.uniform(-jitter, jitter)
            v.co.y *= squash
        self.add(bm, mat, at, flat=flat)

    def ribbon(self, mats, path, width, thick):
        """Sheet of paper following (y, z) points; mats alternate per segment. Solid, so no back-face problems."""
        for i, (a, b) in enumerate(zip(path, path[1:])):
            a, b = Vector((0, *a)), Vector((0, *b))
            nrm = (b - a).normalized().cross(Vector((1, 0, 0))) * thick / 2
            x = Vector((width / 2, 0, 0))
            bm = bmesh.new()
            v = [bm.verts.new(p) for p in (a - x - nrm, a + x - nrm, a + x + nrm, a - x + nrm,
                                           b - x - nrm, b + x - nrm, b + x + nrm, b - x + nrm)]
            for q in ((0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (0, 3, 2, 1), (4, 5, 6, 7)):
                bm.faces.new([v[k] for k in q])
            self.add(bm, mats[i % len(mats)])

    def finish(self):
        self.bm.transform(Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1))))
        me = bpy.data.meshes.new(self.name)
        self.bm.to_mesh(me)
        self.bm.free()
        for m in self.mats:
            me.materials.append(material(m))
        flat = [e for p in me.polygons if not p.use_smooth for e in p.edge_keys]
        me.set_sharp_from_angle(angle=math.radians(50))
        keys = {e.key: e for e in me.edges}
        for k in flat:
            keys[k].use_edge_sharp = True
        ob = bpy.data.objects.new(self.name, me)
        bpy.context.scene.collection.objects.link(ob)
        bpy.context.view_layer.objects.active = ob
        ob.select_set(True)
        wn = ob.modifiers.new("wn", "WEIGHTED_NORMAL")
        wn.keep_sharp = True
        wn.weight = 80
        bpy.ops.object.modifier_apply(modifier="wn")
        return ob


# ---------------------------------------------------------------- the props

def crt_monitor(m):
    cy = 0.65
    # tapered shell: back tube housing -> shoulders -> bezel -> sloped lip down to the screen plane at z = 0.5
    m.loft("beige", [
        rrect(0.62, 0.52, 0.07, -0.55, 0, 0.62), rrect(0.70, 0.60, 0.09, -0.51, 0, 0.62),
        rrect(0.84, 0.74, 0.10, -0.16, 0, 0.63), rrect(1.16, 0.94, 0.09, 0.10, 0, 0.65),
        rrect(1.20, 0.97, 0.09, 0.19, 0, 0.655)])
    m.loft("beige", [
        rrect(1.20, 0.91, 0.08, 0.17, 0, 0.655), rrect(1.27, 0.97, 0.09, 0.20, 0, 0.655),
        rrect(1.30, 1.00, 0.10, 0.24, 0, 0.65), rrect(1.30, 1.00, 0.10, 0.49, 0, 0.65),
        rrect(1.27, 0.97, 0.09, 0.535, 0, 0.65), rrect(1.21, 0.91, 0.07, 0.55, 0, 0.65),
        rrect(1.02, 0.77, 0.055, 0.55, 0, cy)], caps=(True, False))
    m.loft("slate_dark", [rrect(1.02, 0.77, 0.055, 0.55, 0, cy), rrect(0.95, 0.70, 0.035, 0.5, 0, cy)],
           caps=(False, False))
    m.loft("glass", [rrect(0.95, 0.70, 0.035, 0.47, 0, cy), rrect(0.95, 0.70, 0.035, 0.5, 0, cy)])
    # chin controls
    m.box("led_green", (0.035, 0.035, 0.03), (0.52, 0.208, 0.545), bevel=0.006)
    m.box("beige_dark", (0.10, 0.045, 0.04), (0.42, 0.208, 0.545), bevel=0.01)
    for i in range(3):
        m.cyl("beige_dark", 0.024, 0.04, (-0.52 + i * 0.075, 0.208, 0.54), (90, 0, 0), n=10, bevel=0.008)
    m.box("copper", (0.13, 0.035, 0.02), (0, 0.208, 0.548), bevel=0.006)
    # vents on the housing
    for i in range(5):
        m.box("slate_dark", (0.42, 0.02, 0.028), (0, 0.988 - i * 0.0143, -0.20 - i * 0.0625), (-13, 0, 0), bevel=0)
    # tilt-swivel foot
    m.cyl("beige_dark", 0.24, 0.14, (0, 0.13, 0.05), n=20, bevel=0.02, r2=0.3)
    m.loft("beige", [rrect(0.80, 0.70, 0.12, 0), rrect(0.84, 0.74, 0.14, 0.03), rrect(0.78, 0.68, 0.12, 0.075)],
           at=(0, 0, 0.03), rot=(-90, 0, 0))
    # sticky note, slightly crooked
    m.box("amber", (0.13, 0.13, 0.012), (0.565, 1.02, 0.55), (0, 0, -9), bevel=0)


def beige_pc(m):
    m.box("beige", (0.48, 1.12, 0.90), (0, 0.62, -0.05), bevel=0.035, seg=2)
    m.box("cream", (0.50, 1.15, 0.12), (0, 0.625, 0.41), bevel=0.035, seg=2)
    for x in (-0.17, 0.17):
        for z in (-0.36, 0.33):
            m.box("slate_dark", (0.10, 0.07, 0.14), (x, 0.035, z), bevel=0.015)
    # CD-ROM tray, blank bay, floppy drive
    m.box("beige_dark", (0.42, 0.145, 0.03), (0, 1.075, 0.465), bevel=0.01)
    m.box("beige", (0.38, 0.055, 0.03), (0, 1.095, 0.478), bevel=0.01)
    m.box("led_amber", (0.03, 0.018, 0.02), (-0.15, 1.035, 0.476), bevel=0)
    m.box("slate", (0.05, 0.022, 0.03), (0.15, 1.035, 0.478), bevel=0.005)
    m.box("beige", (0.42, 0.135, 0.03), (0, 0.915, 0.465), bevel=0.012)
    m.box("beige_dark", (0.36, 0.17, 0.03), (0, 0.745, 0.465), bevel=0.012)
    m.box("teal", (0.31, 0.034, 0.02), (0, 0.775, 0.474), bevel=0)
    m.box("teal", (0.10, 0.075, 0.02), (0, 0.775, 0.473), bevel=0.01)
    m.box("coral", (0.06, 0.032, 0.035), (0.115, 0.70, 0.482), bevel=0.006)
    m.box("led_green", (0.03, 0.018, 0.02), (-0.125, 0.70, 0.476), bevel=0)
    # MHz display, power, turbo
    m.box("glass", (0.17, 0.09, 0.02), (-0.115, 0.575, 0.472), bevel=0.008)
    for x in (-0.15, -0.085):       # "66"
        for dx, dy, w, h in ((0, .026, .032, .008), (0, 0, .032, .008), (0, -.026, .032, .008),
                             (-.013, .013, .008, .03), (-.013, -.013, .008, .03), (.013, -.013, .008, .03)):
            m.box("led_amber", (w, h, 0.006), (x + dx, 0.575 + dy, 0.484), bevel=0)
    m.box("copper", (0.09, 0.09, 0.04), (0.145, 0.575, 0.480), bevel=0.015)
    m.box("beige_dark", (0.05, 0.035, 0.03), (0.045, 0.575, 0.478), bevel=0.008)
    for i in range(6):
        m.box("slate_dark", (0.34, 0.022, 0.016), (0, 0.20 + i * 0.05, 0.4665), bevel=0)
    # side: cover seam + stickers
    m.box("beige_dark", (0.49, 0.90, 0.012), (0, 0.62, 0.30), bevel=0)
    m.box("copper", (0.01, 0.12, 0.17), (0.2415, 0.92, -0.30), bevel=0)
    m.box("paper", (0.012, 0.04, 0.12), (0.2425, 0.93, -0.30), bevel=0)


def office_desk(m):
    m.box("mint_light", (2.6, 0.10, 1.2), (0, 0.95, 0), bevel=0.03, seg=2)
    m.box("slate", (2.5, 0.05, 1.1), (0, 0.885, 0), bevel=0.01)
    # drawer pedestal
    m.box("beige", (0.74, 0.80, 1.02), (-0.83, 0.47, -0.02), bevel=0.03, seg=2)
    m.box("slate_dark", (0.66, 0.08, 0.94), (-0.83, 0.04, -0.02), bevel=0)
    for y, h in ((0.755, 0.17), (0.555, 0.19), (0.27, 0.34)):
        m.box("cream", (0.66, h, 0.06), (-0.83, y, 0.51), bevel=0.02, seg=2)
        m.box("steel", (0.28, 0.035, 0.05), (-0.83, y + h * 0.18, 0.56), bevel=0.012)
    m.cyl("copper", 0.025, 0.03, (-0.57, 0.79, 0.545), (90, 0, 0), n=10, bevel=0.006)
    # right leg frame + modesty panel
    for z in (-0.44, 0.44):
        m.box("slate", (0.11, 0.84, 0.11), (1.14, 0.45, z), bevel=0.025)
    m.box("slate", (0.13, 0.09, 1.10), (1.14, 0.06, 0), bevel=0.03)
    m.box("mint", (1.62, 0.52, 0.05), (0.34, 0.60, -0.42), bevel=0.015)
    # keyboard-tray lip, cable grommet with a stray lead
    m.box("slate_dark", (0.95, 0.035, 0.30), (0.35, 0.845, 0.36), bevel=0.01)
    m.cyl("slate_dark", 0.075, 0.02, (0.95, 0.997, -0.42), n=14, bevel=0.006)
    m.tube("teal", smooth_path([(0.95, 0.86, -0.42), (0.93, 0.6, -0.35), (0.98, 0.3, -0.28), (0.85, 0.045, -0.2),
                                (0.55, 0.03, -0.25)]), 0.022)


def office_chair(m):
    for i in range(5):
        a = math.radians(90 + 72 * i)
        c, s = math.cos(a), math.sin(a)
        m.box("slate_dark", (0.42, 0.07, 0.10), (0.21 * c, 0.155, 0.21 * s), (0, -math.degrees(a), 0), bevel=0.02)
        m.cyl("teal", 0.065, 0.09, (0.41 * c, 0.065, 0.41 * s), (0, -math.degrees(a) + 35, 90), n=12, bevel=0.018)
        m.cyl("steel", 0.02, 0.08, (0.41 * c, 0.14, 0.41 * s), n=8, bevel=0)
    m.cyl("slate_dark", 0.10, 0.12, (0, 0.18, 0), bevel=0.02)
    m.cyl("steel", 0.045, 0.32, (0, 0.38, 0), n=12, bevel=0)
    m.cyl("slate_dark", 0.075, 0.14, (0, 0.32, 0), n=12, bevel=0.015)
    m.box("slate_dark", (0.44, 0.07, 0.40), (0, 0.56, 0), bevel=0.02)
    m.tube("steel", [(0.2, 0.56, 0.08), (0.42, 0.54, 0.08)], 0.016)
    m.ball("coral", 0.035, (0.42, 0.54, 0.08), sub=1)
    m.box("fabric", (0.78, 0.17, 0.74), (0, 0.67, 0.03), bevel=0.075, seg=3)
    # back
    m.tube("slate_dark", smooth_path([(0, 0.57, -0.15), (0, 0.60, -0.42), (0, 0.80, -0.47), (0, 1.15, -0.47)]), 0.045)
    m.box("slate_dark", (0.62, 0.66, 0.06), (0, 1.32, -0.44), (-7, 0, 0), bevel=0.025)
    m.box("fabric", (0.74, 0.80, 0.15), (0, 1.295, -0.355), (-7, 0, 0), bevel=0.07, seg=3, top=(0.86, 1))
    m.box("copper", (0.22, 0.05, 0.02), (0, 1.52, -0.304), (-7, 0, 0), bevel=0.008)
    # arms
    for s in (-1, 1):
        m.tube("slate_dark", smooth_path([(s * 0.2, 0.57, -0.05), (s * 0.43, 0.60, -0.05), (s * 0.445, 0.80, -0.03),
                                          (s * 0.445, 0.94, 0)], 3), 0.032)
        m.box("teal", (0.11, 0.07, 0.42), (s * 0.445, 0.96, 0.03), bevel=0.028, seg=2)


def filing_cabinet(m):
    # carcass built from panels so the ajar drawer has a real dark hole behind it
    m.box("mint", (0.06, 1.80, 0.76), (-0.415, 0.955, -0.02), bevel=0)
    m.box("mint", (0.06, 1.80, 0.76), (0.415, 0.955, -0.02), bevel=0)
    m.box("mint", (0.90, 0.07, 0.78), (0, 1.865, -0.01), bevel=0.025, seg=2)
    m.box("mint", (0.90, 0.07, 0.78), (0, 0.095, -0.02), bevel=0.015)
    m.box("teal", (0.82, 1.75, 0.05), (0, 0.98, -0.37), bevel=0)
    m.box("slate_dark", (0.80, 0.07, 0.68), (0, 0.035, -0.02), bevel=0)
    for i in range(4):
        y = 0.35 + i * 0.43
        dz = 0.34 if i == 2 else 0.0
        m.box("teal", (0.80, 0.03, 0.70), (0, y - 0.213, -0.03), bevel=0)
        m.box("mint_light", (0.77, 0.395, 0.06), (0, y, 0.37 + dz), bevel=0.022, seg=2)
        m.box("steel", (0.30, 0.045, 0.055), (0, y - 0.045, 0.415 + dz), bevel=0.014)
        m.box("steel", (0.24, 0.11, 0.02), (0, y + 0.09, 0.403 + dz), bevel=0.006)
        m.box("paper", (0.20, 0.07, 0.02), (0, y + 0.09, 0.407 + dz), bevel=0)
        m.box(("copper", "amber", "coral", "copper")[i], (0.05, 0.07, 0.022), (-0.075, y + 0.09, 0.407 + dz), bevel=0)
        if dz:
            for s in (-1, 1):
                m.box("slate", (0.025, 0.24, 0.68), (s * 0.36, y - 0.06, 0.02 + dz - 0.03), bevel=0)
            m.box("slate", (0.72, 0.025, 0.66), (0, y - 0.17, dz), bevel=0)
            for k, c in enumerate(("card", "paper", "card", "copper", "card", "coral", "card")):
                m.box(c, (0.62, 0.30 + 0.02 * (k % 3), 0.026), (0, y - 0.01, 0.30 + dz - k * 0.052), (-7 + k, 0, 0),
                      bevel=0.006)
                m.box(c, (0.15, 0.05, 0.02), (-0.2 + 0.13 * (k % 4), y + 0.155, 0.285 + dz - k * 0.052),
                      (-7 + k, 0, 0), bevel=0)
    m.cyl("copper", 0.028, 0.03, (0.33, 1.80, 0.395), (90, 0, 0), n=10, bevel=0.006)


def server_rack(m):
    for x in (-0.55, 0.55):
        for z in (-0.40, 0.40):
            m.box("slate_dark", (0.09, 2.96, 0.09), (x * 0.99, 1.64, z * 0.99), bevel=0.012)
        m.box("slate", (0.04, 2.86, 0.72), (x, 1.64, 0), bevel=0)
        for z in (-0.33, 0.33):
            m.cyl("teal", 0.06, 0.07, (x * 0.85, 0.06, z), (0, 0, 90), n=10, bevel=0.012)
    m.box("slate_dark", (1.20, 0.13, 0.90), (0, 3.135, 0), bevel=0.035, seg=2)
    m.box("slate_dark", (1.20, 0.13, 0.90), (0, 0.17, 0), bevel=0.035, seg=2)
    m.box("teal", (1.06, 2.90, 0.06), (0, 1.64, -0.38), bevel=0)
    m.box("copper", (0.34, 0.06, 0.02), (0, 3.135, 0.445), bevel=0.008)
    rnd = random.Random(94)

    def unit(y, h, mat, z=0.34):
        m.box(mat, (0.98, h, 0.66), (0, y, z - 0.33), bevel=0.018)
        for s in (-1, 1):
            m.box("steel", (0.03, h * 0.55, 0.04), (s * 0.45, y, z + 0.01), bevel=0)

    def leds(y, x0, n, step=0.05, z=0.34):
        for k in range(n):
            m.box(rnd.choice(("led_green", "led_green", "led_green", "led_amber")), (0.028, 0.028, 0.02),
                  (x0 + k * step, y, z), bevel=0)

    # fan tray
    unit(2.88, 0.26, "slate")
    for x in (-0.24, 0.24):
        m.cyl("teal", 0.105, 0.03, (x, 2.88, 0.342), (90, 0, 0), n=16, bevel=0.005)
        m.ring("steel", 0.105, 0.012, (x, 2.88, 0.36), n=14, sides=3)
        for a in (0, 60, 120):
            m.box("steel", (0.2, 0.014, 0.01), (x, 2.88, 0.36), (0, 0, a), bevel=0)
    # two disk servers
    for y in (2.62, 2.41):
        unit(y, 0.18, "beige")
        for k in range(5):
            m.box("beige_dark", (0.095, 0.12, 0.03), (-0.34 + k * 0.108, y, 0.345), bevel=0)
        leds(y + 0.03, 0.25, 3)
        m.box("teal", (0.13, 0.025, 0.02), (0.30, y - 0.035, 0.34), bevel=0)
    # patch panels
    for y in (2.13, 1.73):
        unit(y, 0.17, "slate")
        for k in range(9):
            m.box("teal", (0.056, 0.056, 0.02), (-0.35 + k * 0.0875, y - 0.01, 0.337), bevel=0)
            m.box("led_green" if k % 4 else "led_amber", (0.022, 0.016, 0.02), (-0.35 + k * 0.0875, y + 0.05, 0.337),
                  bevel=0)
    # patch cables loop between the panels
    cols = ("amber", "copper", "coral", "mint_light", "amber", "copper")
    for k, (a, b) in enumerate(((0, 1), (2, 0), (3, 5), (5, 4), (7, 8), (8, 6))):
        xa, xb = -0.35 + a * 0.0875, -0.35 + b * 0.0875
        o = 0.44 + 0.012 * k
        m.tube(cols[k], smooth_path([(xa, 2.12, 0.33), (xa, 2.10, o), ((xa + xb) / 2, 1.90, o + 0.02), (xb, 1.76, o),
                                     (xb, 1.72, 0.33)], 2), 0.022, n=4)
    # tape library
    unit(1.38, 0.42, "beige")
    m.box("glass", (0.52, 0.28, 0.03), (-0.14, 1.38, 0.345), bevel=0.012)
    for x in (-0.27, -0.01):
        m.ring("steel", 0.085, 0.022, (x, 1.39, 0.365), n=14, sides=4)
        m.cyl("copper", 0.03, 0.02, (x, 1.39, 0.365), (90, 0, 0), n=8, bevel=0)
    m.box("lcd", (0.19, 0.08, 0.02), (0.29, 1.48, 0.342), bevel=0)
    for k in range(3):
        m.box(("coral", "amber", "copper")[k], (0.045, 0.045, 0.03), (0.225 + k * 0.065, 1.36, 0.345), bevel=0.008)
    leds(1.27, 0.225, 3, 0.065)
    # vented blank, UPS
    unit(1.04, 0.18, "slate")
    for k in range(3):
        m.box("teal", (0.72, 0.02, 0.02), (0, 1.00 + k * 0.045, 0.337), bevel=0)
    unit(0.84, 0.16, "beige")
    leds(0.84, -0.34, 9, 0.055)
    unit(0.51, 0.44, "slate_dark")
    m.box("led_red", (0.07, 0.07, 0.03), (0.33, 0.60, 0.345), bevel=0.012)
    for k in range(4):
        m.box("teal", (0.5, 0.028, 0.02), (-0.13, 0.40 + k * 0.065, 0.337), bevel=0)
    # fat trunk cable escaping down the side to the floor
    m.tube("amber", smooth_path([(0.43, 2.12, 0.34), (0.47, 2.0, 0.44), (0.475, 1.3, 0.425), (0.47, 0.5, 0.425),
                                 (0.42, 0.10, 0.43), (0.25, 0.025, 0.42), (0.05, 0.025, 0.36)], 2), 0.025, n=5)


def dot_matrix_printer(m):
    # body occupies z -0.40..0.22, the paper falls in front of it
    side = [(-0.40, 0.03), (0.20, 0.03), (0.22, 0.07), (0.22, 0.20), (0.10, 0.34), (-0.12, 0.38), (-0.40, 0.36)]
    m.prism("beige", side, 1.06, rot=(0, -90, 0), bevel=0.03, seg=2)
    for s in (-1, 1):
        m.prism("cream", [(z * 1.0, y) for z, y in side], 0.10, (s * 0.53, 0.005, 0), (0, -90, 0), bevel=0.02)
        m.cyl("slate_dark", 0.075, 0.05 if s > 0 else 0.03, (s * 0.583 - (0 if s > 0 else 0.0), 0.25, -0.18),
              (0, 0, 90), n=14, bevel=0.01)
    for x in (-0.45, 0.45):
        for z in (-0.33, 0.13):
            m.box("teal", (0.12, 0.05, 0.10), (x, 0.025, z), bevel=0)
    # platen slot, tinted lid, tractor wheels
    m.box("teal", (0.92, 0.03, 0.12), (0, 0.376, -0.19), (0, 0, 0), bevel=0.008)
    m.cyl("slate_dark", 0.045, 0.94, (0, 0.375, -0.14), (0, 0, 90), n=12, bevel=0.01)
    # control strip on the right of the sloped front
    m.box("slate", (0.20, 0.012, 0.13), (0.375, 0.272, 0.166), (49, 0, 0), bevel=0.004)
    for k, c in enumerate(("led_green", "led_amber", "coral")):
        m.box(c, (0.036, 0.022, 0.036), (0.32 + k * 0.055, 0.278, 0.170), (49, 0, 0), bevel=0.004)
    # fan-fold: out of the slot, over the front, zigzagging into a pile
    path = [(0.36, -0.20), (0.44, -0.195), (0.480, -0.17), (0.493, -0.13), (0.488, -0.08), (0.465, -0.02),
            (0.435, 0.04), (0.40, 0.10), (0.36, 0.155), (0.315, 0.20), (0.265, 0.235), (0.215, 0.26), (0.165, 0.28),
            (0.12, 0.30)]
    m.ribbon(["paper", "paper_bar"], path, 0.70, 0.012)
    zig = [(0.12, 0.30), (0.095, 0.385), (0.080, 0.245), (0.062, 0.395), (0.046, 0.24), (0.030, 0.40), (0.012, 0.24)]
    m.ribbon(["paper", "paper_bar"], zig, 0.70, 0.012)
    for s in (-1, 1):       # sprocket holes
        for (y0, z0), (y1, z1) in zip(path[3:], path[4:]):
            y, z = (y0 + y1) / 2, (z0 + z1) / 2
            ang = math.degrees(math.atan2(-(y1 - y0), z1 - z0))
            m.box("slate", (0.022, 0.016, 0.022), (s * 0.325, y, z), (ang, 0, 0), bevel=0)


def water_cooler(m):
    m.box("cream", (0.62, 1.06, 0.58), (0, 0.57, -0.02), bevel=0.05, seg=2)
    m.box("slate_dark", (0.56, 0.08, 0.52), (0, 0.04, -0.02), bevel=0.01)
    m.box("mint", (0.50, 0.40, 0.03), (0, 0.30, 0.268), bevel=0.012)
    m.box("steel", (0.12, 0.03, 0.03), (0.0, 0.45, 0.29), bevel=0.008)
    # tap alcove
    m.box("slate", (0.48, 0.36, 0.03), (0, 0.80, 0.264), bevel=0.012)
    m.box("slate_dark", (0.46, 0.045, 0.16), (0, 0.61, 0.325), bevel=0.014)
    for k in range(4):
        m.box("steel", (0.40, 0.012, 0.016), (0, 0.636, 0.275 + k * 0.032), bevel=0)
    for x, c in ((-0.12, "water"), (0.12, "coral")):
        m.box("cream", (0.075, 0.075, 0.12), (x, 0.86, 0.32), bevel=0.018)
        m.cyl("cream", 0.024, 0.08, (x, 0.80, 0.355), n=10, bevel=0.005)
        m.box(c, (0.10, 0.035, 0.09), (x, 0.915, 0.35), (12, 0, 0), bevel=0.012)
    m.box("led_red", (0.022, 0.022, 0.012), (0.12, 0.955, 0.283), bevel=0)
    # paper cup, half full
    m.lathe("paper", [(0.036, 0), (0.05, 0.10), (0.044, 0.10), (0.036, 0.075)], (-0.12, 0.642, 0.345), n=12)
    # collar + bottle
    m.cyl("mint", 0.24, 0.07, (0, 1.115, -0.02), n=20, bevel=0.02, r2=0.17)
    m.lathe("bottle", [(0.09, 1.13), (0.11, 1.18), (0.24, 1.27), (0.265, 1.31), (0.265, 1.42), (0.25, 1.445),
                       (0.265, 1.47), (0.265, 1.60), (0.25, 1.625), (0.265, 1.65), (0.265, 1.82), (0.24, 1.88),
                       (0.18, 1.90)], (0, 0, -0.02), n=22)
    m.lathe("water", [(0.08, 1.14), (0.10, 1.19), (0.225, 1.28), (0.245, 1.32), (0.245, 1.66)], (0, 0, -0.02), n=22)
    for r, at in ((0.03, (0.12, 1.70, 0.08)), (0.02, (0.05, 1.73, 0.13)), (0.024, (0.15, 1.75, 0.02))):
        m.ball("paper", r, at, sub=1)
    # cup dispenser on the side
    m.cyl("mint", 0.06, 0.34, (0.365, 0.86, 0.02), n=12, bevel=0.012)
    m.cyl("paper", 0.036, 0.10, (0.365, 0.66, 0.02), n=12, bevel=0.0, r2=0.05)


def ceiling_light(m):
    # origin at the ceiling, everything hangs below
    for x in (-0.55, 0.55):
        m.cyl("steel", 0.022, 0.16, (x, -0.09, 0), n=8, bevel=0)
        m.cyl("slate", 0.075, 0.035, (x, -0.0175, 0), n=14, bevel=0.01)
    m.box("mint_light", (1.72, 0.10, 0.24), (0, -0.20, 0), bevel=0.025, seg=2)
    # folded reflector
    prof = [(-0.12, -0.17), (0.12, -0.17), (0.30, -0.33), (0.30, -0.365), (0.275, -0.365), (0.10, -0.215),
            (-0.10, -0.215), (-0.275, -0.365), (-0.30, -0.365), (-0.30, -0.33)]
    m.prism("cream", prof, 1.72, rot=(0, 90, 0), bevel=0.006)
    for s in (-1, 1):
        m.prism("slate", [(-0.13, -0.15), (0.13, -0.15), (0.31, -0.32), (0.31, -0.38), (-0.31, -0.38), (-0.31, -0.32)],
                0.05, (s * 0.875, 0, 0), (0, 90, 0), bevel=0.012)
    for z in (-0.13, 0.13):
        m.cyl("tube", 0.045, 1.54, (0, -0.325, z), (0, 0, 90), n=12, bevel=0.0)
        for s in (-1, 1):
            m.cyl("steel", 0.05, 0.08, (s * 0.80, -0.325, z), (0, 0, 90), n=12, bevel=0.01)
    for x in (-0.4, 0, 0.4):
        m.box("mint", (0.02, 0.05, 0.54), (x, -0.375, 0), bevel=0.005)
    m.tube("steel", [(0.72, -0.36, 0.22), (0.72, -0.58, 0.22)], 0.007, n=4)
    m.ball("coral", 0.028, (0.72, -0.59, 0.22), sub=1)


def floppy_box(m):
    # open tray
    m.box("slate", (0.50, 0.035, 0.40), (0, 0.0175, 0), bevel=0.01)
    m.box("slate", (0.50, 0.17, 0.03), (0, 0.10, 0.185), bevel=0.01)
    m.box("slate", (0.50, 0.24, 0.03), (0, 0.13, -0.185), bevel=0.01)
    for s in (-1, 1):
        m.prism("slate", [(-0.17, 0.02), (0.17, 0.02), (0.17, 0.18), (-0.17, 0.24)], 0.03, (s * 0.233, 0, 0), (0, -90, 0),
                bevel=0)
    m.box("paper", (0.24, 0.07, 0.012), (0, 0.10, 0.202), bevel=0)
    m.box("copper", (0.24, 0.018, 0.016), (0, 0.125, 0.202), bevel=0)
    # smoky lid thrown back
    m.box("mint", (0.50, 0.30, 0.03), (0, 0.36, -0.265), (-24, 0, 0), bevel=0.012)
    m.box("mint", (0.50, 0.03, 0.11), (0, 0.475, -0.265), (-24, 0, 0), bevel=0.01)
    # disks: body, shutter, label
    for k, c in enumerate(("teal", "coral", "teal", "copper", "beige", "amber", "teal")):
        z = 0.125 - k * 0.045
        y = 0.225 + (0.055 if k == 1 else 0.012 * (k % 3))
        r = -10
        m.box(c, (0.40, 0.36, 0.022), (0, y, z), (r, 0, 0), bevel=0.008)
        off = Euler((math.radians(r), 0, 0)).to_matrix()
        p = Vector((0, y, z)) + off @ Vector((0.02, 0.125, 0))
        m.box("steel", (0.17, 0.115, 0.028), p, (r, 0, 0), bevel=0.004)
        if k < 2:
            p = Vector((0, y, z)) + off @ Vector((0.055, 0.125, 0.012))
            m.box("teal", (0.04, 0.085, 0.008), p, (r, 0, 0), bevel=0)
            p = Vector((0, y, z)) + off @ Vector((0, -0.05, 0.011))
            m.box("paper", (0.30, 0.18, 0.006), p, (r, 0, 0), bevel=0)


def coffee_mug(m):
    R = 0.115
    m.lathe("cream", [(0, 0), (R - 0.02, 0), (R - 0.004, 0.012), (R, 0.03), (R, 0.285), (R - 0.006, 0.298),
                      (R - 0.016, 0.30), (R - 0.022, 0.29), (R - 0.022, 0.235), (0, 0.235)], n=28)
    m.cyl("coffee", R - 0.021, 0.02, (0, 0.243, 0), n=28, bevel=0)
    m.lathe("copper", [(R - 0.002, 0.045), (R + 0.003, 0.05), (R + 0.003, 0.085), (R - 0.002, 0.09)], n=28, closed=True)
    m.tube("cream", smooth_path([(R - 0.01, 0.235, 0), (R + 0.055, 0.24, 0), (R + 0.085, 0.175, 0), (R + 0.06, 0.10, 0),
                                 (R - 0.01, 0.10, 0)], 4), 0.02, n=8)

    # pixel smile wrapped around the front
    def px(x, y, mat="slate_dark", w=0.021):
        a = x / R
        m.box(mat, (w, w, 0.008), (R * math.sin(a), y, R * math.cos(a)), (0, math.degrees(a), 0), bevel=0)
    for x in (-0.04, 0.04):
        px(x, 0.215)
        px(x, 0.194)
    for x, y in ((-0.06, 0.155), (-0.04, 0.135), (-0.02, 0.122), (0, 0.122), (0.02, 0.122), (0.04, 0.135),
                 (0.06, 0.155)):
        px(x, y)
    # a drip that got away
    a = math.radians(57)
    m.box("coffee", (0.018, 0.075, 0.008), (R * math.sin(a), 0.258, R * math.cos(a)), (0, 57, 0), bevel=0.003)
    m.ball("coffee", 0.012, (R * math.sin(a), 0.219, R * math.cos(a)), sub=1)


def dead_plant(m):
    m.lathe("clay", [(0, 0.03), (0.17, 0.03), (0.185, 0.045), (0.235, 0.30), (0.27, 0.30), (0.28, 0.315), (0.285, 0.385),
                     (0.27, 0.40), (0.235, 0.40), (0.225, 0.385), (0.22, 0.34), (0, 0.34)], n=18)
    m.lathe("clay", [(0, 0), (0.24, 0), (0.27, 0.045), (0.25, 0.05), (0.22, 0.03), (0, 0.03)], n=18)
    m.ball("soil", 0.215, (0, 0.335, 0), 0.06, 3, squash=0.22)
    rnd = random.Random(7)
    stems = [
        [(0, 0.34, 0), (0.02, 0.62, 0.0), (-0.03, 0.88, 0.02), (0.05, 1.05, 0.06), (0.19, 1.05, 0.14), (0.27, 0.92, 0.19)],
        [(0.02, 0.36, 0.03), (0.10, 0.60, 0.05), (0.24, 0.76, 0.08), (0.37, 0.72, 0.13), (0.42, 0.57, 0.16)],
        [(-0.03, 0.36, 0.02), (-0.12, 0.62, 0.05), (-0.25, 0.86, 0.08), (-0.38, 0.85, 0.12), (-0.44, 0.70, 0.15)],
        [(-0.01, 0.55, 0), (-0.09, 0.78, -0.08), (-0.18, 0.96, -0.16), (-0.30, 0.95, -0.2)],
        [(0.0, 0.36, 0.05), (0.0, 0.52, 0.16), (0.03, 0.58, 0.29), (0.04, 0.46, 0.38)],
    ]

    def leaf(at, rot, s=1.0, mat="leaf", up=False):
        bm = bmesh.new()
        pts = [(0, 0, 0), (0.055, -0.07, 0.022), (0, -0.20, -0.02), (-0.055, -0.07, 0.022), (0, -0.075, -0.012)]
        f = [bm.verts.new(Vector(p) * s) for p in pts]
        b = [bm.verts.new((Vector(p) + Vector((0, 0, -0.012))) * s) for p in pts]
        for q in ((0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)):
            bm.faces.new([f[i] for i in q])
            bm.faces.new([b[i] for i in reversed(q)])
        for i in range(4):
            j = (i + 1) % 4
            bm.faces.new((f[i], f[j], b[j], b[i]))
        if up:      # lying on the floor: rest the lowest corner on y = 0
            mr = Euler([math.radians(q) for q in rot]).to_matrix()
            at = (at[0], 0.002 - min((mr @ v.co).y for v in bm.verts), at[2])
        m.add(bm, mat, at, rot, flat=True)
    for i, s in enumerate(stems):
        path = smooth_path(s, 4)
        m.tube("twig", path, 0.026 if i < 1 else 0.02, n=6, taper=0.35)
        leaf(path[-1], (rnd.uniform(-10, 25), rnd.uniform(-50, 50), rnd.uniform(-15, 15)), 1.25)
        leaf(path[len(path) * 3 // 5], (15, rnd.uniform(-90, 90), rnd.uniform(-25, 25)), 0.95,
             "card_dark" if i % 2 else "leaf")
    for a, b in (((-0.02, 0.80, 0.02), (0.13, 0.93, -0.06)), ((0.24, 0.75, 0.08), (0.33, 0.88, 0.02))):
        m.tube("twig", [a, b], 0.012, n=5, taper=0.5)
    # fallen leaves
    leaf((0.40, 0.035, 0.17), (90, 0, 50), 1.1, up=True)
    leaf((-0.20, 0.03, 0.38), (90, 0, -40), 1.0, "card_dark", up=True)
    leaf((0.08, 0.375, 0.10), (90, 0, 20), 0.8)
    # hopeful care tag
    m.box("paper", (0.11, 0.09, 0.012), (-0.10, 0.52, 0.15), (-8, -10, 6), bevel=0.004)
    m.box("coral", (0.07, 0.018, 0.014), (-0.10, 0.53, 0.152), (-8, -10, 6), bevel=0)
    m.box("cream", (0.02, 0.16, 0.012), (-0.105, 0.42, 0.14), (-8, -10, 6), bevel=0)


def cardboard_box(m):
    w, h, d, t = 0.78, 0.62, 0.66, 0.03
    m.box("card", (w - 2 * t, t, d - 2 * t), (0, t / 2, 0), bevel=0)
    for s in (-1, 1):
        m.box("card", (w, h, t), (0, h / 2, s * (d - t) / 2), bevel=0)
        m.box("card", (t, h, d - 2 * t), (s * (w - t) / 2, h / 2, 0), bevel=0)
    m.box("card_dark", (w - 2 * t, 0.02, d - 2 * t), (0, 0.42, 0), bevel=0)

    # flaps, hinged on the rim: (angle from vertical)
    def flap(axis, s, ang, L):
        a = math.radians(ang)
        out, up = math.sin(a) * L / 2, math.cos(a) * L / 2
        if axis == "z":
            m.box("card", (w - 0.02, L, 0.024), (0, h + up - 0.005, s * (d / 2 - t / 2) + s * out), (s * ang, 0, 0),
                  bevel=0.008)
        else:
            m.box("card", (0.024, L, d - 0.02), (s * (w / 2 - t / 2) + s * out, h + up - 0.005, 0), (0, 0, -s * ang),
                  bevel=0.008)
    flap("z", 1, 128, 0.26)
    flap("z", -1, 22, 0.28)
    flap("x", 1, 62, 0.26)
    flap("x", -1, 48, 0.26)
    # tape, label, "this way up" arrows
    m.box("beige", (0.11, 0.30, 0.012), (0, 0.15, d / 2), bevel=0)
    m.box("paper", (0.24, 0.15, 0.012), (-0.22, 0.26, d / 2), (0, 0, 3), bevel=0)
    m.box("coral", (0.20, 0.03, 0.016), (-0.22, 0.30, d / 2), (0, 0, 3), bevel=0)
    m.box("slate", (0.14, 0.016, 0.016), (-0.24, 0.255, d / 2), (0, 0, 3), bevel=0)
    arrow = [(-0.022, -0.08), (0.022, -0.08), (0.022, 0.01), (0.06, 0.01), (0, 0.08), (-0.06, 0.01), (-0.022, 0.01)]
    for x in (0.18, 0.30):
        m.prism("card_dark", [(p * 0.8, q) for p, q in arrow], 0.012, (x, 0.22, d / 2), bevel=0)
    for z in (-0.08, 0.08):
        m.prism("card_dark", arrow, 0.012, (w / 2, 0.28, z), (0, 90, 0), bevel=0)
    # office leavings
    m.cyl("paper", 0.055, 0.62, (-0.18, 0.60, -0.14), (-6, 0, 12), n=14, bevel=0.006)
    m.cyl("teal", 0.040, 0.63, (-0.18, 0.60, -0.14), (-6, 0, 12), n=12, bevel=0)
    m.cyl("coral", 0.059, 0.03, (-0.195, 0.67, -0.147), (-6, 0, 12), n=14, bevel=0)
    m.box("copper", (0.36, 0.34, 0.05), (0.12, 0.56, -0.18), (-8, 0, -5), bevel=0.012)
    m.box("amber", (0.32, 0.34, 0.035), (0.15, 0.52, -0.10), (-8, 0, 6), bevel=0.008)
    m.ball("paper", 0.10, (0.13, 0.50, 0.10), 0.13, 5, flat=True)
    m.box("slate", (0.22, 0.14, 0.10), (-0.16, 0.49, 0.12), (0, 25, 8), bevel=0.025)


def brick_phone(m):
    # charging cradle
    m.box("slate", (0.44, 0.09, 0.40), (0, 0.045, 0), bevel=0.028, seg=2)
    m.box("slate", (0.36, 0.20, 0.09), (0, 0.16, -0.115), (-9, 0, 0), bevel=0.025, seg=2)
    for s in (-1, 1):
        m.box("slate", (0.05, 0.13, 0.19), (s * 0.148, 0.13, -0.01), (-9, 0, 0), bevel=0.018)
    m.box("led_green", (0.035, 0.02, 0.02), (0.15, 0.091, 0.15), bevel=0)
    m.box("copper", (0.10, 0.012, 0.03), (-0.12, 0.092, 0.15), bevel=0.003)
    m.tube("teal", smooth_path([(-0.1, 0.04, -0.18), (-0.14, 0.03, -0.25), (-0.24, 0.02, -0.26), (-0.32, 0.02, -0.2)], 3),
           0.014, n=5)
    # handset, leaning back 9 degrees; local frame origin = its bottom centre
    R = Euler((math.radians(-9), 0, 0)).to_matrix()
    o = Vector((0, 0.085, 0.0))

    def part(mat, size, p, bevel=0.0, seg=1, **kw):
        m.box(mat, size, o + R @ Vector(p), (-9, 0, 0), bevel=bevel, seg=seg, **kw)
    part("cream", (0.235, 0.46, 0.15), (0, 0.23, 0), 0.03, 2)
    part("beige_dark", (0.24, 0.20, 0.10), (0, 0.13, -0.035), 0.02)
    part("slate_dark", (0.19, 0.075, 0.02), (0, 0.405, 0.073), 0.008)
    for k in range(3):
        part("cream", (0.11, 0.009, 0.01), (0, 0.387 + 0.018 * k, 0.082))
    part("teal", (0.19, 0.082, 0.02), (0, 0.315, 0.073), 0.008)
    part("lcd", (0.155, 0.05, 0.01), (0, 0.315, 0.082))
    for k in range(4):
        part("teal", (0.02, 0.022 + 0.0 * k, 0.006), (-0.055 + k * 0.03, 0.315, 0.086))
    for r in range(4):
        for c in range(3):
            mat = "slate" if r < 3 else ("copper", "slate", "coral")[c]
            part(mat, (0.05, 0.036, 0.025), (-0.062 + c * 0.062, 0.235 - r * 0.052, 0.076), 0.008)
    m.cyl("slate_dark", 0.034, 0.05, o + R @ Vector((0.07, 0.475, -0.02)), (-9, 0, 0), n=10, bevel=0.008)
    m.cyl("teal", 0.024, 0.15, o + R @ Vector((0.07, 0.553, -0.02)), (-9, 0, 0), n=10, bevel=0.012, r2=0.018)


def overhead_projector(m):
    # AV trolley
    for x in (-0.40, 0.40):
        for z in (-0.36, 0.36):
            m.box("slate", (0.06, 0.48, 0.06), (x, 0.34, z), bevel=0.014)
            m.cyl("teal", 0.055, 0.05, (x, 0.055, z), (0, 0, 90), n=12, bevel=0.012)
    m.box("slate", (0.94, 0.05, 0.86), (0, 0.56, 0), bevel=0.015)
    m.box("slate", (0.90, 0.04, 0.82), (0, 0.20, 0), bevel=0.012)
    m.box("copper", (0.34, 0.07, 0.42), (-0.20, 0.255, 0.05), (0, 12, 0), bevel=0.01)
    m.box("paper", (0.32, 0.05, 0.40), (-0.19, 0.315, 0.05), (0, 4, 0), bevel=0.006)
    m.box("coral", (0.33, 0.035, 0.41), (-0.20, 0.357, 0.05), (0, -9, 0), bevel=0.008)
    # lamp house; glass bed surface at y = 0.9
    m.box("beige", (0.96, 0.30, 0.96), (0, 0.735, 0), bevel=0.045, seg=2, top=(0.96, 0.96))
    for x, z, w, d in ((0, 0.425, 0.90, 0.05), (0, -0.425, 0.90, 0.05), (0.425, 0, 0.05, 0.80), (-0.425, 0, 0.05, 0.80)):
        m.box("slate_dark", (w, 0.035, d), (x, 0.8875, z), bevel=0.008)
    m.box("bed", (0.80, 0.04, 0.80), (0, 0.88, 0), bevel=0)
    for k in range(5):
        m.box("slate_dark", (0.34, 0.018, 0.02), (-0.20, 0.68 + k * 0.034, 0.473), (-4, 0, 0), bevel=0)
    m.box("coral", (0.10, 0.06, 0.04), (0.30, 0.76, 0.478), (-4, 0, 0), bevel=0.012)
    m.box("led_amber", (0.03, 0.03, 0.02), (0.30, 0.69, 0.482), (-4, 0, 0), bevel=0)
    for k in range(4):
        m.box("slate_dark", (0.02, 0.018, 0.42), (0.474, 0.69 + k * 0.034, 0), (0, 0, 4), bevel=0)
    # post, focus knob, arm
    m.box("slate_dark", (0.16, 0.22, 0.10), (0, 0.84, -0.50), bevel=0.02)
    m.box("steel", (0.075, 0.86, 0.055), (0, 1.23, -0.50), bevel=0.012)
    m.box("slate_dark", (0.14, 0.15, 0.12), (0, 1.42, -0.49), bevel=0.025)
    m.cyl("coral", 0.055, 0.05, (0.095, 1.42, -0.49), (0, 0, 90), n=12, bevel=0.012)
    m.box("steel", (0.07, 0.06, 0.42), (0, 1.42, -0.26), bevel=0.012)
    # head: barrel lens under, tilted mirror hood above
    m.box("beige", (0.30, 0.15, 0.30), (0, 1.42, 0), bevel=0.035, seg=2)
    m.cyl("slate_dark", 0.115, 0.10, (0, 1.32, 0), n=18, bevel=0.015, r2=0.13)
    m.cyl("water", 0.085, 0.02, (0, 1.268, 0), n=18, bevel=0.005)
    m.box("beige", (0.30, 0.31, 0.04), (0, 1.572, -0.045), (40, 0, 0), bevel=0.014)
    m.box("glass", (0.24, 0.24, 0.02), (0, 1.558, -0.026), (40, 0, 0), bevel=0)
    for s in (-1, 1):
        m.prism("beige", [(-0.13, 1.47), (0.10, 1.47), (0.05, 1.68)], 0.025, (s * 0.145, 0, 0), (0, -90, 0), bevel=0.006)


def satellite_dish(m):
    # tripod mount
    for a in (90, 210, 330):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        m.tube("slate", [(0.62 * c, 0.05, 0.62 * s), (0.05 * c, 0.62, 0.05 * s - 0.1)], 0.04, n=8)
        m.cyl("slate_dark", 0.10, 0.05, (0.62 * c, 0.025, 0.62 * s), n=12, bevel=0.012)
    m.cyl("steel", 0.065, 0.88, (0, 0.66, -0.10), n=14, bevel=0.01)
    m.cyl("slate_dark", 0.10, 0.10, (0, 0.58, -0.10), n=14, bevel=0.02)
    m.box("slate_dark", (0.26, 0.24, 0.22), (0, 1.13, -0.12), bevel=0.035, seg=2)
    m.box("led_red", (0.05, 0.03, 0.02), (0.06, 1.18, -0.008), bevel=0)
    m.cyl("copper", 0.07, 0.32, (0, 1.18, -0.10), (0, 0, 90), n=14, bevel=0.015)
    # dish: lathe axis y -> tilted to look up and forward
    tilt = 52
    R = Euler((math.radians(tilt), 0, 0)).to_matrix()
    o = Vector((0, 1.29, 0.02))
    rad, depth, n = 0.90, 0.30, 28
    k = depth / rad ** 2
    rs = (0.0, 0.22, 0.45, 0.68, 0.86)
    inner = [(r, k * r * r + 0.03) for r in rs]
    outer = [(r, k * r * r - 0.012) for r in reversed(rs)]
    m.lathe("mint_light", inner + [(0.885, 0.31), (0.90, 0.30), (0.895, 0.275)] + outer, o, (tilt, 0, 0), n=n)
    m.tube("copper", [o + R @ Vector((0.888 * math.cos(2 * math.pi * i / 28), 0.300, 0.888 * math.sin(2 * math.pi * i / 28)))
                      for i in range(28)], 0.026, n=6, closed=True)
    for i in range(8):      # panel seams
        a = 2 * math.pi * (i + 0.5) / 8
        m.tube("mint", [o + R @ Vector((r * math.cos(a), k * r * r + 0.031, r * math.sin(a))) for r in (0.14, 0.4, 0.64, 0.86)],
               0.011, n=4)
    m.cyl("slate", 0.15, 0.03, o + R @ Vector((0, 0.045, 0)), (tilt, 0, 0), n=16, bevel=0.01)
    # feed horn on three struts
    f = 0.68
    for a in (90, 210, 330):
        c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
        m.tube("steel", [o + R @ Vector((0.72 * c, k * 0.52 + 0.02, 0.72 * s)), o + R @ Vector((0.05 * c, f, 0.05 * s))],
               0.017, n=5)
    m.cyl("slate", 0.085, 0.13, o + R @ Vector((0, f, 0)), (tilt, 0, 0), n=14, bevel=0.02)
    m.cyl("amber", 0.06, 0.05, o + R @ Vector((0, f - 0.085, 0)), (tilt, 0, 0), n=14, bevel=0.01)
    m.ball("led_red", 0.03, o + R @ Vector((0, f + 0.085, 0)), sub=1)
    # cable to a little junction box
    m.tube("teal", smooth_path([(0.10, 1.10, -0.16), (0.20, 0.80, -0.2), (0.12, 0.45, -0.17), (0.26, 0.10, -0.12),
                                (0.42, 0.05, 0.02)], 4), 0.02, n=5)
    m.box("beige", (0.22, 0.15, 0.18), (0.50, 0.075, 0.08), (0, 15, 0), bevel=0.025)
    m.box("led_green", (0.03, 0.03, 0.02), (0.55, 0.09, 0.165), (0, 15, 0), bevel=0)


def trash_can(m):
    m.lathe("slate", [(0, 0), (0.20, 0), (0.215, 0.02), (0.275, 0.54), (0.255, 0.54), (0.20, 0.05), (0, 0.05)], n=20)
    m.lathe("teal", [(0, 0.40), (0.236, 0.40), (0.236, 0.41), (0, 0.42)], n=20)
    for k in range(16):     # embossed slats
        a = 2 * math.pi * k / 16
        r0, r1 = 0.221, 0.268
        m.tube("mint", [(r0 * math.sin(a), 0.09, r0 * math.cos(a)), (r1 * math.sin(a), 0.48, r1 * math.cos(a))], 0.017, n=4)
    m.ring("steel", 0.272, 0.024, (0, 0.545, 0), (90, 0, 0), n=24, sides=6)
    m.ring("steel", 0.217, 0.018, (0, 0.05, 0), (90, 0, 0), n=24, sides=5)
    for i, (r, at, c) in enumerate((
            (0.115, (-0.11, 0.50, 0.09), "paper"), (0.115, (0.12, 0.50, 0.07), "paper"),
            (0.11, (0.0, 0.50, -0.13), "amber"), (0.105, (0.01, 0.60, 0.02), "paper"),
            (0.095, (0.36, 0.09, 0.20), "paper"))):
        m.ball(c, r, at, 0.17, i + 11, flat=True)
    # yesterday's fan-fold escaping over the rim
    m.ribbon(["paper", "paper_bar"], [(0.50, 0.12), (0.585, 0.20), (0.595, 0.27), (0.55, 0.315), (0.48, 0.325), (0.41, 0.315),
                                      (0.34, 0.325), (0.28, 0.35)], 0.17, 0.012)


def fan(m):
    m.loft("cream", [rrect(0.52, 0.42, 0.16, 0, n=4), rrect(0.54, 0.44, 0.17, 0.02, n=4), rrect(0.54, 0.44, 0.17, 0.05, n=4),
                     rrect(0.46, 0.36, 0.14, 0.09, n=4)], rot=(-90, 0, 0))
    for k, c in enumerate(("coral", "slate", "slate", "copper")):
        m.box(c, (0.065, 0.035, 0.055), (-0.12 + k * 0.08, 0.095, 0.115), (6, 0, 0), bevel=0.01)
    m.cyl("slate", 0.055, 0.42, (0, 0.28, -0.05), n=14, bevel=0.01, r2=0.045)
    m.cyl("cream", 0.085, 0.06, (0, 0.11, -0.05), n=16, bevel=0.02, r2=0.065)
    # head, tipped up a touch. local axis z = airflow
    T = 8
    R = Euler((math.radians(-T), 0, 0)).to_matrix()
    o = Vector((0, 0.625, 0.03))

    def at(x, y, z):
        return o + R @ Vector((x, y, z))
    m.lathe("cream", [(0, -0.24), (0.07, -0.235), (0.11, -0.20), (0.125, -0.13), (0.125, -0.06), (0.10, -0.045), (0, -0.045)],
            o, (90 - T, 0, 0), n=18)
    m.box("slate", (0.12, 0.14, 0.12), at(0, -0.13, -0.13), (-T, 0, 0), bevel=0.025)
    m.cyl("copper", 0.022, 0.06, at(0, 0.145, -0.14), (-T, 0, 0), n=10, bevel=0.008)
    for i in range(4):
        # pitched paddle blade
        a = math.radians(90 * i + 20)
        bm = bmesh.new()
        out = [(0.03, -0.035), (0.12, -0.085), (0.25, -0.115), (0.30, -0.07), (0.305, 0.03), (0.26, 0.09), (0.13, 0.06),
               (0.03, 0.03)]
        lo, hi = [], []
        for u, v in out:
            z = 0.035 - v * 0.45
            x, y = u * math.cos(a) - v * math.sin(a), u * math.sin(a) + v * math.cos(a)
            lo.append(bm.verts.new((x, y, z - 0.008)))
            hi.append(bm.verts.new((x, y, z + 0.008)))
        bm.faces.new(lo)
        bm.faces.new(hi)
        for j in range(8):
            q = (j + 1) % 8
            bm.faces.new((lo[j], lo[q], hi[q], hi[j]))
        m.add(bm, "copper", o, (-T, 0, 0))
    m.cyl("slate", 0.06, 0.09, at(0, 0, 0.035), (90 - T, 0, 0), n=14, bevel=0.015)
    # cage
    m.ring("steel", 0.355, 0.02, at(0, 0, 0.035), (-T, 0, 0), n=28, sides=6)
    m.ring("steel", 0.22, 0.009, at(0, 0, 0.128), (-T, 0, 0), n=24, sides=4)
    m.ring("steel", 0.22, 0.009, at(0, 0, -0.045), (-T, 0, 0), n=20, sides=4)
    for i in range(16):
        a = 2 * math.pi * i / 16
        c, s = math.cos(a), math.sin(a)
        m.tube("steel", [at(r * c, r * s, z) for r, z in ((0.06, 0.14), (0.22, 0.128), (0.32, 0.09), (0.355, 0.035))], 0.0085, n=4)
        if i % 2 == 0:
            m.tube("steel", [at(r * c, r * s, z) for r, z in ((0.10, -0.06), (0.22, -0.045), (0.355, 0.035))], 0.0085, n=4)
    m.cyl("coral", 0.075, 0.03, at(0, 0, 0.142), (90 - T, 0, 0), n=16, bevel=0.01)


PROPS = [crt_monitor, beige_pc, office_desk, office_chair, filing_cabinet, server_rack, dot_matrix_printer, water_cooler,
         ceiling_light, floppy_box, coffee_mug, dead_plant, cardboard_box, brick_phone, overhead_projector, satellite_dish,
         trash_can, fan]


# ---------------------------------------------------------------- export + preview

def clear():
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for me in list(bpy.data.meshes):
        bpy.data.meshes.remove(me)


def export(fn):
    clear()
    m = Model(fn.__name__)
    fn(m)
    ob = m.finish()
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    path = os.path.join(OUT, fn.__name__ + ".glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True,
                              export_animations=False, export_texcoords=False)
    v = [Vector((p.co.x, p.co.z, -p.co.y)) for p in ob.data.vertices]
    lo = [min(p[i] for p in v) for i in range(3)]
    hi = [max(p[i] for p in v) for i in range(3)]
    tris = sum(len(p.vertices) - 2 for p in ob.data.polygons)
    print("PROP %-19s tris %5d mats %2d size %.2f x %.2f x %.2f  min %s max %s" % (
        fn.__name__, tris, len(m.mats), *(hi[i] - lo[i] for i in range(3)),
        ["%.2f" % a for a in lo], ["%.2f" % a for a in hi]))


def preview(names, folder, tag, below=False):
    """Re-import the GLBs (so the export is what gets checked) into a 3-wide grid, each scaled to a similar size."""
    clear()
    sc = bpy.context.scene
    d = Vector((0.62, -0.78, 0.62)).normalized()     # camera direction in Blender space: front right, above
    if below:
        d.z = -d.z
    right = Vector((0, 0, 1)).cross(d).normalized()
    up = d.cross(right)
    rows = math.ceil(len(names) / 3)
    for i, n in enumerate(names):
        bpy.ops.import_scene.gltf(filepath=os.path.join(OUT, n + ".glb"))
        obs = [o for o in bpy.context.selected_objects if o.type == "MESH"]
        pts = [o.matrix_world @ v.co for o in obs for v in o.data.vertices]
        us, vs = [p.dot(right) for p in pts], [p.dot(up) for p in pts]
        s = 1.72 / max(max(us) - min(us), max(vs) - min(vs))
        c = (right * (max(us) + min(us)) + up * (max(vs) + min(vs))) / 2
        base = sum(pts, Vector()) / len(pts)
        c += d * base.dot(d)
        slot = right * ((i % 3 - 1) * 2.0) - up * ((i // 3 - (rows - 1) / 2) * 2.0)
        for o in obs:
            o.matrix_world = Matrix.Translation(slot) @ Matrix.Scale(s, 4) @ Matrix.Translation(-c) @ o.matrix_world
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    cam.data.type, cam.data.ortho_scale = "ORTHO", max(6.0, rows * 2.0)
    cam.location = d * 20
    cam.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
    sc.collection.objects.link(cam)
    sc.camera = cam
    for vec, e, col in (((-0.5, -0.5, 1), 3.0, (1, 0.95, 0.88)), ((1, 0.1, 0.5), 1.0, (0.7, 0.85, 1))):
        l = bpy.data.lights.new("s", "SUN")
        l.energy, l.color, l.angle = e, col, 0.15
        lo = bpy.data.objects.new("s", l)
        lo.rotation_euler = Vector(vec).to_track_quat("Z", "Y").to_euler()
        sc.collection.objects.link(lo)
    w = sc.world or bpy.data.worlds.new("w")
    sc.world = w
    w.use_nodes = True
    bg = next(n for n in w.node_tree.nodes if n.type == "BACKGROUND")
    bg.inputs[0].default_value = (0.30, 0.36, 0.38, 1)
    bg.inputs[1].default_value = 0.9
    sc.render.engine = "BLENDER_EEVEE"      # cheap on purpose: this machine is shared
    sc.eevee.taa_render_samples = 8
    sc.view_settings.view_transform = "Standard"
    sc.render.resolution_x, sc.render.resolution_y = 640, 640 * rows // 3
    sc.render.filepath = os.path.join(folder, "sheet_%s.png" % tag)
    bpy.ops.render.render(write_still=True)


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    folder = None
    if "--preview" in args:
        i = args.index("--preview")
        folder = args[i + 1]
        del args[i:i + 2]
    todo = [p for p in PROPS if not args or p.__name__ in args]
    os.makedirs(OUT, exist_ok=True)
    for p in todo:
        export(p)
    if folder:
        os.makedirs(folder, exist_ok=True)
        names = [p.__name__ for p in todo]
        for k in range(0, len(names), 6):
            preview(names[k:k + 6], folder, k // 6)
        if ceiling_light in todo:
            preview(["ceiling_light"], folder, "below", True)


main()
