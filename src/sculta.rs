//! Integration de Sculta (moteur de modelage 3D en Rust) : retouches du maillage,
//! exports STL/STEP/3MF/OBJ, apercu PNG/SVG et animation de rotation (GIF).

use crate::config::Config;
use anyhow::{anyhow, bail, Context, Result};
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, RgbaImage};
use serde_json::{json, Value};
use std::f64::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const FORMATS: [&str; 7] = ["glb", "stl", "step", "3mf", "obj", "svg", "png"];

/// Retouches pretes a l'emploi (script Sculta-Pipe, Z up, unites du GLB en metres).
pub fn presets() -> Vec<Value> {
    vec![
        json!({
            "id": "leger",
            "name": "Alléger (garder 20 % des faces)",
            "script": "load(\"model.glb\") | decimate(ratio=0.2)",
            "formats": ["glb", "stl", "png"],
        }),
        json!({
            "id": "tres_leger",
            "name": "Alléger fort (5 % des faces)",
            "script": "load(\"model.glb\") | decimate(ratio=0.05)",
            "formats": ["glb", "stl", "png"],
        }),
        json!({
            "id": "remesh",
            "name": "Remesh en grille fine (0,02 m)",
            "script": "load(\"model.glb\") | remesh(voxel_size=0.02)",
            "formats": ["glb", "stl", "png"],
        }),
        json!({
            "id": "socle",
            "name": "Poser sur un socle rond",
            "script": "a = load(\"model.glb\") | align_z0(0)\nr = a | add(cyl(0.34, 0.05, z0=-0.05))",
            "formats": ["glb", "stl", "step", "png"],
        }),
        json!({
            "id": "coupe",
            "name": "Couper le haut (moitié)",
            "script": "load(\"model.glb\") | cut(box(2, 2, 1, at=(0, 0, 0.35)))",
            "formats": ["glb", "stl", "png"],
        }),
        json!({
            "id": "agrandir",
            "name": "Agrandir de 25 %",
            "script": "load(\"model.glb\") | scale(1.25, 1.25, 1.25)",
            "formats": ["glb", "stl", "png"],
        }),
        json!({
            "id": "scene",
            "name": "Scène : deux copies côte à côte",
            "script": "a = load(\"model.glb\") | move(-0.45, 0, 0)\nb = load(\"model.glb\") | move(0.45, 0, 0)\nz = [a, b]",
            "formats": ["glb", "stl", "png"],
            "scene": true,
        }),
        json!({
            "id": "finition_ceramique",
            "name": "Finition PBR : céramique brillante",
            "script": "load(\"model.glb\") | mat(\"ceramique\", color=(0.95, 0.93, 0.88), metallic=0.0, roughness=0.15)",
            "formats": ["glb", "stl", "png"],
        }),
        json!({
            "id": "finition_metal",
            "name": "Finition PBR : métal brossé",
            "script": "load(\"model.glb\") | mat(\"metal\", color=(0.85, 0.86, 0.90), metallic=0.9, roughness=0.25)",
            "formats": ["glb", "stl", "png"],
        }),
        json!({
            "id": "finition_plastique",
            "name": "Finition PBR : plastique mat",
            "script": "load(\"model.glb\") | mat(\"plastique_mat\", color=(0.90, 0.90, 0.90), metallic=0.0, roughness=0.80)",
            "formats": ["glb", "png"],
        }),
    ]
}

pub fn binary(cfg: &Config) -> String {
    cfg.sculta_bin.clone()
}

/// Verifie que le binaire Sculta repond.
pub fn available(cfg: &Config) -> bool {
    Command::new(binary(cfg))
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn run(bin: &str, args: &[String], cwd: &Path) -> Result<std::process::Output> {
    Command::new(bin)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| anyhow!("impossible de lancer `{}` (reglage ATELIER_SCULTA_BIN) : {}", bin, e))
}

fn s(v: &str) -> String {
    v.to_string()
}

fn clean_formats(formats: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for f in formats {
        let f = f.trim().to_lowercase();
        if !FORMATS.contains(&f.as_str()) {
            bail!(
                "format inconnu : {} (acceptes : glb, stl, step, 3mf, obj, svg, png)",
                f
            );
        }
        if !out.contains(&f) {
            out.push(f);
        }
    }
    if out.is_empty() {
        bail!("choisis au moins un format de sortie");
    }
    Ok(out)
}

/// Applique un script Sculta au projet. Les sorties sont ecrites dans le dossier du projet :
/// `edit.glb`, `edit.stl`, `edit.step`, `edit.3mf`, `edit.obj`, `edit.svg`, `edit.png`.
pub fn run_edit(
    cfg: &Config,
    dir: &Path,
    script: &str,
    formats: &[String],
    strict: bool,
    scene: bool,
) -> Result<Value> {
    let script = script.trim();
    if script.is_empty() {
        bail!("le script Sculta est vide");
    }
    if script.len() > 20_000 {
        bail!("script trop long (20 000 caracteres maximum)");
    }
    let formats = clean_formats(formats)?;
    // Efface les sorties de l'edition precedente (et l'ancien GLB anime).
    for ext in ["glb", "stl", "step", "3mf", "obj", "svg", "png"] {
        let old = dir.join(format!("edit.{}", ext));
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }
    let old_anim = dir.join("anim.glb");
    if old_anim.exists() {
        let _ = fs::remove_file(old_anim);
    }
    fs::write(dir.join("sculta.sculta"), script)?;

    let mut args: Vec<String> = vec![
        s("eval"),
        s(if strict { "--strict" } else { "--no-strict" }),
        s("--json"),
    ];
    if scene {
        args.push(s("--scene"));
    }
    let mut outs: Vec<String> = Vec::new();
    let mut want_png = false;
    let mut want_svg = false;
    for f in &formats {
        match f.as_str() {
            "png" => want_png = true,
            "svg" => want_svg = true,
            other => outs.push(format!("edit.{}", other)),
        }
    }
    if !outs.is_empty() {
        args.push(s("--out"));
        args.push(outs.join(","));
    }
    if want_svg {
        args.push(s("--draw"));
        args.push(s("edit.svg"));
    }
    if want_png {
        args.push(s("--render"));
        args.push(s("edit.png"));
        args.push(s("--size"));
        args.push(s("640"));
        args.push(s("--view"));
        args.push(s("quad"));
    }
    args.push(s("sculta.sculta"));

    let output = run(&binary(cfg), &args, dir)?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let parsed: Value = serde_json::from_str(stdout.trim()).unwrap_or(Value::Null);
    if !output.status.success() {
        let msg = parsed["error"]
            .as_str()
            .or_else(|| parsed["text"].as_str())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| {
                if stderr.trim().is_empty() {
                    format!("sculta a echoue (code {:?})", output.status.code())
                } else {
                    stderr.trim().to_string()
                }
            });
        bail!("Sculta : {}", msg);
    }
    let files: Vec<String> = formats
        .iter()
        .map(|f| format!("edit.{}", f))
        .filter(|name| dir.join(name).exists())
        .collect();
    Ok(json!({
        "ok": true,
        "text": parsed["text"].as_str().unwrap_or(""),
        "diff": parsed["diff"].as_str().unwrap_or(""),
        "elapsed_ms": parsed["elapsed_ms"],
        "script": script,
        "formats": formats,
        "files": files,
        "scene": scene,
    }))
}

/// Aide sur le langage Sculta (texte de `sculta spec [--topic ...]`).
pub fn spec(cfg: &Config, topic: Option<&str>) -> Result<String> {
    let mut args: Vec<String> = vec![s("spec")];
    if let Some(t) = topic {
        let t = t.trim();
        if !t.is_empty() {
            if !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                bail!("sujet d'aide invalide");
            }
            args.push(s("--topic"));
            args.push(t.to_string());
        }
    }
    let output = run(&binary(cfg), &args, &std::env::current_dir()?)?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        bail!("Sculta : {}", if stderr.trim().is_empty() { stdout.trim() } else { stderr.trim() });
    }
    Ok(if stdout.trim().is_empty() { stderr } else { stdout })
}

fn bbox_of(cfg: &Config, dir: &Path, file: &str) -> Option<([f64; 3], [f64; 3])> {
    let output = Command::new(binary(cfg))
        .args(["inspect", "--json", file])
        .current_dir(dir)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let v: Value = serde_json::from_slice(&output.stdout).ok()?;
    let f = &v["features"];
    let min = f["bbox_min"].as_array()?;
    let max = f["bbox_max"].as_array()?;
    let g = |a: &Vec<Value>, i: usize| a.get(i).and_then(|x| x.as_f64());
    Some((
        [g(min, 0)?, g(min, 1)?, g(min, 2)?],
        [g(max, 0)?, g(max, 1)?, g(max, 2)?],
    ))
}

fn temp_dir(dir: &Path) -> PathBuf {
    let name = format!("spin_tmp_{}", std::process::id());
    dir.join(name)
}

/// Rend une animation de rotation (GIF) avec Sculta, sur `edit.glb` s'il existe, sinon `model.glb`.
pub fn turntable(cfg: &Config, dir: &Path, frames: u32, size: u32, fps: u32) -> Result<Value> {
    // Chemins absolus : Sculta tourne avec le dossier du projet comme dossier courant.
    let dir = fs::canonicalize(dir).context("dossier de projet introuvable")?;
    let dir = dir.as_path();
    if !(4..=60).contains(&frames) {
        bail!("nombre d'images hors limites (4 a 60)");
    }
    if !(128..=1024).contains(&size) {
        bail!("taille d'image hors limites (128 a 1024)");
    }
    let fps = fps.clamp(4, 24);
    let source = if dir.join("edit.glb").exists() {
        "edit.glb"
    } else {
        "model.glb"
    };
    if !dir.join(source).exists() {
        bail!("ce projet n'a pas de modele 3D");
    }
    let script = dir.join("spin.sculta");
    fs::write(&script, format!("load(\"{}\")\n", source))?;

    let (min, max) = bbox_of(cfg, dir, source).unwrap_or(([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]));
    let c = [
        (min[0] + max[0]) / 2.0,
        (min[1] + max[1]) / 2.0,
        (min[2] + max[2]) / 2.0,
    ];
    let span = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let maxdim = span[0].max(span[1]).max(span[2]).max(0.05);
    let radius = 2.6 * maxdim;
    let ortho = 1.32 * span[0].max(span[2]).max(span[1] * 0.8);

    let tmp = temp_dir(dir);
    if tmp.exists() {
        let _ = fs::remove_dir_all(&tmp);
    }
    fs::create_dir_all(&tmp)?;

    let result = (|| -> Result<Vec<RgbaImage>> {
        let mut imgs: Vec<RgbaImage> = Vec::with_capacity(frames as usize);
        for i in 0..frames {
            let theta = 2.0 * PI * (i as f64) / (frames as f64);
            let cam = json!({
                "eye": [c[0] + radius * theta.cos(), c[1] + radius * theta.sin(), c[2] + 0.32 * radius],
                "target": c,
                "up": [0, 0, 1],
                "width": size,
                "height": size,
                "ortho_height": ortho
            });
            let cam_path = tmp.join("cam.json");
            fs::write(&cam_path, serde_json::to_string(&cam)?)?;
            let png = tmp.join(format!("f_{:03}.png", i));
            let args: Vec<String> = vec![
                s("render"),
                s("--camera"),
                s(cam_path.to_string_lossy().as_ref()),
                s("--out"),
                s(png.to_string_lossy().as_ref()),
                s("spin.sculta"),
            ];
            let output = run(&binary(cfg), &args, dir)?;
            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                bail!("rendu de l'image {} echoue : {}", i + 1, err.trim());
            }
            let img = image::open(&png)
                .with_context(|| format!("lecture de l'image rendue {}", png.display()))?
                .to_rgba8();
            imgs.push(img);
        }
        Ok(imgs)
    })();

    let cleanup = |tmp: &Path| {
        let _ = fs::remove_dir_all(tmp);
    };
    let imgs = match result {
        Ok(v) => v,
        Err(e) => {
            cleanup(&tmp);
            return Err(e);
        }
    };
    cleanup(&tmp);

    let gif_path = dir.join("spin.gif");
    let file = fs::File::create(&gif_path).context("creation de spin.gif")?;
    let mut enc = GifEncoder::new(file);
    enc.set_repeat(Repeat::Infinite).context("encodage GIF")?;
    let delay = Delay::from_numer_denom_ms(1000, fps);
    for img in imgs {
        enc.encode_frame(Frame::from_parts(img, 0, 0, delay))
            .context("encodage GIF")?;
    }
    drop(enc);
    let bytes = fs::metadata(&gif_path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "ok": true,
        "file": "spin.gif",
        "source": source,
        "frames": frames,
        "fps": fps,
        "size": size,
        "bytes": bytes,
    }))
}
