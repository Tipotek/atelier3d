#!/usr/bin/env python3
"""Backend 3D local TripoSR sur processeur (image -> GLB).

Usage : python3 tools/triposr_cpu.py IMAGE.png SORTIE.glb [resolution]

Variables :
  ATELIER_TRIPOSR_DIR  dossier contenant le depot TripoSR clone et ckpt/
                       (model.ckpt + config.yaml). Defaut : /tmp/triposr
  ATELIER_TRIPOSR_RES  resolution du maillage (48 = rapide, 96 = correct, 256 = net)

Dependances : torch (version CPU), transformers, trimesh, scikit-image,
omegaconf, einops, pillow, numpy.
Le script adapte le depot TripoSR aux versions recentes de transformers
(noms des poids DINOv2) et remplace torchmcubes par scikit-image.
"""
import os
import sys
import types
import time

# Modules non utilises sur ce chemin (TripoSR les importe quand meme).
for _name in ["rembg", "imageio", "xatlas", "moderngl"]:
    sys.modules.setdefault(_name, types.ModuleType(_name))

TSR_DIR = os.environ.get("ATELIER_TRIPOSR_DIR", "/tmp/triposr")
sys.path.insert(0, TSR_DIR)

import numpy as np  # noqa: E402
import torch  # noqa: E402
import trimesh  # noqa: E402
import torch.nn as nn  # noqa: E402
from PIL import Image  # noqa: E402
from omegaconf import OmegaConf  # noqa: E402

torch.set_num_threads(int(os.environ.get("ATELIER_TRIPOSR_THREADS", "2")))

IMG = sys.argv[1]
OUT = sys.argv[2]
RES = int(sys.argv[3]) if len(sys.argv) > 3 else 96
t0 = time.time()


def log(msg):
    print(f"[triposr] {msg} ({round(time.time() - t0)} s)", flush=True)


def map_key(k):
    """Anciens noms DINOv2 (transformers 4.35) -> nouveaux noms."""
    k = k.replace(".encoder.layer.", ".layers.")
    k = k.replace(".attention.attention.key.", ".attention.k_proj.")
    k = k.replace(".attention.attention.query.", ".attention.q_proj.")
    k = k.replace(".attention.attention.value.", ".attention.v_proj.")
    k = k.replace(".attention.output.dense.", ".attention.o_proj.")
    k = k.replace(".intermediate.dense.", ".mlp.fc1.")
    k = k.replace(".output.dense.", ".mlp.fc2.")
    return k


def load_model():
    from tsr.system import TSR

    cfg = OmegaConf.load(os.path.join(TSR_DIR, "ckpt", "config.yaml"))
    OmegaConf.resolve(cfg)
    ckpt = torch.load(
        os.path.join(TSR_DIR, "ckpt", "model.ckpt"), map_location="cpu", weights_only=False
    )
    ckpt = {map_key(k): v for k, v in ckpt.items()}
    log("checkpoint lu")
    # Construction sur "meta" pour eviter une deuxieme copie des poids en RAM.
    with torch.device("meta"):
        model = TSR(cfg)
    model.load_state_dict(ckpt, strict=True, assign=True)
    del ckpt
    for name, b in list(model.named_buffers()):
        if b.is_meta:
            if name == "image_tokenizer.image_mean":
                val = torch.tensor([0.485, 0.456, 0.406], dtype=b.dtype).view(b.shape)
            elif name == "image_tokenizer.image_std":
                val = torch.tensor([0.229, 0.224, 0.225], dtype=b.dtype).view(b.shape)
            else:
                val = torch.zeros(b.shape, dtype=b.dtype)
            mod = model
            parts = name.split(".")
            for part in parts[:-1]:
                mod = getattr(mod, part)
            mod.register_buffer(parts[-1], val)
    model.renderer.set_chunk_size(int(os.environ.get("ATELIER_TRIPOSR_CHUNK", "16384")))
    model.to("cpu")
    model.eval()
    log("modele charge")
    return model


def prepare_image(path):
    """Detache l'objet du fond uni, recadre, composite sur gris 0.5."""
    from skimage import measure as skm
    from skimage.morphology import dilation, disk

    im = Image.open(path).convert("RGB")
    arr = np.asarray(im).astype(np.float32)
    # L'objet est colore (renard orange, poitrail creme), le fond et l'ombre
    # sont gris : le masque se base sur la saturation (chroma).
    chroma = arr.max(axis=2) - arr.min(axis=2)
    mask_bool = chroma > 18
    lab = skm.label(mask_bool)
    if lab.max() > 0:
        sizes = np.bincount(lab.ravel())
        sizes[0] = 0
        mask_bool = lab == int(sizes.argmax())
    mask_bool = dilation(mask_bool, disk(3))
    mask = (mask_bool.astype(np.uint8)) * 255
    a = mask.astype(np.float32)[:, :, None] / 255.0
    comp = arr * a + (1 - a) * 127.5
    ys, xs = np.where(mask > 0)
    if len(ys) == 0:
        return im.resize((512, 512), Image.LANCZOS)
    y0, y1, x0, x1 = ys.min(), ys.max(), xs.min(), xs.max()
    cy, cx = (y0 + y1) // 2, (x0 + x1) // 2
    side = max(int(max(y1 - y0, x1 - x0) / 0.85), 16)
    half = side // 2
    canvas = np.full((side, side, 3), 127.5, dtype=np.float32)
    sy0, sx0 = cy - half, cx - half
    cy0, cx0 = max(0, sy0), max(0, sx0)
    cy1, cx1 = min(arr.shape[0], sy0 + side), min(arr.shape[1], sx0 + side)
    canvas[cy0 - sy0:cy1 - sy0, cx0 - sx0:cx1 - sx0] = comp[cy0:cy1, cx0:cx1]
    return Image.fromarray(np.clip(canvas, 0, 255).astype(np.uint8)).resize(
        (512, 512), Image.LANCZOS
    )


model = load_model()
image = prepare_image(IMG)
log("image prete")
with torch.no_grad():
    scene_codes = model([image], device="cpu")
log("scene code calcule")
meshes = model.extract_mesh(scene_codes, True, resolution=RES, threshold=25.0)
mesh = meshes[0]
# TripoSR sort le modele couche (axe X = hauteur) : on le redresse (Z up -> Y up).
import math

mesh.apply_transform(trimesh.transformations.rotation_matrix(math.pi / 2, [0, 0, 1]))
log(f"maillage : {len(mesh.vertices)} sommets, {len(mesh.faces)} faces")
mesh.export(OUT)
log(f"exporte {OUT} ({os.path.getsize(OUT)} octets)")
