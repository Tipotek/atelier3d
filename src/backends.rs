//! Appels aux differents services : texte, image, 3D.

use crate::config::Config;
use crate::{glb, png};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::Duration;

// ---------- Base64 (decodage seul) ----------

pub fn b64_decode(input: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits = 0u32;
    for c in input.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => bail!("base64 invalide"),
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Ok(out)
}

// ---------- Texte (agent) ----------

/// Transforme l'idee de l'utilisateur en prompt d'image.
/// Retourne (prompt, source).
pub fn plan_image_prompt(cfg: &Config, idea: &str) -> Result<(String, String)> {
    match cfg.text_backend.as_str() {
        "mock" => Ok((
            format!(
                "Product photo of a complete low-poly 3D animal figurine: {}, whole figure visible from nose to tail with its four paws, one single object in one view, three-quarter angle, centered on a plain light gray studio background, soft lighting, game asset render, sharp focus",
                idea
            ),
            "mock".into(),
        )),
        "openai" => {
            let url = cfg.resolved_llm_url();
            let key = if cfg.llm_key.is_empty() {
                cfg.cf_token.clone()
            } else {
                cfg.llm_key.clone()
            };
            if key.is_empty() {
                bail!("cle du modele de langage manquante (ATELIER_LLM_KEY)");
            }
            let body = json!({
                "model": cfg.llm_model,
                "messages": [
                    { "role": "system", "content": "Tu es directeur artistique pour un generateur 3D. Reponds uniquement par un prompt d'image en anglais, descriptif, sans guillemets, moins de 60 mots. Exige : sujet en entier (full body, tete et corps, pas de gros plan), une seule vue (pas de collage ni de multi-vues), un seul objet centre, fond neutre uni, eclairage doux." },
                    { "role": "user", "content": idea }
                ],
                "max_tokens": 200,
                "temperature": 0.6
            });
            let resp = ureq::post(&url)
                .set("Authorization", &format!("Bearer {}", key))
                .timeout(Duration::from_secs(60))
                .send_json(body);
            let value: Value = match resp {
                Ok(r) => r.into_json().context("reponse JSON du modele de langage")?,
                Err(e) => bail!("modele de langage: {}", e),
            };
            let text = value["choices"][0]["message"]["content"]
                .as_str()
                .or_else(|| value["result"]["response"].as_str())
                .ok_or_else(|| anyhow!("reponse du modele de langage inattendue: {}", value))?;
            Ok((text.trim().trim_matches('"').to_string(), "openai".into()))
        }
        other => bail!("backend texte inconnu : {}", other),
    }
}

// ---------- Image ----------

pub fn generate_image(cfg: &Config, prompt: &str, out: &Path) -> Result<()> {
    match cfg.image_backend.as_str() {
        "mock" => {
            let bytes = png::placeholder(512, 512, prompt);
            fs::write(out, bytes)?;
            Ok(())
        }
        "mold" => {
            let status = Command::new("mold")
                .args(["run", &cfg.image_model, prompt, "-o"])
                .arg(out)
                .status()
                .context("impossible de lancer `mold` (est-il installe ?)")?;
            if !status.success() {
                bail!("mold a echoue avec le code {:?}", status.code());
            }
            Ok(())
        }
        "horde" => horde_generate(cfg, prompt, out),
        "cloudflare" => {
            if cfg.cf_account.is_empty() || cfg.cf_token.is_empty() {
                bail!("ATELIER_CF_ACCOUNT_ID et ATELIER_CF_API_TOKEN sont requis");
            }
            let url = format!(
                "https://api.cloudflare.com/client/v4/accounts/{}/ai/run/{}",
                cfg.cf_account, cfg.cf_image_model
            );
            let resp = ureq::post(&url)
                .set("Authorization", &format!("Bearer {}", cfg.cf_token))
                .timeout(Duration::from_secs(120))
                .send_json(json!({ "prompt": prompt }));
            let value: Value = match resp {
                Ok(r) => r.into_json().context("reponse JSON de Cloudflare")?,
                Err(e) => bail!("Cloudflare image: {}", e),
            };
            let b64 = value["result"]["image"]
                .as_str()
                .ok_or_else(|| anyhow!("reponse Cloudflare inattendue: {}", value))?;
            fs::write(out, b64_decode(b64)?)?;
            Ok(())
        }
        other => bail!("backend image inconnu : {}", other),
    }
}

/// AI Horde : file d'attente publique, aucune cle requise (cle anonyme).
/// Renvoie souvent du WebP ; on convertit en PNG pour la suite de la chaine.
fn horde_generate(cfg: &Config, prompt: &str, out: &Path) -> Result<()> {
    let mut last_err = None;
    for attempt in 1..=3u32 {
        if attempt > 1 {
            eprintln!("[horde] nouvel essai {}/3", attempt);
            thread::sleep(Duration::from_secs(5));
        }
        match horde_attempt(cfg, prompt, out) {
            Ok(()) => return Ok(()),
            Err(e) => {
                eprintln!("[horde] echec tentative {} : {:#}", attempt, e);
                last_err = Some(e);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow!("AI Horde : echec")))
}

fn horde_attempt(cfg: &Config, prompt: &str, out: &Path) -> Result<()> {
    let key = if cfg.horde_key.is_empty() {
        "0000000000"
    } else {
        &cfg.horde_key
    };
    let body = json!({
        "prompt": format!(
            "{} ### close-up, portrait, head only, cropped, cut off, multiple views, collage, split image, grid, contact sheet, multiple objects, text, watermark, busy background, blurry, deformed, extra limbs",
            prompt
        ),
        "params": {
            "sampler_name": "k_euler",
            "cfg_scale": 7,
            "height": 512,
            "width": 512,
            "steps": 20,
            "n": 1
        },
        "nsfw": false,
        "censor_nsfw": true,
        "trusted_workers": false,
        "r2": true
    });
    let resp = ureq::post("https://aihorde.net/api/v2/generate/async")
        .set("apikey", key)
        .set("Client-Agent", "atelier3d:0.1:local")
        .timeout(Duration::from_secs(30))
        .send_json(body);
    let started: Value = match resp {
        Ok(r) => r.into_json().context("reponse d'AI Horde")?,
        Err(e) => bail!("AI Horde (envoi) : {}", e),
    };
    let id = started["id"]
        .as_str()
        .ok_or_else(|| anyhow!("AI Horde n'a pas renvoye d'id : {}", started))?
        .to_string();
    eprintln!("[horde] tache {} envoyee", id);

    // File d'attente publique : la priorite anonyme est basse, cela peut prendre 20 min.
    for i in 0..900u32 {
        thread::sleep(Duration::from_secs(5));
        let check: Value = match ureq::get(&format!(
            "https://aihorde.net/api/v2/generate/check/{}",
            id
        ))
        .set("apikey", key)
        .set("Client-Agent", "atelier3d:0.1:local")
        .timeout(Duration::from_secs(20))
        .call()
        {
            Ok(r) => r.into_json().unwrap_or(Value::Null),
            Err(ureq::Error::Status(404, _)) => {
                bail!("tache introuvable (perdue par AI Horde)");
            }
            Err(e) => {
                if i % 24 == 0 {
                    eprintln!("[horde] attente (reseau) : {}", e);
                }
                continue;
            }
        };
        if check["faulted"].as_bool().unwrap_or(false) {
            bail!("AI Horde a echoue la tache {}", id);
        }
        if check["done"].as_bool().unwrap_or(false) {
            let status: Value = ureq::get(&format!(
                "https://aihorde.net/api/v2/generate/status/{}",
                id
            ))
            .set("apikey", key)
            .set("Client-Agent", "atelier3d:0.1:local")
            .timeout(Duration::from_secs(30))
            .call()
            .map_err(|e| anyhow!("AI Horde (resultat) : {}", e))?
            .into_json()
            .context("resultat d'AI Horde")?;
            let gen = &status["generations"][0];
            if gen["censored"].as_bool().unwrap_or(false) {
                let reason = gen["gen_metadata"]
                    .as_array()
                    .and_then(|a| {
                        a.iter()
                            .find(|m| m["type"] == "censorship")
                            .and_then(|m| m["value"].as_str())
                    })
                    .unwrap_or("inconnue");
                bail!("image bloquee par le filtre de securite du worker ({})", reason);
            }
            let img = gen["img"]
                .as_str()
                .ok_or_else(|| anyhow!("AI Horde : image absente : {}", status))?;
            let bytes = if img.starts_with("http") {
                let mut buf = Vec::new();
                ureq::get(img)
                    .set("User-Agent", "atelier3d/0.1")
                    .timeout(Duration::from_secs(120))
                    .call()
                    .map_err(|e| anyhow!("telechargement de l'image : {}", e))?
                    .into_reader()
                    .read_to_end(&mut buf)?;
                buf
            } else {
                b64_decode(img)?
            };
            fs::write(out, to_png(&bytes)?)?;
            return Ok(());
        }
        if i % 24 == 0 {
            eprintln!(
                "[horde] file d'attente : position {}, environ {} s",
                check["queue_position"], check["wait_time"]
            );
        }
    }
    bail!("AI Horde : delai depasse pour la tache {}", id)
}

/// Convertit une image (WebP, JPEG ou PNG) en PNG.
pub fn to_png(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        return Ok(bytes.to_vec());
    }
    let img = image::load_from_memory(bytes).context("decodage de l'image recue")?;
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .context("encodage PNG")?;
    Ok(png)
}

// ---------- 3D ----------

pub fn generate_mesh(cfg: &Config, image: &Path, out: &Path) -> Result<()> {
    match cfg.mesh_backend.as_str() {
        "mock" => {
            fs::write(out, glb::mock_cube())?;
            Ok(())
        }
        "mold" => {
            let status = Command::new("mold")
                .args(["run", &cfg.mold_mesh_model, "--image"])
                .arg(image)
                .arg("-o")
                .arg(out)
                .status()
                .context("impossible de lancer `mold` (est-il installe ?)")?;
            if !status.success() {
                bail!("mold a echoue avec le code {:?}", status.code());
            }
            Ok(())
        }
        "trellis" => trellis_generate(cfg, image, out),
        "triposr" => {
            let status = Command::new(&cfg.python_bin)
                .arg(&cfg.triposr_script)
                .arg(image)
                .arg(out)
                .arg(&cfg.triposr_res)
                .env("ATELIER_TRIPOSR_DIR", &cfg.triposr_dir)
                .status()
                .context("impossible de lancer python3 pour TripoSR (voir README)")?;
            if !status.success() {
                bail!("TripoSR a echoue avec le code {:?}", status.code());
            }
            if !out.exists() {
                bail!("TripoSR n'a pas produit de fichier GLB");
            }
            Ok(())
        }
        other => bail!("backend 3D inconnu : {}", other),
    }
}

fn trellis_generate(cfg: &Config, image: &Path, out: &Path) -> Result<()> {
    let base = cfg.trellis_url.trim_end_matches('/');
    let img = fs::read(image).context("lecture de l'image pour trellis")?;
    let boundary = "----atelier3d-boundary-7f3a9c";
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"resolution\"\r\n\r\n{}\r\n",
            boundary, cfg.trellis_resolution
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"input.png\"\r\nContent-Type: image/png\r\n\r\n",
            boundary
        )
        .as_bytes(),
    );
    body.extend_from_slice(&img);
    body.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());

    let resp = ureq::post(&format!("{}/jobs", base))
        .set(
            "Content-Type",
            &format!("multipart/form-data; boundary={}", boundary),
        )
        .timeout(Duration::from_secs(60))
        .send_bytes(&body);
    let started: Value = match resp {
        Ok(r) => r.into_json().context("reponse de trellis-server")?,
        Err(e) => bail!("trellis-server ({}) : {}", base, e),
    };
    let id = started["id"]
        .as_str()
        .ok_or_else(|| anyhow!("trellis-server n'a pas renvoye d'id: {}", started))?
        .to_string();

    // Le serveur traite les taches une par une ; 1024 peut prendre ~20 min.
    let max_polls = 1800u32; // 90 min a 3 s
    for i in 0..max_polls {
        thread::sleep(Duration::from_secs(3));
        let info: Value = match ureq::get(&format!("{}/jobs/{}", base, id))
            .timeout(Duration::from_secs(15))
            .call()
        {
            Ok(r) => r.into_json().context("etat de la tache trellis")?,
            Err(e) => bail!("trellis-server (etat) : {}", e),
        };
        match info["status"].as_str().unwrap_or("") {
            "done" => {
                let mut bytes = Vec::new();
                ureq::get(&format!("{}/jobs/{}/result", base, id))
                    .timeout(Duration::from_secs(120))
                    .call()
                    .map_err(|e| anyhow!("trellis-server (resultat) : {}", e))?
                    .into_reader()
                    .read_to_end(&mut bytes)
                    .context("lecture du GLB trellis")?;
                fs::write(out, bytes)?;
                return Ok(());
            }
            "error" => bail!("trellis-server: {}", info["error"].as_str().unwrap_or("erreur")),
            _ => {
                if i % 20 == 0 {
                    eprintln!(
                        "[trellis] tache {} : {} (position {})",
                        id,
                        info["status"].as_str().unwrap_or("?"),
                        info["position"]
                    );
                }
            }
        }
    }
    bail!("delai depasse pour la tache trellis {}", id)
}
