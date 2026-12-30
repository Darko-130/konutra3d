"""Imports a GLB file into Blender and prints what arrives there."""

import json
import math
import sys

import bpy
from mathutils import Matrix

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=sys.argv[-1])

armature = next(o for o in bpy.data.objects if o.type == "ARMATURE")
skinned = [o for o in bpy.data.objects if o.type == "MESH" and o.vertex_groups]
figure = next(o for o in skinned if "body" in o.data.materials)
garments = [o for o in skinned if o != figure]


def shape_keys(o):
    return o.data.shape_keys.key_blocks[1:] if o.data.shape_keys else []


def face(name=None):
    for o in skinned:
        for key in shape_keys(o):
            key.value = float(key.name == name)
    bpy.context.view_layer.update()


# The importer would otherwise show a motion instead of the rest pose.
animations = sorted(action.name for action in bpy.data.actions)
armature.animation_data_clear()
for bone in armature.pose.bones:
    bone.matrix_basis = Matrix()


def gltf(v):
    """Blender has Z up, glTF Y."""
    return [v.x, v.z, -v.y]


def deformed(figure=figure):
    evaluated = figure.evaluated_get(bpy.context.evaluated_depsgraph_get())
    return [gltf(figure.matrix_world @ v.co) for v in evaluated.data.vertices]




rest = [gltf(figure.matrix_world @ v.co) for v in figure.data.vertices]
unposed = deformed()
garments_unposed = [deformed(o) for o in garments]
mesh = figure.data
mesh.calc_loop_triangles()
if hasattr(mesh, "calc_normals_split"):  # needed before Blender 4.1
    mesh.calc_normals_split()

faces = {}
for name in ["Blink", "Surprised", "EyeClosedLeft"]:
    face(name)
    after = deformed()
    moving = [i for i in range(len(after)) if math.dist(after[i], unposed[i]) > 1e-4]
    faces[name] = {
        "most": max(math.dist(after[i], unposed[i]) for i in moving),
        "low": min(unposed[i][1] for i in moving),
        "right": min(unposed[i][0] for i in moving),
    }
face("Neutral")
neutral = deformed()
face()

# Bend the left knee and measure what moves.
knee = armature.pose.bones["lowerleg01.L"]
knee.matrix_basis = Matrix.Rotation(math.radians(-60), 4, "X")
bpy.context.view_layer.update()
bent = deformed()


def skin_inputs(material):
    """From which kind of node pores and shine reach the material."""
    shader = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    kinds = {}
    for name in ["Normal", "Roughness"]:
        links = shader.inputs[name].links
        kinds[name] = links[0].from_node.type if links else None
    return kinds


def garment_report(o, before):
    after = deformed(o)
    images = [n.image for n in o.data.materials[0].node_tree.nodes if n.type == "TEX_IMAGE"]
    return {
        "low": min(p[1] for p in before),
        "high": max(p[1] for p in before),
        "moved": sum(math.dist(a, b) > 0.01 for a, b in zip(before, after)),
        "images": [list(i.size) for i in images],
    }


moved = [i for i in range(len(bent)) if math.dist(bent[i], unposed[i]) > 0.01]

uvs = [tuple(l.uv) for l in mesh.uv_layers[0].data]
outward = sum(
    mesh.corner_normals[l].vector.dot(t.normal) > 0
    for t in mesh.loop_triangles
    for l in t.loops
)
report = {
    "neutral": neutral,
    "faces": faces,
    "shape_keys": {o.name: len(shape_keys(o)) for o in skinned},
    "animations": animations,
    "garments": {
        o.name: garment_report(o, before) for o, before in zip(garments, garments_unposed)
    },
    "low": [min(p[a] for p in rest) for a in range(3)],
    "high": [max(p[a] for p in rest) for a in range(3)],
    "rest_error": max(math.dist(a, b) for a, b in zip(rest, unposed)),
    "triangles": len(mesh.loop_triangles),
    "textures": [
        {n.image.name: list(n.image.size) for n in m.node_tree.nodes if n.type == "TEX_IMAGE"}
        for m in mesh.materials
    ],
    "skin": skin_inputs(mesh.materials["body"]),
    "materials": [m.name for m in mesh.materials],
    "bones": {
        b.name: gltf(armature.matrix_world @ b.head_local) for b in armature.data.bones
    },
    "parents": {b.name: b.parent.name if b.parent else None for b in armature.data.bones},
    "uv_low": [min(uv[a] for uv in uvs) for a in range(2)],
    "uv_high": [max(uv[a] for uv in uvs) for a in range(2)],
    "outward_normals": outward / (3 * len(mesh.loop_triangles)),
    "scales": [list(o.scale) for o in (armature, figure)],
    "knee": gltf(armature.matrix_world @ knee.bone.head_local),
    "moved_high": max((unposed[i][1] for i in moved), default=0),
    "moved_right": min((unposed[i][0] for i in moved), default=0),
    "moved_count": len(moved),
    "foot_back": min((bent[i][2] - unposed[i][2] for i in moved), default=0),
}
print("RESULT " + json.dumps(report))
