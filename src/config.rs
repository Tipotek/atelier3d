use std::env;
use std::path::PathBuf;

/// Configuration de l'application, lue dans les variables d'environnement.
#[derive(Clone, Debug)]
pub struct Config {
    pub data_dir: PathBuf,
    pub port: u16,
    /// Backend texte : "mock" ou "openai" (compatible OpenAI).
    pub text_backend: String,
    pub llm_url: String,
    pub llm_key: String,
    pub llm_model: String,
    /// Backend image : "mock", "mold" (CLI locale) ou "cloudflare" (Workers AI).
    pub image_backend: String,
    pub image_model: String,
    pub cf_account: String,
    pub cf_token: String,
    pub cf_image_model: String,
    /// Cle AI Horde ("0000000000" = anonyme, aucune inscription).
    pub horde_key: String,
    /// Backend 3D : "mock", "trellis" (trellis-server HTTP), "mold" (CLI locale)
    /// ou "triposr" (TripoSR local sur processeur via tools/triposr_cpu.py).
    pub mesh_backend: String,
    pub trellis_url: String,
    pub trellis_resolution: String,
    pub mold_mesh_model: String,
    pub triposr_dir: String,
    pub triposr_script: String,
    pub triposr_res: String,
    /// Interpreteur Python pour TripoSR ("python3" sous Linux, "python" sous Windows).
    pub python_bin: String,
    /// Binaire Sculta (retouches, exports STL/STEP/3MF/OBJ, animation de rotation).
    pub sculta_bin: String,
}

fn var(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_string())
}

impl Config {
    pub fn from_env() -> Self {
        let data_dir = env::var("ATELIER_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("projects"));
        let port = env::var("ATELIER_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3003);
        Self {
            data_dir,
            port,
            text_backend: var("ATELIER_TEXT_BACKEND", "mock").to_lowercase(),
            llm_url: var(
                "ATELIER_LLM_URL",
                "https://api.cloudflare.com/client/v4/accounts/{account}/ai/v1/chat/completions",
            ),
            llm_key: var("ATELIER_LLM_KEY", ""),
            llm_model: var("ATELIER_LLM_MODEL", "@cf/meta/llama-3.1-8b-instruct"),
            image_backend: var("ATELIER_IMAGE_BACKEND", "mock").to_lowercase(),
            image_model: var("ATELIER_IMAGE_MODEL", "flux-dev:q4"),
            cf_account: var("ATELIER_CF_ACCOUNT_ID", ""),
            cf_token: var("ATELIER_CF_API_TOKEN", ""),
            cf_image_model: var(
                "ATELIER_CF_IMAGE_MODEL",
                "@cf/black-forest-labs/flux-1-schnell",
            ),
            horde_key: var("ATELIER_HORDE_KEY", "0000000000"),
            mesh_backend: var("ATELIER_MESH_BACKEND", "mock").to_lowercase(),
            trellis_url: var("ATELIER_TRELLIS_URL", "http://127.0.0.1:8080"),
            trellis_resolution: var("ATELIER_TRELLIS_RES", "1024"),
            mold_mesh_model: var("ATELIER_MOLD_MESH_MODEL", "hunyuan3d-mini-turbo"),
            triposr_dir: var("ATELIER_TRIPOSR_DIR", "/tmp/triposr"),
            triposr_script: var("ATELIER_TRIPOSR_SCRIPT", "tools/triposr_cpu.py"),
            triposr_res: var("ATELIER_TRIPOSR_RES", "128"),
            python_bin: var("ATELIER_PYTHON", "python3"),
            sculta_bin: var("ATELIER_SCULTA_BIN", "sculta"),
        }
    }

    /// Remplace {account} dans l'URL du modele de langage.
    pub fn resolved_llm_url(&self) -> String {
        self.llm_url.replace("{account}", &self.cf_account)
    }
}
