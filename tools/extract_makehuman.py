#!/usr/bin/env python3
"""
One-time extractor that converts installed MakeHuman Community assets into
compact, self-contained binary files under f:\\generator\\assets\\makehuman\\
so HumanForge (pure Rust + Bevy) loads them natively with zero runtime dependency
on Python or MakeHuman.
"""

import json
import os
import shutil
import struct
from collections import deque
import numpy as np

MH_DATA = r"C:\Users\Vinrul\AppData\Local\makehuman-community\makehuman\data"
OUT_DIR = r"f:\generator\assets\makehuman"
PROXY_DIR = os.path.join(OUT_DIR, "proxies")
TEX_DIR = os.path.join(OUT_DIR, "textures")

# 66-Bone Mixamo Standard Skeleton (strict topological order: parent < child)
# Matches Mixamo naming (`mixamorig:*`) + individual LeftToe1..5 & RightToe1..5 children under LeftToeBase/RightToeBase.
MIXAMO_BONES = [
    # (index, mixamo_name, parent_index, source_spec)
    # source_spec: ("ge", ge_bone_name) or ("df", df_bone_name) or ("df_tail", df_bone_name) or ("origin", None)
    (0,  "Root",                      -1, ("origin", None)),
    (1,  "mixamorig:Hips",             0, ("ge", "pelvis")),
    (2,  "mixamorig:Spine",            1, ("ge", "spine_01")),
    (3,  "mixamorig:Spine1",           2, ("ge", "spine_02")),
    (4,  "mixamorig:Spine2",           3, ("ge", "spine_03")),
    (5,  "mixamorig:Neck",             4, ("ge", "neck_01")),
    (6,  "mixamorig:Head",             5, ("ge", "head")),
    (7,  "mixamorig:HeadTop_End",      6, ("ge_tail", "head")),
    (8,  "mixamorig:LeftEye",          6, ("df", "eye.L")),
    (9,  "mixamorig:RightEye",         6, ("df", "eye.R")),

    (10, "mixamorig:LeftShoulder",     4, ("ge", "clavicle_l")),
    (11, "mixamorig:LeftArm",         10, ("ge", "upperarm_l")),
    (12, "mixamorig:LeftForeArm",     11, ("ge", "lowerarm_l")),
    (13, "mixamorig:LeftHand",        12, ("ge", "hand_l")),
    (14, "mixamorig:LeftHandThumb1",  13, ("ge", "thumb_01_l")),
    (15, "mixamorig:LeftHandThumb2",  14, ("ge", "thumb_02_l")),
    (16, "mixamorig:LeftHandThumb3",  15, ("ge", "thumb_03_l")),
    (17, "mixamorig:LeftHandIndex1",  13, ("ge", "index_01_l")),
    (18, "mixamorig:LeftHandIndex2",  17, ("ge", "index_02_l")),
    (19, "mixamorig:LeftHandIndex3",  18, ("ge", "index_03_l")),
    (20, "mixamorig:LeftHandMiddle1", 13, ("ge", "middle_01_l")),
    (21, "mixamorig:LeftHandMiddle2", 20, ("ge", "middle_02_l")),
    (22, "mixamorig:LeftHandMiddle3", 21, ("ge", "middle_03_l")),
    (23, "mixamorig:LeftHandRing1",   13, ("ge", "ring_01_l")),
    (24, "mixamorig:LeftHandRing2",   23, ("ge", "ring_02_l")),
    (25, "mixamorig:LeftHandRing3",   24, ("ge", "ring_03_l")),
    (26, "mixamorig:LeftHandPinky1",  13, ("ge", "pinky_01_l")),
    (27, "mixamorig:LeftHandPinky2",  26, ("ge", "pinky_02_l")),
    (28, "mixamorig:LeftHandPinky3",  27, ("ge", "pinky_03_l")),

    (29, "mixamorig:RightShoulder",    4, ("ge", "clavicle_r")),
    (30, "mixamorig:RightArm",        29, ("ge", "upperarm_r")),
    (31, "mixamorig:RightForeArm",    30, ("ge", "lowerarm_r")),
    (32, "mixamorig:RightHand",       31, ("ge", "hand_r")),
    (33, "mixamorig:RightHandThumb1", 32, ("ge", "thumb_01_r")),
    (34, "mixamorig:RightHandThumb2", 33, ("ge", "thumb_02_r")),
    (35, "mixamorig:RightHandThumb3", 34, ("ge", "thumb_03_r")),
    (36, "mixamorig:RightHandIndex1", 32, ("ge", "index_01_r")),
    (37, "mixamorig:RightHandIndex2", 36, ("ge", "index_02_r")),
    (38, "mixamorig:RightHandIndex3", 37, ("ge", "index_03_r")),
    (39, "mixamorig:RightHandMiddle1",32, ("ge", "middle_01_r")),
    (40, "mixamorig:RightHandMiddle2",39, ("ge", "middle_02_r")),
    (41, "mixamorig:RightHandMiddle3",40, ("ge", "middle_03_r")),
    (42, "mixamorig:RightHandRing1",  32, ("ge", "ring_01_r")),
    (43, "mixamorig:RightHandRing2",  42, ("ge", "ring_02_r")),
    (44, "mixamorig:RightHandRing3",  43, ("ge", "ring_03_r")),
    (45, "mixamorig:RightHandPinky1", 32, ("ge", "pinky_01_r")),
    (46, "mixamorig:RightHandPinky2", 45, ("ge", "pinky_02_r")),
    (47, "mixamorig:RightHandPinky3", 46, ("ge", "pinky_03_r")),

    (48, "mixamorig:LeftUpLeg",        1, ("ge", "thigh_l")),
    (49, "mixamorig:LeftLeg",         48, ("ge", "calf_l")),
    (50, "mixamorig:LeftFoot",        49, ("ge", "foot_l")),
    (51, "mixamorig:LeftToeBase",     50, ("ge", "ball_l")),
    (52, "mixamorig:LeftToe1",        51, ("df", "toe1-1.L")),
    (53, "mixamorig:LeftToe2",        51, ("df", "toe2-1.L")),
    (54, "mixamorig:LeftToe3",        51, ("df", "toe3-1.L")),
    (55, "mixamorig:LeftToe4",        51, ("df", "toe4-1.L")),
    (56, "mixamorig:LeftToe5",        51, ("df", "toe5-1.L")),

    (57, "mixamorig:RightUpLeg",       1, ("ge", "thigh_r")),
    (58, "mixamorig:RightLeg",        57, ("ge", "calf_r")),
    (59, "mixamorig:RightFoot",       58, ("ge", "foot_r")),
    (60, "mixamorig:RightToeBase",    59, ("ge", "ball_r")),
    (61, "mixamorig:RightToe1",       60, ("df", "toe1-1.R")),
    (62, "mixamorig:RightToe2",       60, ("df", "toe2-1.R")),
    (63, "mixamorig:RightToe3",       60, ("df", "toe3-1.R")),
    (64, "mixamorig:RightToe4",       60, ("df", "toe4-1.R")),
    (65, "mixamorig:RightToe5",       60, ("df", "toe5-1.R")),
]


def ensure_dirs():
    os.makedirs(PROXY_DIR, exist_ok=True)
    os.makedirs(TEX_DIR, exist_ok=True)


def build_base_and_rig():
    base = np.load(os.path.join(MH_DATA, "3dobjs", "base.npz"), allow_pickle=True)
    coord = base["coord"].astype(np.float32) * 0.1  # decimeters -> meters
    uvs = base["texco"].astype(np.float32).copy()
    uvs[:, 1] = 1.0 - uvs[:, 1]  # OpenGL bottom-up -> glTF/Bevy top-down

    body_mask = base["group"] == 0
    body_fvert = base["fvert"][body_mask].astype(np.uint32)
    body_fuvs = base["fuvs"][body_mask].astype(np.uint32)

    body_verts_unique = np.unique(body_fvert)
    min_y = float(coord[body_verts_unique, 1].min())
    coord[:, 1] -= min_y  # Ground feet at Y = 0.0

    with open(os.path.join(MH_DATA, "rigs", "game_engine.mhskel")) as f:
        ge = json.load(f)
    with open(os.path.join(MH_DATA, "rigs", "default.mhskel")) as f:
        df = json.load(f)
    with open(os.path.join(MH_DATA, "rigs", "default_weights.mhw")) as f:
        mhw = json.load(f)["weights"]

    # Map every MakeHuman default_weights bone name -> Mixamo bone index (0..65)
    mhw_to_mixamo = {}
    ge_name_to_idx = {}
    for idx, _mname, _parent, (src, sname) in MIXAMO_BONES:
        if src == "ge":
            ge_name_to_idx[sname] = idx

    for ge_bone, binfo in ge["bones"].items():
        if ge_bone not in ge_name_to_idx:
            continue
        midx = ge_name_to_idx[ge_bone]
        refs = binfo.get("weights_reference") or binfo.get("reference") or []
        for r in refs:
            mhw_to_mixamo[r] = midx

    # Override individual toes so LeftToe1..5 & RightToe1..5 own their respective toe weights!
    for toe_num in range(1, 6):
        l_idx = 51 + toe_num
        r_idx = 60 + toe_num
        for seg in range(1, 4):
            mhw_to_mixamo[f"toe{toe_num}-{seg}.L"] = l_idx
            mhw_to_mixamo[f"toe{toe_num}-{seg}.R"] = r_idx

    # Map remaining facial & chest weights cleanly
    mhw_to_mixamo["breast.L"] = 4  # Spine2
    mhw_to_mixamo["breast.R"] = 4  # Spine2
    mhw_to_mixamo["eye.L"] = 8     # LeftEye
    mhw_to_mixamo["eye.R"] = 9     # RightEye
    for k in mhw.keys():
        if k not in mhw_to_mixamo:
            mhw_to_mixamo[k] = 6   # Head (jaw, tongue, lips, eyelids, facial)

    # Resolve bone head vertex lists & default positions
    bone_head_verts = []
    bone_positions = np.zeros((len(MIXAMO_BONES), 3), dtype=np.float32)
    for idx, mname, parent, (src, sname) in MIXAMO_BONES:
        if src == "origin":
            vlist = []
            pos = np.array([0.0, 0.0, 0.0], dtype=np.float32)
        elif src == "ge":
            jname = ge["bones"][sname]["head"]
            vlist = [int(v) for v in ge["joints"][jname]]
            pos = coord[vlist].mean(axis=0)
        elif src == "ge_tail":
            jname = ge["bones"][sname]["tail"]
            vlist = [int(v) for v in ge["joints"][jname]]
            pos = coord[vlist].mean(axis=0)
        elif src == "df":
            jname = df["bones"][sname]["head"]
            vlist = [int(v) for v in df["joints"][jname]]
            pos = coord[vlist].mean(axis=0)
        else:
            raise ValueError(src)
        bone_head_verts.append(vlist)
        bone_positions[idx] = pos

    # Accumulate per-vertex weights across all 19,158 base vertices
    num_verts = len(coord)
    per_vert = [{} for _ in range(num_verts)]
    for mhw_bone, entries in mhw.items():
        midx = mhw_to_mixamo[mhw_bone]
        for v_idx, weight in entries:
            v_idx = int(v_idx)
            weight = float(weight)
            if 0 <= v_idx < num_verts and weight > 1e-6:
                per_vert[v_idx][midx] = per_vert[v_idx].get(midx, 0.0) + weight

    joints_arr = np.zeros((num_verts, 4), dtype=np.uint16)
    weights_arr = np.zeros((num_verts, 4), dtype=np.float32)
    fallback_count = 0
    for v_idx in range(num_verts):
        items = sorted(per_vert[v_idx].items(), key=lambda kv: -kv[1])[:4]
        total = sum(w for _, w in items)
        if total > 1e-6:
            for slot, (b_idx, w) in enumerate(items):
                joints_arr[v_idx, slot] = b_idx
                weights_arr[v_idx, slot] = w / total
        else:
            # Nearest bone (skipping Root=0 and end effectors)
            dists = np.linalg.norm(bone_positions[1:] - coord[v_idx], axis=1)
            nearest = int(np.argmin(dists)) + 1
            joints_arr[v_idx, 0] = nearest
            weights_arr[v_idx, 0] = 1.0
            fallback_count += 1

    out_path = os.path.join(OUT_DIR, "base_body.hmb")
    with open(out_path, "wb") as f:
        f.write(b"HFBM")
        f.write(struct.pack("<I", 1))
        f.write(struct.pack("<III", num_verts, len(uvs), len(body_fvert)))
        f.write(coord.tobytes())
        f.write(uvs.tobytes())
        f.write(body_fvert.tobytes())
        f.write(body_fuvs.tobytes())
        f.write(joints_arr.tobytes())
        f.write(weights_arr.tobytes())
        f.write(struct.pack("<I", len(MIXAMO_BONES)))
        for idx, mname, parent, _ in MIXAMO_BONES:
            nb = mname.encode("utf-8")
            vlist = bone_head_verts[idx]
            f.write(struct.pack("<H", len(nb)))
            f.write(nb)
            f.write(struct.pack("<iH", parent, len(vlist)))
            if vlist:
                f.write(np.asarray(vlist, dtype=np.uint32).tobytes())

    print(
        f"Wrote base_body.hmb: {num_verts} base verts, {len(body_fvert)} body quads, "
        f"{len(MIXAMO_BONES)} Mixamo bones, {fallback_count} fallback helper verts, "
        f"{os.path.getsize(out_path)/1024:.1f} KB"
    )
    return min_y


def build_targets():
    t = np.load(os.path.join(MH_DATA, "targets.npz"), allow_pickle=True)
    full_cats = {
        "nose",
        "head",
        "eyes",
        "eyebrows",
        "ears",
        "mouth",
        "cheek",
        "chin",
        "forehead",
        "neck",
        "torso",
        "bodyshapes",
        "hip",
        "stomach",
        "buttocks",
    }

    names = []
    for k in t.files:
        if not k.endswith(".index"):
            continue
        short = k[len("targets/"):-6] if k.startswith("targets/") else k[:-6]
        parts = short.split("/")
        cat = parts[0]
        keep = False
        if cat in full_cats:
            keep = True
        elif cat == "macrodetails":
            # Keep all 96 macro/root targets (universal age/gender/muscle/weight + ethnicities)
            # plus averagemuscle-averageweight height targets.
            if len(parts) == 2:
                keep = True
            elif parts[1] == "height" and "averagemuscle-averageweight" in parts[2]:
                keep = True
        elif cat == "armslegs":
            if any(w in short for w in ["upperarm-scale", "lowerarm-scale", "upperleg-scale", "lowerleg-scale", "shoulder", "arms-scale", "legs-scale", "upperarm-muscle", "upperleg-muscle", "lowerleg-muscle", "upperarm-fat", "upperleg-fat"]):
                keep = True
        if keep:
            names.append((short, k, k[:-6] + ".vector"))
    names.sort()

    out_path = os.path.join(OUT_DIR, "targets.hmt")
    total_entries = 0
    with open(out_path, "wb") as f:
        f.write(b"HFMT")
        f.write(struct.pack("<II", 1, len(names)))
        for short, idx_k, vec_k in names:
            indices = t[idx_k].astype(np.uint32).reshape(-1)
            # targets.npz stores int16 fixed-point decimeters * 1000 -> * 1e-4 gives meters
            vectors = (t[vec_k].astype(np.float32) * 1.0e-4).reshape(-1, 3)
            mag = np.linalg.norm(vectors, axis=1)
            keep_m = mag > 1e-6
            indices = indices[keep_m]
            vectors = vectors[keep_m]
            nb = short.encode("utf-8")
            f.write(struct.pack("<H", len(nb)))
            f.write(nb)
            f.write(struct.pack("<I", len(indices)))
            if len(indices) > 0:
                f.write(indices.tobytes())
                f.write(vectors.tobytes())
            total_entries += len(indices)

    print(
        f"Wrote targets.hmt: {len(names)} targets, {total_entries} sparse deltas, "
        f"{os.path.getsize(out_path)/(1024*1024):.2f} MB"
    )


def split_components(fvert, coord):
    n = len(coord)
    adj = [[] for _ in range(n)]
    for face in fvert:
        vs = [int(x) for x in face if x < n]
        for i in range(len(vs)):
            a, b = vs[i], vs[(i + 1) % len(vs)]
            adj[a].append(b)
            adj[b].append(a)
    vis = [-1] * n
    comp_verts = []
    for i in range(n):
        if vis[i] != -1 or not adj[i]:
            continue
        cid = len(comp_verts)
        q = deque([i])
        vis[i] = cid
        verts = []
        while q:
            u = q.popleft()
            verts.append(u)
            for v in adj[u]:
                if vis[v] == -1:
                    vis[v] = cid
                    q.append(v)
        comp_verts.append(verts)
    return vis, comp_verts


def write_proxy(out_id, npz_path, mhpxy_path, tex_rel_dst, face_mask=None, delete_y_range=None, base_coord_y=None):
    mesh = np.load(npz_path, allow_pickle=True)
    pxy = np.load(mhpxy_path, allow_pickle=True)

    fvert = mesh["fvert"].astype(np.uint32)
    fuvs = mesh["fuvs"].astype(np.uint32)
    uvs = mesh["texco"].astype(np.float32).copy()
    uvs[:, 1] = 1.0 - uvs[:, 1]

    num_ref = int(pxy["num_refverts"]) if "num_refverts" in pxy else 3
    raw_ref = pxy["ref_vIdxs"].astype(np.uint32)
    raw_w = pxy["weights"].astype(np.float32)
    if num_ref == 1 or raw_ref.ndim == 1:
        n = len(raw_ref)
        ref_vidxs = np.stack([raw_ref, raw_ref, raw_ref], axis=1)
        ref_weights = np.zeros((n, 3), dtype=np.float32)
        ref_weights[:, 0] = 1.0
        offsets = np.zeros((n, 3), dtype=np.float32)
    else:
        ref_vidxs = raw_ref.reshape(-1, 3)
        ref_weights = raw_w.reshape(-1, 3)
        offsets = pxy["offsets"].astype(np.float32).reshape(-1, 3) * 0.1  # dm -> meters

    tmat_scale_idx = np.zeros(6, dtype=np.uint32)
    tmat_scale = np.ones(3, dtype=np.float32)
    if "tmat_scale_idx" in pxy and len(pxy["tmat_scale_idx"]) == 6:
        tmat_scale_idx = pxy["tmat_scale_idx"].astype(np.uint32)
        tmat_scale = pxy["tmat_scale"].astype(np.float32) * 0.1  # dm -> meters

    if face_mask is not None:
        fvert = fvert[face_mask]
        fuvs = fuvs[face_mask]
        used = np.unique(fvert)
        remap = np.full(len(ref_vidxs), -1, dtype=np.int32)
        remap[used] = np.arange(len(used), dtype=np.int32)
        fvert = remap[fvert].astype(np.uint32)
        ref_vidxs = ref_vidxs[used]
        ref_weights = ref_weights[used]
        offsets = offsets[used]

    delete_verts = np.array([], dtype=np.uint32)
    if "deleteVerts" in pxy:
        dv = np.where(pxy["deleteVerts"].astype(bool))[0].astype(np.uint32)
        if delete_y_range is not None and base_coord_y is not None:
            ylo, yhi = delete_y_range
            keep = (base_coord_y[dv] >= ylo) & (base_coord_y[dv] <= yhi)
            dv = dv[keep]
        delete_verts = dv

    out_path = os.path.join(PROXY_DIR, f"{out_id}.hmp")
    tex_bytes = tex_rel_dst.encode("utf-8")
    with open(out_path, "wb") as f:
        f.write(b"HFPM")
        f.write(struct.pack("<I", 1))
        f.write(struct.pack("<III", len(ref_vidxs), len(uvs), len(fvert)))
        f.write(uvs.tobytes())
        f.write(fvert.tobytes())
        f.write(fuvs.tobytes())
        f.write(tmat_scale_idx.tobytes())
        f.write(tmat_scale.tobytes())
        f.write(ref_vidxs.tobytes())
        f.write(ref_weights.tobytes())
        f.write(offsets.tobytes())
        f.write(struct.pack("<I", len(delete_verts)))
        if len(delete_verts) > 0:
            f.write(delete_verts.tobytes())
        f.write(struct.pack("<H", len(tex_bytes)))
        f.write(tex_bytes)

    return len(ref_vidxs), len(fvert), len(delete_verts)


def copy_tex(src_rel, dst_name):
    src = os.path.join(MH_DATA, src_rel)
    dst = os.path.join(TEX_DIR, dst_name)
    if os.path.exists(src):
        shutil.copy2(src, dst)
        return dst_name
    print(f"  WARNING: missing texture {src}")
    return ""


def build_proxies_and_textures():
    base = np.load(os.path.join(MH_DATA, "3dobjs", "base.npz"), allow_pickle=True)
    base_y = base["coord"][:, 1].astype(np.float32)  # original dm coords for filtering deleteVerts

    # 1. Skins
    skins = [
        ("skins/textures/young_lightskinned_male_diffuse.png", "skin_young_male.png"),
        ("skins/textures/young_lightskinned_female_diffuse.png", "skin_young_female.png"),
        ("skins/textures/middleage_lightskinned_male_diffuse.png", "skin_middle_male.png"),
        ("skins/textures/middleage_lightskinned_female_diffuse.png", "skin_middle_female.png"),
        ("skins/textures/old_lightskinned_male_diffuse.png", "skin_old_male.png"),
        ("skins/textures/old_lightskinned_female_diffuse.png", "skin_old_female.png"),
    ]
    for src, dst in skins:
        copy_tex(src, dst)

    # 2. Eyes
    copy_tex("eyes/materials/grey_eye.png", "eye_grey.png")
    copy_tex("eyes/materials/brown_eye.png", "eye_brown.png")
    copy_tex("eyes/materials/blue_eye.png", "eye_blue.png")
    copy_tex("eyes/materials/green_eye.png", "eye_green.png")
    write_proxy(
        "eyes_lowpoly",
        os.path.join(MH_DATA, "eyes", "low-poly", "low-poly.npz"),
        os.path.join(MH_DATA, "eyes", "low-poly", "low-poly.mhpxy"),
        "eye_grey.png",
    )

    # 3. Eyebrows (6 curated presets)
    for i in range(1, 7):
        eb = f"eyebrow00{i}"
        tex = copy_tex(f"eyebrows/{eb}/{eb}.png", f"{eb}.png")
        write_proxy(
            eb,
            os.path.join(MH_DATA, "eyebrows", eb, f"{eb}.npz"),
            os.path.join(MH_DATA, "eyebrows", eb, f"{eb}.mhpxy"),
            tex,
        )

    # 4. Hair (all 10 MakeHuman hair assets)
    hair_list = [
        ("afro01", "afro_diffuse.png"),
        ("bob01", "bob01_diffuse.png"),
        ("bob02", "bob02_diffuse.png"),
        ("braid01", "braid01_diffuse.png"),
        ("long01", "long01_diffuse.png"),
        ("ponytail01", "ponytail01_diffuse.png"),
        ("short01", "short01_diffuse.png"),
        ("short02", "short02_diffuse.png"),
        ("short03", "short03_diffuse.png"),
        ("short04", "short04_diffuse.png"),
    ]
    for hname, htex in hair_list:
        tex = copy_tex(f"hair/{hname}/{htex}", f"hair_{hname}.png")
        nv, nf, _ = write_proxy(
            f"hair_{hname}",
            os.path.join(MH_DATA, "hair", hname, f"{hname}.npz"),
            os.path.join(MH_DATA, "hair", hname, f"{hname}.mhpxy"),
            tex,
        )
        print(f"  hair_{hname:12s}: {nv:4d} verts, {nf:4d} faces")

    # 5. Clothes split into clean modular Tops & Bottoms
    suit_splits = [
        # (suit_name, top_id_or_None, bottom_id_or_None, split_y_threshold_dm)
        ("male_casualsuit04",   "top_tshirt",        None,                    1.5),
        ("female_casualsuit01", "top_shirt_short",   None,                    0.6),
        ("male_casualsuit03",   "top_shirt_long",    None,                    1.4),
        ("male_casualsuit06",   "top_tactical",      "bottom_tactical",       1.3),
        ("male_elegantsuit01",  "top_jacket_formal", "bottom_trousers_formal",1.4),
        ("male_casualsuit02",   "top_batik_korpri",  "bottom_jeans",          1.3),
        ("male_casualsuit05",   "top_vest_shirt",    None,                    1.3),
        ("female_elegantsuit01","top_blouse",        "bottom_skirt_knee",     0.8),
        ("female_casualsuit02", None,                "bottom_shorts",         0.6),
        ("female_sportsuit01",  "top_sport",         "bottom_leggings",       1.5),
    ]

    for suit, top_id, bot_id, y_split in suit_splits:
        npz_p = os.path.join(MH_DATA, "clothes", suit, f"{suit}.npz")
        pxy_p = os.path.join(MH_DATA, "clothes", suit, f"{suit}.mhpxy")
        tex = copy_tex(f"clothes/{suit}/{suit}_diffuse.png", f"cloth_{suit}.png")
        mesh = np.load(npz_p, allow_pickle=True)
        coord = mesh["coord"]
        fvert = mesh["fvert"]
        vis, comp_verts = split_components(fvert, coord)

        # Classify each connected component as top or bottom by its vertical midpoint
        comp_is_top = []
        for verts in comp_verts:
            ys = coord[verts, 1]
            mid_y = 0.5 * (float(ys.min()) + float(ys.max()))
            comp_is_top.append(mid_y >= y_split)

        face_top = np.array([comp_is_top[vis[int(f[0])]] for f in fvert], dtype=bool)
        if top_id:
            nv, nf, nd = write_proxy(
                top_id, npz_p, pxy_p, tex,
                face_mask=face_top,
                delete_y_range=(y_split - 0.8, 10.0),
                base_coord_y=base_y,
            )
            print(f"  {top_id:22s}: {nv:4d} verts, {nf:4d} faces, {nd:4d} delVerts")
        if bot_id:
            nv, nf, nd = write_proxy(
                bot_id, npz_p, pxy_p, tex,
                face_mask=~face_top,
                delete_y_range=(-10.0, y_split + 0.3),
                base_coord_y=base_y,
            )
            print(f"  {bot_id:22s}: {nv:4d} verts, {nf:4d} faces, {nd:4d} delVerts")

    # 6. Shoes (shoes01..06)
    for i in range(1, 7):
        sn = f"shoes0{i}"
        tex = copy_tex(f"clothes/{sn}/{sn}_diffuse.png", f"{sn}.png")
        nv, nf, nd = write_proxy(
            sn,
            os.path.join(MH_DATA, "clothes", sn, f"{sn}.npz"),
            os.path.join(MH_DATA, "clothes", sn, f"{sn}.mhpxy"),
            tex,
        )
        print(f"  {sn:22s}: {nv:4d} verts, {nf:4d} faces, {nd:4d} delVerts")

    # 7. Hat (fedora01)
    ftex = copy_tex("clothes/fedora01/materials/fedora_texture.png", "fedora.png")
    nv, nf, nd = write_proxy(
        "hat_fedora",
        os.path.join(MH_DATA, "clothes", "fedora01", "fedora.npz"),
        os.path.join(MH_DATA, "clothes", "fedora01", "fedora.mhpxy"),
        ftex,
    )
    print(f"  {'hat_fedora':22s}: {nv:4d} verts, {nf:4d} faces, {nd:4d} delVerts")

    # 8. CC0 Low-Poly Body Topologies (male1591 & female1605, ~3,140–3,168 tris uncut)
    for out_id, src_name in [
        ("body_low_male", "male1591"),
        ("body_low_female", "female1605"),
    ]:
        nv, nf, nd = write_proxy(
            out_id,
            os.path.join(MH_DATA, "proxymeshes", src_name, f"{src_name}.npz"),
            os.path.join(MH_DATA, "proxymeshes", src_name, f"{src_name}.mhpxy"),
            "skin_young_male.png" if "male" in out_id else "skin_young_female.png",
        )
        print(f"  {out_id:22s}: {nv:4d} verts, {nf:4d} faces, {nd:4d} delVerts")


if __name__ == "__main__":
    ensure_dirs()
    build_base_and_rig()
    build_targets()
    build_proxies_and_textures()
    print("DONE extracting MakeHuman assets to", OUT_DIR)
