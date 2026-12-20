//! Animation glTF : ajoute une rotation 360° a un GLB existant.
//! L'animation est un noeud parent "atelier3d_spin" qui tourne autour de l'axe Y (haut glTF)
//! en 6 secondes ; le maillage et ses couleurs ne sont pas modifies.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn arr<'a>(doc: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    if !doc.get(key).map(|v| v.is_array()).unwrap_or(false) {
        doc[key] = json!([]);
    }
    doc[key].as_array_mut().expect("tableau JSON")
}

fn to_le_bytes(values: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * 4);
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn pad4(bin: &mut Vec<u8>) {
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
}

fn pad_chunk(mut data: Vec<u8>, filler: u8) -> Vec<u8> {
    while data.len() % 4 != 0 {
        data.push(filler);
    }
    data
}

/// Produit `output` (GLB) a partir de `input` (GLB), avec une animation de rotation 360°.
pub fn make_animated(input: &Path, output: &Path) -> Result<Value> {
    let bytes = fs::read(input).with_context(|| format!("lecture de {}", input.display()))?;
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        bail!("{} n'est pas un fichier GLB valide", input.display());
    }
    let mut pos = 12usize;
    let mut json_chunk: Option<Vec<u8>> = None;
    let mut bin_chunk: Option<Vec<u8>> = None;
    while pos + 8 <= bytes.len() {
        let len = u32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let ctype = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]);
        let start = pos + 8;
        if start + len > bytes.len() {
            bail!("GLB tronque");
        }
        let data = bytes[start..start + len].to_vec();
        match ctype {
            0x4E4F534A => json_chunk = Some(data),
            0x004E4942 => bin_chunk = Some(data),
            _ => {}
        }
        pos = start + len;
    }
    let json_raw = json_chunk.context("chunk JSON absent dans le GLB")?;
    let mut doc: Value = serde_json::from_slice(&json_raw).context("JSON glTF invalide")?;
    let mut bin = bin_chunk.unwrap_or_default();

    // 5 cles : 0, 90, 180, 270, 360 degres (4 x 1,5 s = 6 s par tour).
    let key_step: f32 = 1.5;
    let keys = 5usize;
    let times: Vec<f32> = (0..keys).map(|i| key_step * i as f32).collect();
    let mut quats: Vec<f32> = Vec::with_capacity(keys * 4);
    for i in 0..keys {
        let angle = std::f32::consts::FRAC_PI_2 * i as f32;
        let half = angle / 2.0;
        quats.extend_from_slice(&[0.0, half.sin(), 0.0, half.cos()]);
    }

    pad4(&mut bin);
    let time_off = bin.len();
    bin.extend_from_slice(&to_le_bytes(&times));
    pad4(&mut bin);
    let rot_off = bin.len();
    bin.extend_from_slice(&to_le_bytes(&quats));
    pad4(&mut bin);
    let bin_len = bin.len();

    let view_time = arr(&mut doc, "bufferViews").len();
    arr(&mut doc, "bufferViews").push(json!({
        "buffer": 0, "byteOffset": time_off, "byteLength": times.len() * 4
    }));
    let view_rot = arr(&mut doc, "bufferViews").len();
    arr(&mut doc, "bufferViews").push(json!({
        "buffer": 0, "byteOffset": rot_off, "byteLength": quats.len() * 4
    }));

    let acc_time = arr(&mut doc, "accessors").len();
    arr(&mut doc, "accessors").push(json!({
        "bufferView": view_time, "componentType": 5126, "count": keys, "type": "SCALAR",
        "min": [0.0], "max": [key_step * (keys as f32 - 1.0)]
    }));
    let acc_rot = arr(&mut doc, "accessors").len();
    arr(&mut doc, "accessors").push(json!({
        "bufferView": view_rot, "componentType": 5126, "count": keys, "type": "VEC4"
    }));

    // Le noeud qui tourne devient le parent de tous les noeuds de la scene.
    let scene_idx = doc["scene"].as_u64().unwrap_or(0) as usize;
    let old_roots: Vec<Value> = doc["scenes"][scene_idx]["nodes"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if old_roots.is_empty() {
        bail!("le GLB ne contient aucun noeud de scene");
    }
    let spin_node = arr(&mut doc, "nodes").len();
    arr(&mut doc, "nodes").push(json!({
        "name": "atelier3d_spin",
        "children": old_roots
    }));
    doc["scenes"][scene_idx]["nodes"] = json!([spin_node]);
    arr(&mut doc, "animations").push(json!({
        "name": "rotation_360",
        "samplers": [{ "input": acc_time, "output": acc_rot, "interpolation": "LINEAR" }],
        "channels": [{ "sampler": 0, "target": { "node": spin_node, "path": "rotation" } }]
    }));

    if let Some(b) = doc["buffers"].as_array_mut().and_then(|a| a.first_mut()) {
        b["byteLength"] = json!(bin_len);
    }

    // Reconstruit le conteneur GLB.
    let json_out = pad_chunk(serde_json::to_vec(&doc)?, b' ');
    let bin_out = pad_chunk(bin, 0);
    let mut total: Vec<u8> = Vec::with_capacity(12 + 8 + json_out.len() + 8 + bin_out.len());
    let total_len = (12 + 8 + json_out.len() + 8 + bin_out.len()) as u32;
    total.extend_from_slice(b"glTF");
    total.extend_from_slice(&2u32.to_le_bytes());
    total.extend_from_slice(&total_len.to_le_bytes());
    total.extend_from_slice(&(json_out.len() as u32).to_le_bytes());
    total.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    total.extend_from_slice(&json_out);
    total.extend_from_slice(&(bin_out.len() as u32).to_le_bytes());
    total.extend_from_slice(&0x004E4942u32.to_le_bytes());
    total.extend_from_slice(&bin_out);
    fs::write(output, &total).with_context(|| format!("ecriture de {}", output.display()))?;

    Ok(json!({
        "ok": true,
        "file": "anim.glb",
        "source": input.file_name().and_then(|n| n.to_str()).unwrap_or(""),
        "animation": "rotation_360",
        "duration_s": key_step * (keys as f32 - 1.0),
        "bytes": total.len(),
    }))
}
