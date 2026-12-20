//! Serveur HTTP local : API JSON + interface web.

use crate::config::Config;
use crate::pipeline;
use anyhow::Result;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::thread;
use tiny_http::{Header, Method, Response, Server, StatusCode};

const INDEX_HTML: &str = include_str!("../web/index.html");

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("en-tete valide")
}

fn respond_json(request: tiny_http::Request, code: u16, value: &Value) {
    let body = serde_json::to_string(value).unwrap_or_else(|_| "{}".into());
    let resp = Response::from_string(body)
        .with_status_code(StatusCode(code))
        .with_header(header("Content-Type", "application/json; charset=utf-8"))
        .with_header(header("Cache-Control", "no-store"));
    let _ = request.respond(resp);
}

fn respond_bytes(request: tiny_http::Request, code: u16, content_type: &str, bytes: Vec<u8>) {
    let resp = Response::from_data(bytes)
        .with_status_code(StatusCode(code))
        .with_header(header("Content-Type", content_type));
    let _ = request.respond(resp);
}

fn content_type_for(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("") {
        "png" => "image/png",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "glb" => "model/gltf-binary",
        "json" => "application/json; charset=utf-8",
        "txt" | "sculta" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn read_json(request: &mut tiny_http::Request) -> Result<Value, String> {
    let mut body = String::new();
    request
        .as_reader()
        .read_to_string(&mut body)
        .map_err(|_| "corps illisible".to_string())?;
    if body.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&body).map_err(|_| "JSON invalide".to_string())
}

pub fn serve(cfg: Config) -> Result<()> {
    fs::create_dir_all(&cfg.data_dir)?;
    let server = Server::http(("0.0.0.0", cfg.port))
        .map_err(|e| anyhow::anyhow!("impossible d'ecouter sur le port {}: {}", cfg.port, e))?;
    println!(
        "Atelier3D demarre sur http://localhost:{} (donnees : {})",
        cfg.port,
        cfg.data_dir.display()
    );

    for request in server.incoming_requests() {
        let cfg = cfg.clone();
        thread::spawn(move || handle(cfg, request));
    }
    Ok(())
}

fn handle(cfg: Config, mut request: tiny_http::Request) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("/");

    match (&method, path) {
        (Method::Get, "/") | (Method::Get, "/index.html") => {
            respond_bytes(request, 200, "text/html; charset=utf-8", INDEX_HTML.as_bytes().to_vec());
        }
        (Method::Get, "/api/health") => respond_json(request, 200, &json!({ "ok": true })),
        (Method::Get, "/api/config") => {
            let info = json!({
                "text_backend": cfg.text_backend,
                "image_backend": cfg.image_backend,
                "mesh_backend": cfg.mesh_backend,
                "llm_model": cfg.llm_model,
                "image_model": cfg.image_model,
                "trellis_url": cfg.trellis_url,
                "sculta": crate::sculta::available(&cfg),
                "data_dir": cfg.data_dir.display().to_string(),
            });
            respond_json(request, 200, &info);
        }
        (Method::Get, "/api/projects") => {
            let items: Vec<Value> = pipeline::list(&cfg)
                .into_iter()
                .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
                .collect();
            respond_json(request, 200, &json!({ "projects": items }));
        }
        (Method::Post, "/api/generate") => {
            let mut body = String::new();
            if request.as_reader().read_to_string(&mut body).is_err() {
                respond_json(request, 400, &json!({ "error": "corps illisible" }));
                return;
            }
            let payload: Value = match serde_json::from_str(&body) {
                Ok(v) => v,
                Err(_) => {
                    respond_json(request, 400, &json!({ "error": "JSON invalide" }));
                    return;
                }
            };
            let idea = payload["idea"].as_str().unwrap_or("").to_string();
            let with_3d = payload["with_3d"].as_bool().unwrap_or(true);
            let upload = match payload["image_base64"].as_str() {
                Some(data) if !data.is_empty() => {
                    let b64 = data.split("base64,").last().unwrap_or(data);
                    match crate::backends::b64_decode(b64) {
                        Ok(bytes) => Some(bytes),
                        Err(e) => {
                            respond_json(request, 400, &json!({ "error": format!("image : {:#}", e) }));
                            return;
                        }
                    }
                }
                _ => None,
            };
            let started = match upload {
                Some(bytes) => pipeline::start_with_upload(cfg, idea, with_3d, bytes),
                None => pipeline::start(cfg, idea, with_3d),
            };
            match started {
                Ok(p) => respond_json(request, 202, &json!({ "id": p.id })),
                Err(e) => respond_json(request, 400, &json!({ "error": format!("{:#}", e) })),
            }
        }
        (Method::Get, "/api/sculta") => {
            respond_json(
                request,
                200,
                &json!({
                    "available": crate::sculta::available(&cfg),
                    "binary": cfg.sculta_bin,
                    "presets": crate::sculta::presets(),
                    "formats": crate::sculta::FORMATS,
                }),
            );
        }
        (Method::Get, "/api/sculta/spec") => {
            let topic = url.split('?').nth(1).and_then(|q| {
                q.split('&').find_map(|kv| {
                    let mut it = kv.splitn(2, '=');
                    match (it.next(), it.next()) {
                        (Some("topic"), Some(v)) if !v.is_empty() => Some(v.to_string()),
                        _ => None,
                    }
                })
            });
            match crate::sculta::spec(&cfg, topic.as_deref()) {
                Ok(text) => {
                    respond_bytes(request, 200, "text/plain; charset=utf-8", text.into_bytes())
                }
                Err(e) => respond_json(request, 400, &json!({ "error": format!("{:#}", e) })),
            }
        }
        (Method::Post, p) if p.starts_with("/api/projects/") && p.ends_with("/sculta") => {
            let id = p["/api/projects/".len()..p.len() - "/sculta".len()].to_string();
            let payload = match read_json(&mut request) {
                Ok(v) => v,
                Err(e) => {
                    respond_json(request, 400, &json!({ "error": e }));
                    return;
                }
            };
            let dir = match pipeline::project_dir(&cfg, &id) {
                Ok(d) => d,
                Err(e) => {
                    respond_json(request, 400, &json!({ "error": format!("{:#}", e) }));
                    return;
                }
            };
            if !dir.join("model.glb").exists() {
                respond_json(
                    request,
                    400,
                    &json!({ "error": "ce projet n'a pas de modele 3D" }),
                );
                return;
            }
            if !crate::sculta::available(&cfg) {
                respond_json(
                    request,
                    400,
                    &json!({ "error": "Sculta est introuvable (reglage ATELIER_SCULTA_BIN)" }),
                );
                return;
            }
            let presets = crate::sculta::presets();
            let preset = payload["preset"]
                .as_str()
                .and_then(|pid| presets.into_iter().find(|x| x["id"].as_str() == Some(pid)));
            let script = match payload["script"]
                .as_str()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                Some(s) => s.to_string(),
                None => match &preset {
                    Some(pr) => pr["script"].as_str().unwrap_or("").to_string(),
                    None => {
                        respond_json(request, 400, &json!({ "error": "script Sculta manquant" }));
                        return;
                    }
                },
            };
            let formats: Vec<String> = match payload["formats"].as_array() {
                Some(arr) if !arr.is_empty() => arr
                    .iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect(),
                _ => preset
                    .as_ref()
                    .and_then(|pr| pr["formats"].as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        vec!["glb".to_string(), "stl".to_string(), "png".to_string()]
                    }),
            };
            let strict = payload["strict"].as_bool().unwrap_or(true);
            let scene = payload["scene"].as_bool().unwrap_or_else(|| {
                preset
                    .as_ref()
                    .and_then(|pr| pr["scene"].as_bool())
                    .unwrap_or(false)
            });
            match crate::sculta::run_edit(&cfg, &dir, &script, &formats, strict, scene) {
                Ok(report) => {
                    let _ = pipeline::set_sculta(&cfg, &id, report.clone());
                    respond_json(request, 200, &report);
                }
                Err(e) => respond_json(request, 400, &json!({ "error": format!("{:#}", e) })),
            }
        }
        (Method::Post, p) if p.starts_with("/api/projects/") && p.ends_with("/animate") => {
            let id = p["/api/projects/".len()..p.len() - "/animate".len()].to_string();
            let payload = read_json(&mut request).unwrap_or_else(|_| json!({}));
            let source = payload["source"].as_str().unwrap_or("auto");
            let dir = match pipeline::project_dir(&cfg, &id) {
                Ok(d) => d,
                Err(e) => {
                    respond_json(request, 400, &json!({ "error": format!("{:#}", e) }));
                    return;
                }
            };
            let src_name = match source {
                "model" => "model.glb",
                "edit" => "edit.glb",
                _ => {
                    if dir.join("edit.glb").exists() {
                        "edit.glb"
                    } else {
                        "model.glb"
                    }
                }
            };
            if !dir.join(src_name).exists() {
                respond_json(request, 400, &json!({ "error": "ce projet n'a pas de modele 3D" }));
                return;
            }
            match crate::anim::make_animated(&dir.join(src_name), &dir.join("anim.glb")) {
                Ok(info) => {
                    let _ = pipeline::set_anim(&cfg, &id, "anim.glb");
                    respond_json(request, 200, &info);
                }
                Err(e) => respond_json(request, 400, &json!({ "error": format!("{:#}", e) })),
            }
        }
        (Method::Post, p) if p.starts_with("/api/projects/") && p.ends_with("/turntable") => {
            let id = p["/api/projects/".len()..p.len() - "/turntable".len()].to_string();
            let payload = read_json(&mut request).unwrap_or_else(|_| json!({}));
            let frames = payload["frames"].as_u64().unwrap_or(24) as u32;
            let size = payload["size"].as_u64().unwrap_or(480) as u32;
            let fps = payload["fps"].as_u64().unwrap_or(10) as u32;
            let dir = match pipeline::project_dir(&cfg, &id) {
                Ok(d) => d,
                Err(e) => {
                    respond_json(request, 400, &json!({ "error": format!("{:#}", e) }));
                    return;
                }
            };
            if !crate::sculta::available(&cfg) {
                respond_json(
                    request,
                    400,
                    &json!({ "error": "Sculta est introuvable (reglage ATELIER_SCULTA_BIN)" }),
                );
                return;
            }
            match crate::sculta::turntable(&cfg, &dir, frames, size, fps) {
                Ok(info) => {
                    let _ = pipeline::set_spin(&cfg, &id, "spin.gif");
                    respond_json(request, 200, &info);
                }
                Err(e) => respond_json(request, 400, &json!({ "error": format!("{:#}", e) })),
            }
        }
        (Method::Get, p) if p.starts_with("/api/projects/") => {
            let id = &p["/api/projects/".len()..];
            match pipeline::get(&cfg, id) {
                Ok(Some(proj)) => {
                    let v = serde_json::to_value(proj).unwrap_or(Value::Null);
                    respond_json(request, 200, &v);
                }
                Ok(None) => respond_json(request, 404, &json!({ "error": "projet introuvable" })),
                Err(e) => respond_json(request, 400, &json!({ "error": format!("{:#}", e) })),
            }
        }
        (Method::Get, p) if p.starts_with("/files/") => {
            let rest = &p["/files/".len()..];
            let mut parts = rest.splitn(2, '/');
            let id = parts.next().unwrap_or("");
            let name = parts.next().unwrap_or("");
            let allowed = [
                "manifest.json",
                "image.png",
                "model.glb",
                "prompt.txt",
                "sculta.sculta",
                "edit.glb",
                "edit.stl",
                "edit.step",
                "edit.3mf",
                "edit.obj",
                "edit.svg",
                "edit.png",
                "spin.gif",
                "anim.glb",
            ];
            if !allowed.contains(&name) {
                respond_json(request, 404, &json!({ "error": "fichier non autorise" }));
                return;
            }
            match pipeline::project_dir(&cfg, id) {
                Ok(dir) => {
                    let file: &Path = &dir.join(name);
                    match fs::read(file) {
                        Ok(bytes) => respond_bytes(request, 200, content_type_for(name), bytes),
                        Err(_) => respond_json(request, 404, &json!({ "error": "fichier absent" })),
                    }
                }
                Err(e) => respond_json(request, 400, &json!({ "error": format!("{:#}", e) })),
            }
        }
        _ => respond_json(request, 404, &json!({ "error": "route inconnue" })),
    }
}
