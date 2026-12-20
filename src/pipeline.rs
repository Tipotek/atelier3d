//! Projets : creation, execution des etapes, stockage sur disque.

use crate::backends;
use crate::config::Config;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub idea: String,
    /// running | done | error
    pub status: String,
    /// prompt | image | mesh | done | error
    pub stage: String,
    pub image_prompt: Option<String>,
    pub image_source: Option<String>,
    pub has_image: bool,
    pub model: Option<String>,
    pub error: Option<String>,
    pub created_at: u64,
    pub with_3d: bool,
    pub image_backend: String,
    pub mesh_backend: String,
    pub text_backend: String,
    /// Dernier rapport de retouche Sculta (texte, fichiers produits).
    #[serde(default)]
    pub sculta: Option<serde_json::Value>,
    /// Animation de rotation produite ("spin.gif").
    #[serde(default)]
    pub spin: Option<String>,
    /// GLB avec animation de rotation integree ("anim.glb").
    #[serde(default)]
    pub anim: Option<String>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn project_dir(cfg: &Config, id: &str) -> Result<PathBuf> {
    if !valid_id(id) {
        bail!("identifiant de projet invalide");
    }
    Ok(cfg.data_dir.join(id))
}

fn save(project: &Project, dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(
        dir.join("manifest.json"),
        serde_json::to_string_pretty(project)?,
    )?;
    Ok(())
}

fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tail = (nanos % 100_000_000) as u32;
    format!("p-{}-{:08x}", now_secs(), tail ^ (std::process::id() << 8))
}

/// Cree un projet et lance son execution dans un fil.
pub fn start(cfg: Config, idea: String, with_3d: bool) -> Result<Project> {
    let project = create_project(&cfg, idea, with_3d)?;
    let job = project.clone();
    let job_cfg = cfg.clone();
    let id = project.id.clone();
    thread::spawn(move || {
        let noop = |_: &Project| {};
        if let Err(e) = run_steps(&job_cfg, job, None, &noop) {
            eprintln!("[atelier3d] projet {} : echec : {:#}", id, e);
        }
    });
    Ok(project)
}

/// Execute toutes les etapes en direct (bloquant). `image_input` evite la generation d'image.
pub fn run_sync(
    cfg: &Config,
    idea: String,
    image_input: Option<PathBuf>,
    with_3d: bool,
    on_update: &dyn Fn(&Project),
) -> Result<Project> {
    let project = create_project(cfg, idea, with_3d)?;
    on_update(&project);
    run_steps(cfg, project, image_input, on_update)
}

/// Valide l'entree, cree le dossier et le manifeste initial.
fn create_project(cfg: &Config, idea: String, with_3d: bool) -> Result<Project> {
    let idea = idea.trim().to_string();
    if idea.is_empty() {
        bail!("decris l'objet ou importe une image");
    }
    let id = new_id();
    let dir = cfg.data_dir.join(&id);
    fs::create_dir_all(&dir)?;
    let project = Project {
        id,
        idea,
        status: "running".into(),
        stage: "prompt".into(),
        image_prompt: None,
        image_source: None,
        has_image: false,
        model: None,
        error: None,
        created_at: now_secs(),
        with_3d,
        image_backend: cfg.image_backend.clone(),
        mesh_backend: cfg.mesh_backend.clone(),
        text_backend: cfg.text_backend.clone(),
        sculta: None,
        spin: None,
        anim: None,
    };
    save(&project, &dir)?;
    Ok(project)
}

fn run_steps(
    cfg: &Config,
    mut project: Project,
    image_input: Option<PathBuf>,
    on_update: &dyn Fn(&Project),
) -> Result<Project> {
    let dir = cfg.data_dir.join(&project.id);
    let result = (|| -> Result<()> {
        let image_path = dir.join("image.png");
        if let Some(uploaded) = project_upload(&dir)? {
            // Image importee deja ecrite dans image.png par create/start.
            let _ = uploaded;
            project.image_prompt = Some("(image importee par l'utilisateur)".into());
            project.image_source = Some("upload".into());
            fs::write(dir.join("prompt.txt"), &project.idea)?;
        } else if let Some(src) = &image_input {
            let bytes = fs::read(src)
                .with_context(|| format!("lecture de l'image {}", src.display()))?;
            let png = backends::to_png(&bytes)
                .with_context(|| format!("conversion en PNG de {}", src.display()))?;
            fs::write(&image_path, png)?;
            project.image_prompt = Some("(image fournie par l'utilisateur)".into());
            project.image_source = Some("upload".into());
            fs::write(dir.join("prompt.txt"), &project.idea)?;
        } else {
            let (prompt, source) = backends::plan_image_prompt(cfg, &project.idea)?;
            fs::write(dir.join("prompt.txt"), &prompt)?;
            project.image_prompt = Some(prompt.clone());
            project.image_source = Some(source);

            project.stage = "image".into();
            save(&project, &dir)?;
            on_update(&project);
            backends::generate_image(cfg, &prompt, &image_path)?;
        }
        project.has_image = true;
        project.stage = if project.with_3d { "mesh" } else { "done" }.into();
        save(&project, &dir)?;
        on_update(&project);

        if project.with_3d {
            let model_path = dir.join("model.glb");
            backends::generate_mesh(cfg, &image_path, &model_path)?;
            project.model = Some("model.glb".into());
        }
        project.stage = "done".into();
        project.status = "done".into();
        save(&project, &dir)?;
        on_update(&project);
        Ok(())
    })();

    if let Err(e) = result {
        project.status = "error".into();
        project.stage = "error".into();
        project.error = Some(format!("{:#}", e));
        let _ = save(&project, &dir);
        on_update(&project);
        return Err(e);
    }
    Ok(project)
}

/// Image importee : stockee dans `uploaded.png` avant le lancement du projet.
fn project_upload(dir: &Path) -> Result<Option<PathBuf>> {
    let pending = dir.join("uploaded.png");
    if pending.exists() {
        fs::rename(&pending, dir.join("image.png"))?;
        Ok(Some(dir.join("image.png")))
    } else {
        Ok(None)
    }
}

/// Enregistre l'image importee (PNG ou JPEG, convertie en PNG) pour qu'elle soit reprise par `start`.
pub fn start_with_upload(
    cfg: Config,
    idea: String,
    with_3d: bool,
    image_input: Vec<u8>,
) -> Result<Project> {
    if image_input.len() > 20 * 1024 * 1024 {
        bail!("image trop lourde (20 Mo maximum)");
    }
    let image_png = if image_input.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        image_input
    } else if image_input.starts_with(&[0xFF, 0xD8, 0xFF]) {
        backends::to_png(&image_input).context("conversion de l'image JPEG en PNG")?
    } else {
        bail!("l'image importee n'est ni PNG ni JPEG");
    };
    let mut idea = idea.trim().to_string();
    if idea.is_empty() {
        idea = "Image importee".into();
    }
    let id = new_id();
    let dir = cfg.data_dir.join(&id);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("uploaded.png"), &image_png)?;
    let project = Project {
        id,
        idea,
        status: "running".into(),
        stage: "mesh".into(),
        image_prompt: Some("(image importee par l'utilisateur)".into()),
        image_source: Some("upload".into()),
        has_image: true,
        model: None,
        error: None,
        created_at: now_secs(),
        with_3d,
        image_backend: cfg.image_backend.clone(),
        mesh_backend: cfg.mesh_backend.clone(),
        text_backend: cfg.text_backend.clone(),
        sculta: None,
        spin: None,
        anim: None,
    };
    save(&project, &dir)?;
    let job = project.clone();
    let job_cfg = cfg.clone();
    let job_id = project.id.clone();
    thread::spawn(move || {
        let noop = |_: &Project| {};
        if let Err(e) = run_steps(&job_cfg, job, None, &noop) {
            eprintln!("[atelier3d] projet {} : echec : {:#}", job_id, e);
        }
    });
    Ok(project)
}

pub fn list(cfg: &Config) -> Vec<Project> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&cfg.data_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path().join("manifest.json");
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(p) = serde_json::from_str::<Project>(&text) {
                out.push(p);
            }
        }
    }
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

pub fn get(cfg: &Config, id: &str) -> Result<Option<Project>> {
    let path = project_dir(cfg, id)?.join("manifest.json");
    if !path.exists() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_str(&fs::read_to_string(path)?)?))
}

fn update<F: FnOnce(&mut Project)>(cfg: &Config, id: &str, change: F) -> Result<Project> {
    let dir = project_dir(cfg, id)?;
    let path = dir.join("manifest.json");
    if !path.exists() {
        bail!("projet introuvable");
    }
    let mut project: Project = serde_json::from_str(&fs::read_to_string(&path)?)?;
    change(&mut project);
    save(&project, &dir)?;
    Ok(project)
}

/// Enregistre le dernier rapport de retouche Sculta dans le manifeste.
pub fn set_sculta(cfg: &Config, id: &str, report: serde_json::Value) -> Result<Project> {
    update(cfg, id, |p| {
        p.sculta = Some(report);
        p.anim = None;
    })
}

/// Enregistre la presence de l'animation de rotation.
pub fn set_spin(cfg: &Config, id: &str, file: &str) -> Result<Project> {
    update(cfg, id, |p| p.spin = Some(file.to_string()))
}

/// Enregistre la presence du GLB anime.
pub fn set_anim(cfg: &Config, id: &str, file: &str) -> Result<Project> {
    update(cfg, id, |p| p.anim = Some(file.to_string()))
}
