"""HumanForge headless converter: temporary .glb -> .fbx or .blend.

Executed by `hf_export::blender_bridge` as:

    blender --background --factory-startup --python blender_convert.py -- \
        <input.glb> <output_path> <format: fbx|blend>

Everything after the `--` separator arrives here in `sys.argv`. Any failure
prints a diagnostic to stderr and exits non-zero so the bridge can surface
`ExportError::ConversionFailed` to the UI toast.
"""

import sys

import bpy


def clear_default_scene() -> None:
    """Remove the factory-startup Cube / Light / Camera."""
    for name in ("Cube", "Light", "Camera"):
        obj = bpy.data.objects.get(name)
        if obj is not None:
            bpy.data.objects.remove(obj, do_unlink=True)


def main() -> int:
    argv = sys.argv[sys.argv.index("--") + 1 :]
    if len(argv) != 3:
        print(
            "usage: blender_convert.py <input.glb> <output_path> <format>",
            file=sys.stderr,
        )
        return 1

    input_glb, output_path, fmt = argv

    clear_default_scene()
    try:
        bpy.ops.import_scene.gltf(filepath=input_glb)
    except (RuntimeError, OSError) as error:
        print(f"glTF import failed: {error}", file=sys.stderr)
        return 1

    # Baked logo textures travel inside the .glb; pack them so .blend and
    # path_mode='COPY' .fbx exports stay self-contained.
    try:
        bpy.ops.file.pack_all()
    except RuntimeError as error:
        print(f"pack_all skipped: {error}", file=sys.stderr)

    if fmt == "blend":
        try:
            bpy.ops.wm.save_as_mainfile(filepath=output_path)
        except RuntimeError as error:
            print(f".blend save failed: {error}", file=sys.stderr)
            return 1
    elif fmt == "fbx":
        try:
            bpy.ops.export_scene.fbx(
                filepath=output_path,
                path_mode="COPY",
                embed_textures=True,
                add_leaf_bones=False,
                bake_anim=True,
                use_mesh_modifiers=True,
            )
        except RuntimeError as error:
            print(f".fbx export failed: {error}", file=sys.stderr)
            return 1
    else:
        print(f"unsupported format: {fmt}", file=sys.stderr)
        return 1

    print(f"converted {input_glb} -> {output_path} ({fmt})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
