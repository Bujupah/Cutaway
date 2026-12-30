//! The browser build, served from `/web`.
use axum::{
    body::Body,
    extract::Request,
    http::{header, HeaderValue, StatusCode, Uri},
    response::{IntoResponse, Redirect, Response},
};
use std::path::{Component, Path, PathBuf};

pub fn dir() -> PathBuf {
    if let Ok(p) = std::env::var("CUTAWAY_WEB") {
        let p = PathBuf::from(p);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    for candidate in ["web", "target/web"] {
        let path = PathBuf::from(candidate);
        if path.join("index.html").is_file() {
            return path;
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe.parent()
    {
        for candidate in [root.join("web"), root.join("../web"), root.join("../../web")] {
            if candidate.join("index.html").is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from("web")
}

pub async fn redirect() -> Redirect {
    Redirect::permanent("/web/")
}

pub async fn file(req: Request) -> Response {
    serve(req.uri()).await
}

async fn serve(uri: &Uri) -> Response {
    let root = dir();
    let rel = uri.path().strip_prefix("/web").unwrap_or(uri.path()).trim_start_matches('/');
    let rel = if rel.is_empty() { "index.html" } else { rel };
    let Some(path) = safe_join(&root, rel) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match tokio::fs::read(&path).await {
        Ok(bytes) => {
            let mime = mime(path.extension().and_then(|e| e.to_str()).unwrap_or(""));
            let cache = if rel.ends_with(".wasm") || rel.ends_with(".js") || rel.contains('.') && !rel.ends_with(".html") {
                "public, max-age=3600"
            } else {
                "no-store"
            };
            (
                [
                    (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
                    (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
                ],
                Body::from(bytes),
            )
                .into_response()
        }
        Err(_) if !root.join("index.html").is_file() => (
            StatusCode::SERVICE_UNAVAILABLE,
            "The web build is not installed. Run python3 packaging/web.py, then restart the server.\n",
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    let mut out = root.to_path_buf();
    for c in Path::new(rel).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

fn mime(ext: &str) -> &'static str {
    match ext {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "json" => "application/json",
        "css" => "text/css; charset=utf-8",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        "bin" => "application/octet-stream",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
