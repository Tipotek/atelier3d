//! Generateur PNG minimal (sans dependance) pour le backend mock.

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encode des pixels RGB (3 octets par pixel) en PNG.
pub fn encode_rgb(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    assert_eq!(pixels.len(), (width * height * 3) as usize);
    let mut raw = Vec::with_capacity(pixels.len() + height as usize);
    for y in 0..height as usize {
        raw.push(0); // filtre "None"
        let row = y * width as usize * 3;
        raw.extend_from_slice(&pixels[row..row + width as usize * 3]);
    }
    // Flux zlib avec des blocs non compresses.
    let mut z = Vec::with_capacity(raw.len() + 64);
    z.push(0x78);
    z.push(0x01);
    let mut pos = 0;
    while pos < raw.len() {
        let end = (pos + 65535).min(raw.len());
        let len = end - pos;
        let last = if end == raw.len() { 1 } else { 0 };
        z.push(last);
        z.extend_from_slice(&(len as u16).to_le_bytes());
        z.extend_from_slice(&(!(len as u16)).to_le_bytes());
        z.extend_from_slice(&raw[pos..end]);
        pos = end;
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::new();
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bits, RGB
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    png
}

/// Image de remplacement : degrade colore, determine par le texte donne.
pub fn placeholder(width: u32, height: u32, seed_text: &str) -> Vec<u8> {
    let mut h: u64 = 1469598103934665603;
    for b in seed_text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    let r0 = (h % 120) as f32 + 30.0;
    let g0 = ((h >> 8) % 120) as f32 + 30.0;
    let b0 = ((h >> 16) % 120) as f32 + 30.0;
    let mut px = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            let fx = x as f32 / width as f32;
            let fy = y as f32 / height as f32;
            // Un simple motif en damier doux pour voir que c'est une image de test.
            let checker = if ((x / 32) + (y / 32)) % 2 == 0 { 1.0 } else { 0.82 };
            let wave = ((fx * 6.2831 + fy * 3.0).sin() * 0.5 + 0.5) * 0.35 + 0.65;
            let k = checker * wave;
            let r = ((r0 + fx * 150.0).min(255.0) * k) as u8;
            let g = ((g0 + fy * 150.0).min(255.0) * k) as u8;
            let b = ((b0 + (1.0 - fx) * 150.0).min(255.0) * k) as u8;
            px.push(r);
            px.push(g);
            px.push(b);
        }
    }
    encode_rgb(width, height, &px)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_has_signature_and_chunks() {
        let png = placeholder(64, 64, "test");
        assert_eq!(&png[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(png.windows(4).any(|w| w == b"IHDR"));
        assert!(png.windows(4).any(|w| w == b"IDAT"));
        assert!(png.windows(4).any(|w| w == b"IEND"));
    }
}
