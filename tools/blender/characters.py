"""Generates the character models of Cutaway: assets/models/{curator,archivist,goose,pigeon,teapot,lawn_chair}.glb

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P tools/blender/characters.py [-- name ...]

Coordinates here are Blender's: z up, the character faces -Y, its own left side is +X. The exporter turns that into
glTF's y up, facing +Z. Every moving part is its own object under one root empty, unrotated, with its origin at its
joint. Pieces are written in model space; `Model.part` moves them so that the joint becomes the origin.
"""
import math
import os
import sys

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

OUT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../assets/models"))

# name: (sRGB hex, roughness, metallic)
MATERIALS = {
    "skin": ("F0BE94", 0.55, 0), "blush": ("E58D73", 0.6, 0), "white": ("FBF6E9", 0.35, 0),
    "ink": ("1E1B22", 0.3, 0), "brass": ("E3A535", 0.32, 0.55), "waistcoat": ("E3A535", 0.6, 0),
    "moss": ("5F6F3A", 0.75, 0), "walnut": ("5A3623", 0.6, 0), "burgundy": ("9C2F3A", 0.6, 0),
    "teal": ("1F9C9A", 0.75, 0), "slate": ("46536B", 0.75, 0),
    "ginger": ("B5502B", 0.7, 0), "lens": ("DDF3F7", 0.15, 0), "disk": ("2D3FA0", 0.45, 0),
    "steel": ("C3CBD3", 0.35, 0.6), "coral": ("F0654A", 0.5, 0), "cream": ("F3E6C8", 0.5, 0),
    "seam": ("A87545", 0.75, 0), "orange": ("EE8A22", 0.5, 0), "dusk": ("8C97AB", 0.65, 0),
    "dusk_dark": ("4D566B", 0.65, 0), "iris": ("3F9C80", 0.35, 0.2), "violet": ("8A5AA0", 0.4, 0.2),
    "pink": ("E88B84", 0.6, 0),
}


def linear(hex_colour):
    out = []
    for i in (0, 2, 4):
        c = int(hex_colour[i:i + 2], 16) / 255
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*out, 1.0)


def material(name):
    mat = bpy.data.materials.get(name)
    if mat is None:
        colour, rough, metal = MATERIALS[name]
        mat = bpy.data.materials.new(name)
        mat.use_nodes = True
        bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        bsdf.inputs["Base Color"].default_value = linear(colour)
        bsdf.inputs["Roughness"].default_value = rough
        bsdf.inputs["Metallic"].default_value = metal
    return mat


# ---- pieces: each returns (bmesh, [material names]) ---------------------------------------------------------------

def finish(bm, mats, loc=(0, 0, 0), rot=(0, 0, 0), smooth=False):
    m = Matrix.Translation(loc) @ Euler([math.radians(a) for a in rot]).to_matrix().to_4x4()
    bmesh.ops.transform(bm, matrix=m, verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    for f in bm.faces:
        f.smooth = smooth
    return bm, [mats] if isinstance(mats, str) else mats


def bevel(bm, width, segs=1, min_angle=30):
    if width > 0:
        edges = [e for e in bm.edges if e.is_manifold and math.degrees(e.calc_face_angle(0)) > min_angle]
        bmesh.ops.bevel(bm, geom=edges, offset=width, segments=segs, profile=0.5, affect="EDGES", clamp_overlap=True)


def box(mat, size, loc, rot=(0, 0, 0), bev=0.02, segs=1, top=(1, 1)):
    """Bevelled box centred on loc; `top` scales its upper face in x and y."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    for v in bm.verts:
        s = top if v.co.z > 0 else (1, 1)
        v.co = Vector((v.co.x * size[0] * s[0], v.co.y * size[1] * s[1], v.co.z * size[2]))
    bevel(bm, bev, segs)
    return finish(bm, mat, loc, rot)


def cyl(mat, r, h, loc, rot=(0, 0, 0), r2=None, segs=12, bev=0.01):
    """Cylinder along z centred on loc; r2 is the upper radius."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=segs, radius1=r, radius2=r if r2 is None else r2, depth=h)
    bevel(bm, bev, 1, 50)
    return finish(bm, mat, loc, rot)


def ball(mat, r, loc, rot=(0, 0, 0), segs=12, rings=8, smooth=False):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=segs, v_segments=rings, radius=1)
    r = (r, r, r) if isinstance(r, (int, float)) else r
    bmesh.ops.scale(bm, vec=r, verts=bm.verts)
    return finish(bm, mat, loc, rot, smooth)


def skin_rings(bm, rings, gap_mats=None):
    loops = [[bm.verts.new(p) for p in ring] for ring in rings]
    n = len(loops[0])
    for i in range(len(loops) - 1):
        for j in range(n):
            f = bm.faces.new((loops[i][j], loops[i][(j + 1) % n], loops[i + 1][(j + 1) % n], loops[i + 1][j]))
            f.material_index = gap_mats[i] if gap_mats else 0
    bm.faces.new(loops[0]).material_index = gap_mats[0] if gap_mats else 0
    bm.faces.new(loops[-1]).material_index = gap_mats[-1] if gap_mats else 0


def loft(mats, sections, segs=12, power=2.0, axis="z", gaps=None, loc=(0, 0, 0), rot=(0, 0, 0), smooth=False):
    """Superellipse sections (t, a, b, ra, rb) along an axis: (a, b) is (x, y) for z and (x, z) for y."""
    bm = bmesh.new()
    rings = []
    for t, a, b, ra, rb in sections:
        ring = []
        for j in range(segs):
            w = 2 * math.pi * (j + 0.5) / segs
            c, s = math.cos(w), math.sin(w)
            u = a + ra * math.copysign(abs(c) ** (2 / power), c)
            v = b + rb * math.copysign(abs(s) ** (2 / power), s)
            ring.append((u, v, t) if axis == "z" else (u, t, v))
        rings.append(ring)
    skin_rings(bm, rings, gaps)
    return finish(bm, mats, loc, rot, smooth)


def tube(mat, points, radii, segs=8, flat=1.0, ref=(0, 0, 1), closed=False):
    """Tube through points; `flat` squashes it along the direction nearest to `ref`."""
    pts = [Vector(p) for p in points]
    if isinstance(radii, (int, float)):
        radii = [radii] * len(pts)
    bm = bmesh.new()
    rings = []
    for i, p in enumerate(pts):
        a = pts[i - 1] if i or closed else p
        b = pts[(i + 1) % len(pts)] if i + 1 < len(pts) or closed else p
        t = (b - a).normalized()
        r = Vector(ref)
        if abs(t.dot(r)) > 0.95:
            r = Vector((0, 1, 0)) if abs(t.y) < 0.9 else Vector((1, 0, 0))
        side = t.cross(r).normalized()
        up = side.cross(t)
        rings.append([p + (side * math.cos(w) + up * math.sin(w) * flat) * radii[i]
                      for w in (2 * math.pi * (j + 0.5) / segs for j in range(segs))])
    if closed:
        loops = [[bm.verts.new(q) for q in ring] for ring in rings]
        for i in range(len(loops)):
            k = (i + 1) % len(loops)
            for j in range(segs):
                bm.faces.new((loops[i][j], loops[i][(j + 1) % segs], loops[k][(j + 1) % segs], loops[k][j]))
    else:
        skin_rings(bm, rings)
    return finish(bm, mat)


def plate(mat, outline, thick, loc=(0, 0, 0), rot=(0, 0, 0), bev=0.01):
    """Outline in (x, y) extruded along z, centred on z = 0, then rotated and moved."""
    bm = bmesh.new()
    lo = [bm.verts.new((x, y, -thick / 2)) for x, y in outline]
    hi = [bm.verts.new((x, y, thick / 2)) for x, y in outline]
    bm.faces.new(lo)
    bm.faces.new(hi)
    for i in range(len(lo)):
        k = (i + 1) % len(lo)
        bm.faces.new((lo[i], lo[k], hi[k], hi[i]))
    bevel(bm, bev, 1)
    return finish(bm, mat, loc, rot)


def ring(mat, radius, r, loc, rot=(0, 0, 0), segs=14, sides=6, sx=1.0, sz=1.0):
    """Torus lying in the xz plane (facing the front) before rotation."""
    pts = [(radius * sx * math.cos(a), 0, radius * sz * math.sin(a))
           for a in (2 * math.pi * i / segs for i in range(segs))]
    bm, mats = tube(mat, pts, r, sides, ref=(0, 1, 0), closed=True)
    return finish(bm, mats, loc, rot)


def mirror(piece):
    """The same piece on the other side of the body."""
    bm = piece[0].copy()
    for v in bm.verts:
        v.co.x = -v.co.x
    bmesh.ops.reverse_faces(bm, faces=bm.faces)
    return bm, piece[1]


def both(*pieces):
    return [q for p in pieces for q in (p, mirror(p))]


class Model:
    def __init__(self, name):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        self.name = name
        self.root = bpy.data.objects.new(name, None)
        bpy.context.scene.collection.objects.link(self.root)
        self.joints = {}

    def part(self, name, joint, pieces, parent=None):
        joint = Vector(joint)
        names, whole = [], bmesh.new()
        for bm, mats in pieces:
            for m in mats:
                if m not in names:
                    names.append(m)
            index = [names.index(m) for m in mats]
            for f in bm.faces:
                f.material_index = index[f.material_index]
            tmp = bpy.data.meshes.new("tmp")
            bm.to_mesh(tmp)
            bm.free()
            whole.from_mesh(tmp)
            bpy.data.meshes.remove(tmp)
        bmesh.ops.translate(whole, vec=-joint, verts=whole.verts)
        mesh = bpy.data.meshes.new(name)
        whole.to_mesh(mesh)
        whole.free()
        for m in names:
            mesh.materials.append(material(m))
        ob = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(ob)
        ob.parent = self.root if parent is None else bpy.data.objects[parent]
        ob.location = joint - self.joints.get(parent, Vector())
        self.joints[name] = joint

    def export(self):
        os.makedirs(OUT, exist_ok=True)
        bpy.context.view_layer.update()
        bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, self.name + ".glb"), export_format="GLB", export_yup=True,
                                  export_apply=False, export_animations=False, export_skins=False, export_morph=False,
                                  export_texcoords=False, export_cameras=False, export_lights=False)


# ---- people -------------------------------------------------------------------------------------------------------

def mitten(x, y, z, side):
    return [ball("skin", (0.075, 0.085, 0.08), (x, y, z), segs=10, rings=6),
            ball("skin", (0.03, 0.035, 0.05), (x - side * 0.06, y - 0.04, z + 0.045), segs=8, rings=5)]


def shoe(mat, sole, x):
    return [loft(mat, [(0.03, x, -0.075, 0.1, 0.18), (0.09, x, -0.07, 0.1, 0.175), (0.14, x, -0.03, 0.08, 0.11),
                       (0.17, x, 0.02, 0.055, 0.055)], 12, 2.4),
            loft(sole, [(0, x, -0.075, 0.108, 0.19), (0.035, x, -0.075, 0.108, 0.19)], 12, 2.4)]


def curator():
    m = Model("curator")
    front = -0.235
    body = [
        loft(["moss", "waistcoat"], [(0.42, 0, 0, 0.2, 0.17), (0.47, 0, 0, 0.27, 0.22), (0.55, 0, 0, 0.295, 0.245),
                                     (0.56, 0, -0.005, 0.315, 0.265), (0.66, 0, -0.01, 0.32, 0.275),
                                     (0.8, 0, 0, 0.28, 0.225), (0.93, 0, 0, 0.23, 0.175), (1.0, 0, 0, 0.13, 0.11)],
             14, 2.5, gaps=[0, 0, 1, 1, 1, 1, 1]),
        # Shirt front, collar and a bow tie that takes itself seriously.
        plate("white", [(-0.12, 0.13), (0.12, 0.13), (0, -0.13)], 0.05, (0, -0.195, 0.875), (72, 0, 0), 0.008),
        cyl("white", 0.145, 0.07, (0, 0, 1.0), r2=0.12, bev=0.012),
        *both(plate("burgundy", [(0, 0.022), (0.12, 0.062), (0.12, -0.062), (0, -0.022)], 0.05,
                    (0.01, -0.185, 0.975), (90, 0, 0), 0.01)),
        box("burgundy", (0.05, 0.06, 0.055), (0, -0.195, 0.975), bev=0.012),
        # Buttons, pocket and the watch chain.
        *[ball("walnut", (0.02, 0.014, 0.02), (0, y, z), segs=8, rings=5)
          for y, z in ((-0.252, 0.745), (-0.278, 0.67), (-0.275, 0.6))],
        box("walnut", (0.12, 0.03, 0.025), (0.17, -0.225, 0.69), (0, 0, 24), 0.008, 1),
        tube("brass", [(0.0, -0.285, 0.7), (0.05, -0.292, 0.64), (0.11, -0.28, 0.625), (0.16, -0.25, 0.655),
                       (0.18, -0.235, 0.7)], 0.012, 6),
        cyl("brass", 0.05, 0.03, (0.075, -0.3, 0.585), (90, 0, 0), segs=12, bev=0.008),
        cyl("white", 0.036, 0.012, (0.075, -0.318, 0.585), (90, 0, 0), segs=12, bev=0),
    ]
    m.part("Body", (0, 0, 0.5), body)

    f = -0.285
    head = [
        loft("skin", [(1.03, 0, -0.01, 0.17, 0.16), (1.08, 0, -0.01, 0.255, 0.235), (1.2, 0, 0, 0.315, 0.285),
                      (1.38, 0, 0, 0.315, 0.285), (1.53, 0, 0, 0.29, 0.26), (1.6, 0, 0, 0.2, 0.18)], 16, 2.7),
        # Hair: slicked cap with an off-centre parting and sideburns.
        loft("walnut", [(1.37, 0, 0.06, 0.332, 0.25), (1.5, 0, 0.045, 0.325, 0.27), (1.6, 0, 0.02, 0.28, 0.27),
                        (1.66, 0, 0.02, 0.17, 0.17)], 16, 2.6),
        loft("walnut", [(-0.21, 0, 0, 0.07, 0.03), (-0.1, 0, 0.02, 0.1, 0.06), (0.1, 0, 0.02, 0.11, 0.065),
                        (0.24, 0, 0, 0.08, 0.04)], 10, 2.2, "y", loc=(0.13, -0.02, 1.6), rot=(0, 18, 0)),
        loft("walnut", [(-0.25, 0, 0, 0.09, 0.03), (-0.1, 0, 0.02, 0.16, 0.07), (0.1, 0, 0.02, 0.17, 0.075),
                        (0.24, 0, 0, 0.1, 0.04)], 10, 2.2, "y", loc=(-0.11, -0.02, 1.605), rot=(0, -10, 0)),
        *both(box("walnut", (0.04, 0.09, 0.16), (0.312, -0.06, 1.33), bev=0.012),
              ball("skin", (0.045, 0.06, 0.08), (0.335, 0.02, 1.26), segs=8, rings=6),
              ball("ink", (0.034, 0.02, 0.052), (0.115, f - 0.004, 1.365), segs=10, rings=7, smooth=True),
              ball("white", 0.011, (0.103, f - 0.024, 1.385), segs=6, rings=4),
              ball("blush", (0.055, 0.02, 0.04), (0.2, f + 0.022, 1.235), (0, 0, 22), 10, 6),
              # Moustache: tidy, waxed, one curl each.
              tube("walnut", [(0.0, f - 0.05, 1.215), (0.06, f - 0.06, 1.2), (0.13, f - 0.04, 1.185),
                              (0.19, f - 0.02, 1.205), (0.215, f - 0.012, 1.25), (0.19, f - 0.02, 1.275)],
                   [0.035, 0.046, 0.036, 0.024, 0.016, 0.009], 8)),
        # One eyebrow permanently unconvinced.
        box("walnut", (0.12, 0.035, 0.032), (0.12, f - 0.005, 1.475), (0, 14, 0), 0.01, 1),
        box("walnut", (0.12, 0.035, 0.032), (-0.12, f - 0.005, 1.445), (0, 4, 0), 0.01, 1),
        ball("blush", (0.062, 0.075, 0.058), (0, f - 0.045, 1.285), segs=10, rings=7),
        box("blush", (0.07, 0.02, 0.018), (0, f + 0.02, 1.125), bev=0.006, segs=1),
        cyl("skin", 0.1, 0.12, (0, 0, 1.0), bev=0),
    ]
    m.part("Head", (0, 0, 1.03), head)

    sh = (0.265, 0, 0.91)
    m.part("ArmL", sh, [
        ball("white", (0.085, 0.09, 0.085), sh, segs=10, rings=7),
        tube("white", [sh, (0.34, 0.01, 0.8), (0.37, 0, 0.74)], [0.08, 0.085, 0.08], 10),
        tube("white", [(0.362, 0, 0.765), (0.38, -0.005, 0.715)], 0.097, 10),
        tube("skin", [(0.37, 0, 0.74), (0.4, -0.04, 0.6)], [0.055, 0.05], 8),
        *mitten(0.405, -0.05, 0.56, 1)])
    s = (-0.265, 0, 0.91)
    h = Vector((-0.44, -0.25, 0.75))
    d = Vector((-0.12, -0.2, 1)).normalized()
    duster = [tube("walnut", [h - d * 0.14, h + d * 0.2], [0.026, 0.02], 8),
              ball("brass", 0.034, h - d * 0.15, segs=8, rings=6),
              tube("brass", [h + d * 0.17, h + d * 0.22], [0.032, 0.045], 8)]
    side, fwd = d.cross(Vector((0, 1, 0))).normalized(), Vector((0, 0, 0))
    fwd = side.cross(d)
    for layer, (n, base, length, spread) in enumerate(((7, 0.2, 0.2, 0.17), (5, 0.27, 0.23, 0.1), (1, 0.3, 0.3, 0.0))):
        for i in range(n):
            a = 2 * math.pi * (i + 0.5 * layer) / n
            out = side * math.cos(a) + fwd * math.sin(a)
            p = h + d * base
            duster.append(tube("blush" if (i + layer) % 2 else "white",
                               [p, p + d * length * 0.45 + out * spread * 0.75, p + d * length * 0.85 + out * spread,
                                p + d * length + out * spread * 1.12],
                               [0.02, 0.066, 0.056, 0.014], 7))
    m.part("ArmR", s, [
        ball("white", (0.085, 0.09, 0.085), s, segs=10, rings=7),
        tube("white", [s, (-0.35, 0.02, 0.79), (-0.375, 0.0, 0.725)], [0.08, 0.088, 0.085], 10),
        tube("white", [(-0.375, 0.02, 0.72), (-0.385, -0.05, 0.722)], 0.097, 10),
        tube("skin", [(-0.38, 0, 0.72), h], [0.056, 0.05], 8),
        *mitten(*h, -1), *duster])

    for name, x in (("LegL", 0.135), ("LegR", -0.135)):
        m.part(name, (x, 0, 0.5), [
            # Plus-fours, ballooning over burgundy socks.
            loft("moss", [(0.23, x, 0, 0.075, 0.075), (0.26, x, -0.005, 0.125, 0.135), (0.35, x, 0, 0.135, 0.145),
                          (0.5, x, 0, 0.115, 0.13), (0.54, x, 0, 0.07, 0.08)], 12, 2.2),
            loft("burgundy", [(0.12, x, 0.015, 0.058, 0.058), (0.25, x, 0.01, 0.068, 0.068)], 10),
            cyl("white", 0.077, 0.03, (x, 0.01, 0.215), segs=10, bev=0.006),
            *shoe("walnut", "ink", x)])
    m.export()


def archivist():
    m = Model("archivist")
    body = [
        # Trousers up to the ribs, as was the custom.
        loft(["slate", "ink", "teal"], [(0.42, 0, 0, 0.2, 0.16), (0.47, 0, 0, 0.275, 0.2), (0.6, 0, 0, 0.28, 0.205),
                                        (0.735, 0, 0, 0.245, 0.18), (0.74, 0, 0, 0.26, 0.195), (0.785, 0, 0, 0.26, 0.195),
                                        (0.79, 0, 0, 0.3, 0.215), (0.92, 0, 0, 0.31, 0.21), (0.975, 0, 0, 0.27, 0.18),
                                        (1.0, 0, 0, 0.16, 0.13)],
             16, 4.5, gaps=[0, 0, 0, 0, 1, 2, 2, 2, 2]),
        cyl("teal", 0.165, 0.07, (0, 0, 1.005), segs=14, bev=0.02),
        cyl("teal", 0.15, 0.06, (0, 0, 1.055), segs=14, bev=0.02),
        box("brass", (0.09, 0.03, 0.065), (0, -0.2, 0.762), bev=0.01),
        *both(box("slate", (0.025, 0.025, 0.2), (0.1, -0.196, 0.62), (4, 0, 0), 0.008, 1)),
        # Lanyard badge.
        box("white", (0.1, 0.02, 0.075), (0.14, -0.218, 0.865), bev=0.008, segs=1),
        box("coral", (0.1, 0.012, 0.022), (0.14, -0.228, 0.89), bev=0.004, segs=1),
    ]
    m.part("Body", (0, 0, 0.5), body)

    f = -0.27
    head = [
        cyl("skin", 0.1, 0.1, (0, 0, 1.05), bev=0),
        loft("skin", [(1.05, 0, -0.01, 0.18, 0.16), (1.1, 0, -0.01, 0.265, 0.235), (1.22, 0, 0, 0.3, 0.27),
                      (1.4, 0, 0, 0.3, 0.27), (1.55, 0, 0, 0.28, 0.25), (1.6, 0, 0, 0.2, 0.18)], 16, 3.4),
        # A bob you could file documents in.
        loft("ginger", [(1.12, 0, 0.1, 0.36, 0.2), (1.17, 0, 0.1, 0.4, 0.24), (1.36, 0, 0.09, 0.37, 0.24),
                        (1.52, 0, 0.05, 0.345, 0.27), (1.64, 0, 0.02, 0.28, 0.25), (1.7, 0, 0.02, 0.16, 0.15)], 16, 3.0),
        *[box("ginger", (0.135, 0.09, 0.15 + 0.012 * (i % 2)), (-0.232 + i * 0.116, f + 0.012, 1.565),
              (-8, (i - 2) * -3, 0), 0.025) for i in range(5)],
        *both(box("ginger", (0.075, 0.14, 0.42), (0.335, -0.1, 1.335), (0, -4, 0), 0.028)),
        ball("blush", (0.045, 0.06, 0.042), (0, f - 0.03, 1.27), segs=10, rings=6),
        # Slightly open mouth: has just thought of a better folder structure.
        ball("ink", (0.034, 0.014, 0.024), (0.02, f + 0.0, 1.145), segs=10, rings=6),
        box("ink", (0.08, 0.035, 0.03), (0, f - 0.05, 1.385), bev=0.008, segs=1),
    ]
    for x in (0.148, -0.148):
        w, hh, t, y, z = 0.125, 0.11, 0.032, f - 0.045, 1.365
        head += [
            box("lens", (2 * w - 0.02, 0.025, 2 * hh - 0.02), (x, y, z), bev=0.006, segs=1),
            box("ink", (2 * w + t, 0.05, t), (x, y, z + hh), bev=0.01, segs=1),
            box("ink", (2 * w + t, 0.05, t), (x, y, z - hh), bev=0.01, segs=1),
            box("ink", (t, 0.05, 2 * hh + t), (x + w, y, z), bev=0.01, segs=1),
            box("ink", (t, 0.05, 2 * hh + t), (x - w, y, z), bev=0.01, segs=1),
            ball("ink", (0.047, 0.014, 0.06), (x * 0.82, y - 0.013, z - 0.005), segs=12, rings=8, smooth=True),
            ball("white", (0.016, 0.008, 0.018), (x * 0.82 - 0.016, y - 0.027, z + 0.02), segs=6, rings=4),
            ball("blush", (0.05, 0.02, 0.03), (x * 1.3, f + 0.018, 1.2), (0, 0, 20 if x > 0 else -20), 10, 6)]
    m.part("Head", (0, 0, 1.05), head)

    sh = (0.31, 0, 0.92)
    # The floppy: 3.5 inches is a state of mind.
    c = Vector((0.55, -0.17, 0.72))
    tilt = (0, 8, 0)
    turn = Euler([math.radians(a) for a in tilt]).to_matrix()

    def on_disk(mat, size, x, y, z, bev=0.006):
        return box(mat, size, c + turn @ Vector((x, y, z)), tilt, bev, 1)
    m.part("ArmL", sh, [
        box("teal", (0.15, 0.17, 0.15), (0.315, 0, 0.9), (0, 20, 0), 0.04),
        tube("teal", [sh, (0.4, 0.02, 0.77), (0.415, 0.0, 0.69)], [0.075, 0.085, 0.085], 8),
        tube("teal", [(0.415, 0.02, 0.69), (0.42, -0.07, 0.66)], [0.085, 0.08], 8),
        tube("skin", [(0.42, -0.06, 0.66), (0.42, -0.11, 0.65)], 0.05, 8),
        *mitten(0.42, -0.15, 0.62, -1),
        plate("disk", [(-0.23, -0.23), (0.23, -0.23), (0.23, 0.18), (0.18, 0.23), (-0.23, 0.23)], 0.055,
              c, (90, 8, 0), 0.014),
        on_disk("lens", (0.24, 0.07, 0.14), 0.0, 0, 0.165), on_disk("ink", (0.055, 0.076, 0.095), 0.055, 0, 0.165, 0),
        on_disk("white", (0.34, 0.066, 0.21), 0, 0, -0.105),
        on_disk("coral", (0.34, 0.072, 0.045), 0, 0, -0.03, 0.004),
        on_disk("ink", (0.25, 0.071, 0.014), -0.02, 0, -0.095, 0), on_disk("ink", (0.18, 0.071, 0.014), -0.055, 0, -0.14, 0),
    ])
    s = (-0.31, 0, 0.92)
    h = Vector((-0.42, -0.27, 0.76))
    mx, my, mz = -0.42, -0.36, 0.8
    m.part("ArmR", s, [
        box("teal", (0.15, 0.17, 0.15), (-0.315, 0, 0.9), (0, -20, 0), 0.04),
        tube("teal", [s, (-0.4, 0.03, 0.78), (-0.415, 0.0, 0.7)], [0.075, 0.085, 0.085], 8),
        tube("teal", [(-0.415, 0.03, 0.7), (-0.42, -0.14, 0.73)], [0.085, 0.078], 8),
        tube("skin", [(-0.42, -0.12, 0.725), h], 0.05, 8),
        *mitten(*h, -1),
        cyl("coral", 0.085, 0.17, (mx, my, mz), segs=14, bev=0.014),
        cyl("white", 0.09, 0.022, (mx, my, mz + 0.085), segs=14, bev=0.006),
        cyl("ink", 0.07, 0.012, (mx, my, mz + 0.096), segs=14, bev=0),
        ring("coral", 0.05, 0.016, (mx - 0.09, my, mz), segs=10),
        *[box("white", (0.05, 0.012, 0.022), (mx + dx, my - 0.083, mz + 0.005), (0, a, 0), 0.004, 1)
          for dx, a in ((-0.017, 45), (0.017, -45))],
    ])
    for name, x in (("LegL", 0.135), ("LegR", -0.135)):
        m.part(name, (x, 0, 0.5), [
            loft("slate", [(0.12, x, 0, 0.09, 0.1), (0.3, x, 0, 0.1, 0.115), (0.5, x, 0, 0.12, 0.15),
                           (0.54, x, 0, 0.09, 0.11)], 12, 3.6),
            box("slate", (0.215, 0.235, 0.05), (x, 0, 0.145), bev=0.015),
            *shoe("white", "coral", x),
            box("coral", (0.13, 0.05, 0.02), (x, -0.13, 0.122), (24, 0, 0), 0.006, 1)])
    m.export()


# ---- birds --------------------------------------------------------------------------------------------------------

def goose():
    m = Model("goose")
    # Turned body in planks: pairs of close sections leave a recessed wooden joint between cream segments.
    outline = [(-0.44, 0.63, 0.1, 0.1), (-0.40, 0.62, 0.2, 0.19), (-0.27, 0.59, 0.285, 0.255), (-0.07, 0.575, 0.315, 0.28),
               (0.13, 0.59, 0.295, 0.255), (0.30, 0.635, 0.215, 0.185), (0.42, 0.69, 0.13, 0.11), (0.5, 0.74, 0.07, 0.06)]
    outline = [(y, z - 0.09, rx * 0.95, rz * 0.94) for y, z, rx, rz in outline]
    sections, gaps = [], []
    for i, (y, z, rx, rz) in enumerate(outline):
        if 2 <= i <= 5:
            for dy, k, g in ((-0.017, 1, 1), (-0.016, 0.93, 1), (0.016, 0.93, 1), (0.017, 1, 0)):
                sections.append((y + dy, 0, z, rx * k, rz * k))
                gaps.append(g)
        else:
            sections.append((y, 0, z, rx, rz))
            gaps.append(0)
    m.part("Body", (0, 0, 0.31), [
        loft(["cream", "seam"], sections, 14, 2.3, "y", gaps[:-1]),
        # Tail boards.
        *[box("cream", (0.1, 0.24, 0.035), (dx, 0.52, 0.675 + (0.02 if dx == 0 else 0)), (28, 0, a), 0.012)
          for dx, a in ((-0.075, 16), (0.075, -16), (0, 0))],
        cyl("seam", 0.125, 0.07, (0, -0.27, 0.71), (22, 0, 0), segs=12, bev=0.012),
        cyl("brass", 0.085, 0.04, (0, 0.08, 0.745), segs=12, bev=0.01),
        *both(cyl("seam", 0.075, 0.06, (0.14, 0, 0.29), segs=10, bev=0.01),
              cyl("brass", 0.034, 0.03, (0.288, -0.27, 0.53), (0, 90, 0), segs=8, bev=0.006)),
    ])

    f = -0.33
    neck = []
    for i in range(4):
        y, z = -0.28 - 0.016 * i, 0.755 + 0.072 * i
        r = 0.102 - 0.008 * i
        neck += [cyl("cream", r, 0.06, (0, y, z), (14 - 3 * i, 0, 0), segs=12, bev=0.018),
                 cyl("seam", r * 0.8, 0.09, (0, y - 0.005, z + 0.03), segs=10, bev=0)]
    hz = 1.075
    neck += [
        loft("cream", [(f - 0.18, 0, hz - 0.015, 0.085, 0.07), (f - 0.13, 0, hz, 0.125, 0.1), (f - 0.02, 0, hz + 0.005, 0.145, 0.12),
                       (f + 0.09, 0, hz, 0.125, 0.105), (f + 0.15, 0, hz - 0.01, 0.07, 0.065)], 12, 2.3, "y"),
        # Upper bill, with the serrations nobody asked for.
        loft("orange", [(f - 0.4, 0, hz - 0.035, 0.055, 0.016), (f - 0.36, 0, hz - 0.028, 0.08, 0.03),
                        (f - 0.25, 0, hz - 0.015, 0.075, 0.042), (f - 0.14, 0, hz - 0.005, 0.1, 0.068)], 10, 2.6, "y"),
        *both(*[cyl("white", 0.014, 0.034, (0.066 - 0.001 * i, f - 0.35 + 0.045 * i, hz - 0.064), r2=0.014, segs=4, bev=0)
                for i in range(4)],
              ball("ink", (0.008, 0.016, 0.008), (0.035, f - 0.275, hz + 0.022), segs=6, rings=4),
              # Eyes: enormous, lidless, pointed at you.
              cyl("seam", 0.088, 0.05, (0.118, f - 0.075, hz + 0.045), (90, 0, 48), segs=14, bev=0.01),
              ball("white", 0.077, (0.126, f - 0.083, hz + 0.047), segs=14, rings=10, smooth=True),
              ball("ink", (0.027, 0.012, 0.027), (0.18, f - 0.137, hz + 0.05), (0, 0, 45), 10, 7, True),
              box("seam", (0.15, 0.05, 0.03), (0.128, f - 0.098, hz + 0.122), (0, -20, 45), 0.01, 1)),
    ]
    m.part("Neck", (0, -0.27, 0.71), neck)
    m.part("Beak", (0, f - 0.14, hz - 0.06), [
        loft("orange", [(-0.23, 0, -0.045, 0.045, 0.012), (-0.19, 0, -0.04, 0.066, 0.017),
                        (-0.08, 0, -0.025, 0.064, 0.02), (0.02, 0, -0.005, 0.07, 0.024)], 10, 2.6, "y",
             loc=(0, f - 0.14, hz - 0.06)),
        box("pink", (0.06, 0.15, 0.018), (0, f - 0.24, hz - 0.073), (11, 0, 0), 0.006, 1)], "Neck")

    wing = [
        box("cream", (0.05, 0.36, 0.2), (0.335, -0.04, 0.64), (-8, 6, 0), 0.02),
        *[box("cream", (0.045, 0.3 - 0.03 * i, 0.075), (0.345 + 0.008 * i, 0.19 - 0.035 * i, 0.69 - 0.068 * i),
              (12, 6, -4), 0.016) for i in range(3)],
        box("seam", (0.012, 0.022, 0.17), (0.362, 0.055, 0.63), (-8, 6, 0), 0, 1),
        cyl("brass", 0.045, 0.045, (0.355, -0.15, 0.7), (0, 90, 0), segs=10, bev=0.01),
        box("ink", (0.012, 0.062, 0.012), (0.38, -0.15, 0.7), (35, 0, 0), 0, 1)]
    for bm, _ in wing:
        bmesh.ops.translate(bm, vec=(-0.035, 0, -0.09), verts=bm.verts)
    joint = (0.265, -0.15, 0.61)
    m.part("WingR", (-joint[0], *joint[1:]), [mirror(p) for p in wing])
    m.part("WingL", joint, wing)

    foot = [(0.03, 0.09), (0.05, 0.0), (0.135, -0.19), (0.07, -0.165), (0, -0.225), (-0.07, -0.165), (-0.135, -0.19),
            (-0.05, 0.0), (-0.03, 0.09)]
    for name, x in (("LegL", 0.14), ("LegR", -0.14)):
        m.part(name, (x, 0, 0.3), [
            cyl("orange", 0.036, 0.27, (x, 0, 0.17), segs=8, bev=0),
            ball("orange", 0.054, (x, 0, 0.165), segs=8, rings=6),
            plate("orange", foot, 0.05, (x, 0, 0.025), bev=0.012),
            *[box("orange", (0.03, 0.17, 0.025), (x + dx, -0.09, 0.052), (4, 0, a), 0.008, 1)
              for dx, a in ((-0.045, -28), (0, 0), (0.045, 28))]])
    # Key: shaft straight up, so it turns about its own vertical axis.
    kx, ky = 0, 0.08
    m.part("WindKey", (kx, ky, 0.76), [
        cyl("brass", 0.03, 0.17, (kx, ky, 0.835), segs=8, bev=0.005),
        cyl("brass", 0.05, 0.04, (kx, ky, 0.895), segs=10, bev=0.01),
        *both(ring("brass", 0.085, 0.029, (0.105, ky, 0.98), segs=12, sides=6, sx=1.1)),
        box("brass", (0.07, 0.055, 0.1), (kx, ky, 0.955), bev=0.014)])
    m.export()


def pigeon():
    m = Model("pigeon")
    m.part("Body", (0, 0, 0.1), [
        # Chest first, everything else follows.
        loft(["dusk", "violet", "iris"], [(0.075, 0, 0.03, 0.07, 0.08), (0.11, 0, 0.0, 0.135, 0.155), (0.2, 0, -0.025, 0.175, 0.195),
                      (0.29, 0, -0.03, 0.165, 0.18), (0.345, 0, -0.02, 0.13, 0.14), (0.385, 0, -0.01, 0.1, 0.108),
                      (0.42, 0, -0.005, 0.075, 0.08)], 14, 2.1, gaps=[0, 0, 0, 0, 1, 2]),
        loft("dusk", [(0.05, 0, 0.2, 0.13, 0.09), (0.18, 0, 0.17, 0.09, 0.055), (0.25, 0, 0.15, 0.06, 0.03)], 10, 2.4, "y"),
        *[box("dusk_dark", (0.055, 0.2, 0.025), (dx, 0.27, 0.13), (-14, 0, a), 0.008, 1)
          for dx, a in ((-0.05, 10), (0, 0), (0.05, -10))],
        *both(cyl("pink", 0.018, 0.1, (0.07, 0, 0.055), segs=6, bev=0),
              *[box("pink", (0.024, 0.1, 0.022), (0.07 + dx, -0.045, 0.011), (0, 0, a), 0.006, 1)
                for dx, a in ((-0.025, -28), (0, 0), (0.025, 28))],
              box("pink", (0.022, 0.06, 0.022), (0.07, 0.03, 0.011), bev=0.006, segs=1)),
    ])
    z, y = 0.478, -0.02
    m.part("Head", (0, -0.005, 0.38), [
        cyl("iris", 0.08, 0.05, (0, -0.008, 0.4), segs=12, bev=0.012),
        ball("dusk", (0.13, 0.128, 0.122), (0, y, z), segs=14, rings=9),
        # Beak held high, over a smirk that climbs one cheek.
        loft("ink", [(-0.245, 0, 0.004, 0.012, 0.01), (-0.19, 0, 0.004, 0.034, 0.024), (-0.1, 0, 0, 0.046, 0.036)],
             8, 2, "y", loc=(0, 0, z - 0.024)),
        ball("white", (0.036, 0.026, 0.02), (0, -0.158, z + 0.012), segs=8, rings=6),
        tube("ink", [(0.02, -0.146, z - 0.05), (0.06, -0.134, z - 0.052), (0.095, -0.108, z - 0.034), (0.108, -0.092, z - 0.01)],
             [0.007, 0.009, 0.009, 0.006], 5),
        tube("ink", [(-0.02, -0.146, z - 0.05), (-0.055, -0.136, z - 0.052)], 0.007, 5),
        # Heavy lids at half mast and a sideways look: knows something you do not.
        *both(ball("orange", 0.05, (0.064, -0.104, z + 0.036), segs=14, rings=10, smooth=True)),
        *[ball("ink", (0.021, 0.01, 0.024), (sx * 0.064 + 0.018, -0.15, z + 0.026), (0, 0, 20), 10, 6, True) for sx in (1, -1)],
        *[loft("dusk_dark", [(-0.006, 0, 0, 0.057, 0.057), (0.006, 0, 0, 0.058, 0.058), (0.03, 0, 0, 0.049, 0.049),
                             (0.047, 0, 0, 0.032, 0.032), (0.057, 0, 0, 0.012, 0.012)], 12,
               loc=(sx * 0.064, -0.104, z + 0.04 + lift), rot=(-16, sx * 8, 0)) for sx, lift in ((1, 0.012), (-1, 0.002))],
    ])
    wing = [
        loft("dusk", [(-0.15, 0, 0, 0.018, 0.045), (-0.1, 0, 0, 0.032, 0.088), (0.02, 0, -0.005, 0.034, 0.095),
                      (0.14, 0, -0.03, 0.026, 0.06), (0.25, 0, -0.055, 0.012, 0.022)], 10, 2.3, "y",
             loc=(0.178, 0.02, 0.255), rot=(-10, 6, 5)),
        *[box("dusk_dark", (0.02, 0.03, 0.13 - 0.03 * i), (0.215 + 0.001 * i, 0.055 + 0.065 * i, 0.235 - 0.022 * i),
              (-22, 6, 5), 0.006, 1) for i in range(2)]]
    joint = (0.16, -0.08, 0.29)
    m.part("WingR", (-joint[0], *joint[1:]), [mirror(p) for p in wing])
    m.part("WingL", joint, wing)
    m.export()


# ---- props with opinions ------------------------------------------------------------------------------------------

def teapot():
    m = Model("teapot")
    m.part("Body", (0, 0, 0), [
        loft("brass", [(0.03, 0, 0, 0.1, 0.1), (0.05, 0, 0, 0.13, 0.13), (0.1, 0, 0, 0.175, 0.175), (0.17, 0, 0, 0.195, 0.195),
                       (0.24, 0, 0, 0.175, 0.175), (0.29, 0, 0, 0.13, 0.13), (0.3, 0, 0, 0.125, 0.125)], 16),
        loft("walnut", [(0.158, 0, 0, 0.19, 0.19), (0.16, 0, 0, 0.2, 0.2), (0.18, 0, 0, 0.2, 0.2), (0.182, 0, 0, 0.19, 0.19)], 16),
        cyl("brass", 0.135, 0.022, (0, 0, 0.3), segs=16, bev=0.006),
        *[ball("walnut", (0.032, 0.032, 0.026), (0.1 * math.cos(a), 0.1 * math.sin(a), 0.026), segs=8, rings=6)
          for a in (0.8, 2.35, 3.93, 5.5)],
        tube("brass", [(0.15, 0, 0.13), (0.23, 0, 0.15), (0.265, 0, 0.22), (0.29, 0, 0.29), (0.335, 0, 0.32)],
             [0.055, 0.045, 0.034, 0.028, 0.034], 10, ref=(0, 1, 0)),
        cyl("walnut", 0.024, 0.008, (0.336, 0, 0.3205), (0, 56, 0), segs=10, bev=0),
        tube("walnut", [(-0.13, 0, 0.27), (-0.22, 0, 0.3), (-0.29, 0, 0.26), (-0.295, 0, 0.18), (-0.24, 0, 0.115), (-0.16, 0, 0.11)],
             [0.022, 0.026, 0.028, 0.028, 0.025, 0.022], 8, ref=(0, 1, 0)),
    ])
    m.part("Lid", (0, 0, 0.31), [
        loft("brass", [(0.31, 0, 0, 0.12, 0.12), (0.325, 0, 0, 0.12, 0.12), (0.355, 0, 0, 0.085, 0.085), (0.372, 0, 0, 0.03, 0.03)], 16),
        cyl("brass", 0.02, 0.03, (0, 0, 0.38), segs=8, bev=0),
        ball("walnut", (0.036, 0.036, 0.031), (0, 0, 0.419), segs=10, rings=7),
    ])
    m.export()


def lawn_chair():
    m = Model("lawn_chair")
    pieces = []
    w = 0.66
    lean = 0.26  # how far the back leans over its height
    seat = 0.42
    for s in (1, -1):
        x = s * w
        pieces += [
            tube("steel", [(x, -0.3, 0.03), (x, 0.3, seat + 0.0)], 0.024, 8, ref=(1, 0, 0)),
            tube("steel", [(x * 0.95, 0.34, 0.03), (x * 0.95, -0.33, 0.62)], 0.024, 8, ref=(1, 0, 0)),
            tube("steel", [(x, 0.24, seat - 0.04), (x, 0.24 + lean, 1.03)], 0.026, 8, ref=(1, 0, 0)),
            tube("steel", [(x, -0.34, seat), (x, 0.28, seat)], 0.026, 8, ref=(1, 0, 0)),
            cyl("coral", 0.036, 0.075, (x * 0.975, 0.02, 0.305), (0, 90, 0), segs=8, bev=0.008),
            box("seam", (0.1, 0.58, 0.045), (x, -0.08, 0.645), bev=0.018),
        ]
    for y, z in ((-0.3, 0.026), (0.34, 0.026), (-0.34, seat)):
        pieces.append(tube("steel", [(-w - 0.02, y, z), (w + 0.02, y, z)], 0.026, 8))
    pieces.append(tube("steel", [(-w - 0.02, 0.24 + lean, 1.03), (w + 0.02, 0.24 + lean, 1.03)], 0.028, 8))
    # Webbing: stripes run over the seat and up the back, two cross straps woven through; it sags where two would sit.
    colours = ["teal", "white", "coral", "white", "teal", "white", "coral", "white", "teal"]
    n = len(colours)
    step = 1.26 / n
    for i, mat in enumerate(colours):
        x = (i - (n - 1) / 2) * step
        sag = 0.035 * math.sin(math.pi * (i + 0.5) / n)
        path = [(-0.365, seat + 0.03), (-0.2, seat + 0.03 - sag), (0.05, seat + 0.02 - 1.5 * sag), (0.225, seat + 0.03 - sag),
                (0.3, 0.56), (0.4, 0.8), (0.24 + lean - 0.03, 1.05)]
        bm = bmesh.new()
        hw, th = step * 0.46, 0.022
        skin_rings(bm, [[(x - hw, y, z), (x + hw, y, z), (x + hw, y + (th if k > 3 else 0), z - (0 if k > 3 else th)),
                         (x - hw, y + (th if k > 3 else 0), z - (0 if k > 3 else th))] for k, (y, z) in enumerate(path)])
        pieces.append(finish(bm, mat))
        pieces.append(box(mat, (hw * 2, 0.075, 0.075), (x, 0.24 + lean, 1.03), (-20, 0, 0), 0.02, 1))
        pieces.append(box(mat, (hw * 2, 0.075, 0.075), (x, -0.34, seat), bev=0.02, segs=1))
    m.part("Chair", (0, 0, 0), pieces)
    m.export()


BUILDERS = [curator, archivist, goose, pigeon, teapot, lawn_chair]
if __name__ == "__main__":
    wanted = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    for build in BUILDERS:
        if not wanted or build.__name__ in wanted:
            build()
