mod anim;
mod backends;
mod config;
mod glb;
mod pipeline;
mod png;
mod sculta;
mod server;

use clap::{Parser, Subcommand};
use config::Config;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "atelier3d", version, about = "Texte -> image -> modele 3D (GLB), avec agents IA")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Lance le serveur local (API + interface web)
    Serve {
        /// Port d'ecoute (defaut : 3003 ou ATELIER_PORT)
        #[arg(long)]
        port: Option<u16>,
    },
    /// Genere une image et un modele 3D a partir d'une idee
    Run {
        /// Idee ou description de l'objet
        idea: String,
        /// Utilise une image existante au lieu d'en generer une
        #[arg(long)]
        image: Option<PathBuf>,
        /// Genere seulement l'image, sans modele 3D
        #[arg(long)]
        no_3d: bool,
    },
    /// Verifie la configuration et les outils installes
    Doctor,
    /// Liste les projets
    List,
}

fn tool_available(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn main() {
    let cli = Cli::parse();
    let mut cfg = Config::from_env();
    if let Err(e) = run(cli, &mut cfg) {
        eprintln!("erreur : {:#}", e);
        std::process::exit(1);
    }
}

fn run(cli: Cli, cfg: &mut Config) -> anyhow::Result<()> {
    match cli.cmd {
        Cmd::Serve { port } => {
            if let Some(p) = port {
                cfg.port = p;
            }
            server::serve(cfg.clone())
        }
        Cmd::Run {
            idea,
            image,
            no_3d,
        } => {
            let last_stage = std::cell::RefCell::new(String::new());
            let project = pipeline::run_sync(cfg, idea, image, !no_3d, &|p| {
                if *last_stage.borrow() != p.stage {
                    println!("[{}] etape : {}", p.id, p.stage);
                    *last_stage.borrow_mut() = p.stage.clone();
                }
            })?;
            println!("{}", serde_json::to_string_pretty(&project)?);
            let dir = pipeline::project_dir(cfg, &project.id)?;
            println!("dossier : {}", dir.display());
            Ok(())
        }
        Cmd::Doctor => {
            println!("Configuration :");
            println!("  donnees          : {}", cfg.data_dir.display());
            println!("  texte (agent)    : {} ({})", cfg.text_backend, cfg.llm_model);
            println!("  image            : {} ({})", cfg.image_backend, cfg.image_model);
            println!("  3D               : {} ({})", cfg.mesh_backend, cfg.mold_mesh_model);
            println!();
            println!("Outils et services :");
            println!(
                "  mold             : {}",
                if tool_available("mold") { "trouve" } else { "absent" }
            );
            println!(
                "  sculta           : {}",
                if tool_available(&cfg.sculta_bin) { "trouve" } else { "absent" }
            );
            let health = ureq::get(&format!("{}/health", cfg.trellis_url.trim_end_matches('/')))
                .timeout(Duration::from_secs(3))
                .call();
            match health {
                Ok(r) => println!("  trellis-server   : ok (HTTP {})", r.status()),
                Err(e) => println!("  trellis-server   : indisponible ({})", e),
            }
            Ok(())
        }
        Cmd::List => {
            for p in pipeline::list(cfg) {
                println!(
                    "{}  {:<5}  image={}  3d={}  {}",
                    p.id,
                    p.status,
                    if p.has_image { "oui" } else { "non" },
                    if p.model.is_some() { "oui" } else { "non" },
                    p.idea
                );
            }
            Ok(())
        }
    }
}
