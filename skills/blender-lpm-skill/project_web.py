#!/usr/bin/env python3
"""Web/glTF bridge for LPM palette materials.

LPM's palette material is authored for Unity URP: one BaseColor atlas, plus a
MaskMap laid out R=metallic, G=occlusion, B=unused, A=smoothness. glTF's
metallicRoughnessTexture is R=occlusion, G=roughness, B=metallic, so exporting
the Unity mask directly loses the metallic values (Blender bakes only what it
recognises). This pass builds a proper ORM image and wires it through the
Principled BSDF shape the glTF exporter understands.

Run inside Blender, normally through tools/lpm_run.py:

    python3 tools/lpm_run.py --script skills/blender-lpm-skill/project_web.py -- \
        --input _work/<asset>/<Name>.blend --object <Name> \
        --out assets/models/<name>.glb --save _work/<asset>/<Name>.web.blend

The source .blend is not modified unless --save is the same path.
"""
from __future__ import annotations

import argparse
import json
import os
import sys

import bpy


def _principled(mat):
    if not mat or not mat.use_nodes:
        return None
    for n in mat.node_tree.nodes:
        if n.type == "BSDF_PRINCIPLED":
            return n
    return None


def _mask_node(mat, mask_name):
    for n in mat.node_tree.nodes:
        if n.type == "TEX_IMAGE" and n.image and n.image.name == mask_name:
            return n
    return None


def to_web_pbr(ob, backface_culling=True):
    """Convert every LPM palette material on `ob` to a glTF-correct ORM setup.

    Idempotent: an existing <name>_ORM image is reused. Returns a report dict.
    """
    done = []
    for mat in ob.data.materials:
        bsdf = _principled(mat)
        if bsdf is None or not mat.get("lpm_mask_image"):
            continue
        base_name = mat.get("lpm_base_image")
        mask_name = mat.get("lpm_mask_image")
        mask = bpy.data.images.get(mask_name)
        if mask is None:
            raise RuntimeError(f"{mat.name}: missing image {mask_name}")

        orm_name = f"{mat.name}_ORM"
        orm = bpy.data.images.get(orm_name)
        if orm is None:
            w, h = mask.size
            src = list(mask.pixels)  # linear floats, bottom-up, RGBA
            px = [0.0] * (w * h * 4)
            for i in range(0, len(src), 4):
                metal = src[i]          # LPM mask R
                ao = src[i + 1]         # LPM mask G
                smooth = src[i + 3]     # LPM mask A
                px[i] = ao              # glTF ORM R = occlusion
                px[i + 1] = 1.0 - smooth  # glTF ORM G = roughness
                px[i + 2] = metal       # glTF ORM B = metallic
                px[i + 3] = 1.0
            orm = bpy.data.images.new(orm_name, w, h, alpha=False)
            orm.colorspace_settings.name = "Non-Color"
            orm.pixels = px
            orm.pack()
            mat["lpm_orm_image"] = orm.name

        # Drop links into the two sockets, then remove the old Unity nodes.
        nt = mat.node_tree
        for socket in (bsdf.inputs["Metallic"], bsdf.inputs["Roughness"]):
            for link in list(socket.links):
                nt.links.remove(link)

        old_mask = _mask_node(mat, mask_name)
        old_sep = None
        old_math = None
        if old_mask:
            for link in list(old_mask.outputs["Color"].links):
                if link.to_node.type == "SEPARATE_COLOR":
                    old_sep = link.to_node
            for link in list(old_mask.outputs["Alpha"].links):
                if link.to_node.type == "MATH":
                    old_math = link.to_node
            nt.nodes.remove(old_mask)
        if old_sep:
            nt.nodes.remove(old_sep)
        if old_math:
            nt.nodes.remove(old_math)

        tex = None
        for n in nt.nodes:
            if n.type == "TEX_IMAGE" and n.image == orm:
                tex = n
                break
        if tex is None:
            tex = nt.nodes.new("ShaderNodeTexImage")
            tex.image = orm
            tex.interpolation = "Closest"
            tex.label = "glTF ORM"
            tex.location = (-420, -260)
        sep = None
        for n in nt.nodes:
            if n.type == "SEPARATE_COLOR" and n.inputs["Color"].is_linked \
                    and n.inputs["Color"].links[0].from_node == tex:
                sep = n
                break
        if sep is None:
            sep = nt.nodes.new("ShaderNodeSeparateColor")
            sep.location = (-200, -260)
            nt.links.new(tex.outputs["Color"], sep.inputs["Color"])
        nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
        nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])

        mat.use_backface_culling = bool(backface_culling)
        done.append({"material": mat.name, "base": base_name, "orm": orm.name,
                     "size": list(orm.size), "culling": bool(mat.use_backface_culling)})
    if not done:
        raise RuntimeError(f"{ob.name}: no LPM palette material (lpm_mask_image) found")
    return done


def export_glb(ob, path, extra=()):
    """Export one object as a binary glTF with +Y up, applied transforms, no animation."""
    path = os.path.abspath(path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    for e in extra:
        e.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=path,
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
        export_animations=False,
        export_cameras=False,
        export_lights=False,
        export_materials="EXPORT",
        export_extras=False,
    )
    return path


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    p = argparse.ArgumentParser(description="Convert LPM palette materials to glTF PBR and export GLB")
    p.add_argument("--input", default="", help=".blend to open")
    p.add_argument("--object", default="", help="mesh name; default = first mesh")
    p.add_argument("--out", required=True, help="output .glb")
    p.add_argument("--save", default="", help="save the converted scene to this .blend")
    p.add_argument("--double-sided", action="store_true", help="keep double-sided materials")
    a = p.parse_args(argv)

    if a.input:
        bpy.ops.wm.open_mainfile(filepath=os.path.abspath(a.input))
    ob = bpy.data.objects.get(a.object) if a.object else next(
        (o for o in bpy.context.scene.objects if o.type == "MESH"), None)
    if ob is None or ob.type != "MESH":
        raise SystemExit(f"mesh not found: {a.object or '(first mesh)'}")

    done = to_web_pbr(ob, backface_culling=not a.double_sided)
    glb = export_glb(ob, a.out)
    if a.save:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.abspath(a.save), relative_remap=True)
    print("##JSON##" + json.dumps({
        "object": ob.name,
        "glb": glb,
        "bytes": os.path.getsize(glb),
        "materials": done,
        "saved": os.path.abspath(a.save) if a.save else None,
    }))


if __name__ == "__main__":
    main()
