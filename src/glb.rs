//! Generateur GLB minimal (cube) pour le backend mock.

fn pad4(v: &mut Vec<u8>, fill: u8) {
    while v.len() % 4 != 0 {
        v.push(fill);
    }
}

fn f32_bytes(values: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(values.len() * 4);
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Cube de 1 unite, centre sur l'origine, avec des aretes marquees.
pub fn mock_cube() -> Vec<u8> {
    let positions: [f32; 24] = [
        -0.5, -0.5, -0.5, 0.5, -0.5, -0.5, 0.5, 0.5, -0.5, -0.5, 0.5, -0.5, // face avant
        -0.5, -0.5, 0.5, 0.5, -0.5, 0.5, 0.5, 0.5, 0.5, -0.5, 0.5, 0.5, // face arriere
    ];
    let indices: [u16; 36] = [
        0, 2, 1, 0, 3, 2, // avant
        4, 5, 6, 4, 6, 7, // arriere
        0, 1, 5, 0, 5, 4, // bas
        3, 7, 6, 3, 6, 2, // haut
        0, 4, 7, 0, 7, 3, // gauche
        1, 2, 6, 1, 6, 5, // droite
    ];
    let mut bin = f32_bytes(&positions);
    let idx_offset = bin.len();
    let mut idx_bytes = Vec::with_capacity(indices.len() * 2);
    for i in indices {
        idx_bytes.extend_from_slice(&i.to_le_bytes());
    }
    bin.extend_from_slice(&idx_bytes);
    pad4(&mut bin, 0);

    let json = serde_json::json!({
        "asset": { "version": "2.0", "generator": "atelier3d mock" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{
            "name": "mock_cube",
            "primitives": [{
                "attributes": { "POSITION": 0 },
                "indices": 1,
                "material": 0
            }]
        }],
        "materials": [{
            "name": "mock_gold",
            "pbrMetallicRoughness": {
                "baseColorFactor": [0.85, 0.62, 0.25, 1.0],
                "metallicFactor": 0.4,
                "roughnessFactor": 0.5
            }
        }],
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": idx_offset, "target": 34962 },
            { "buffer": 0, "byteOffset": idx_offset, "byteLength": indices.len() * 2, "target": 34963 }
        ],
        "accessors": [
            {
                "bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3",
                "min": [-0.5, -0.5, -0.5], "max": [0.5, 0.5, 0.5]
            },
            { "bufferView": 1, "componentType": 5123, "count": 36, "type": "SCALAR" }
        ]
    });
    let mut json_bytes = serde_json::to_vec(&json).expect("json");
    pad4(&mut json_bytes, b' ');

    let mut glb = Vec::new();
    let total = 12 + 8 + json_bytes.len() + 8 + bin.len();
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"BIN\0");
    glb.extend_from_slice(&bin);
    glb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glb_is_valid_container() {
        let glb = mock_cube();
        assert_eq!(&glb[..4], b"glTF");
        let total = u32::from_le_bytes([glb[8], glb[9], glb[10], glb[11]]) as usize;
        assert_eq!(total, glb.len());
        let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        assert_eq!(&glb[16..20], b"JSON");
        assert_eq!(json_len % 4, 0);
    }
}
