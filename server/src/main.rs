use askama::Template;
use axum::{
    extract::State,
    http::{header, Request, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use std::sync::Arc;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;

/// Nama file hasil Trunk (ber-hash, mis. app-<hash>.js) yang ditemukan
/// di dist/ saat startup. Dipakai template agar browser memuat file yang benar.
#[derive(Clone)]
struct AppState {
    js_file: Arc<String>,
    wasm_file: Arc<String>,
    /// 8 karakter hex pertama hash FNV-1a isi assets/app.css — dipakai
    /// sebagai `?v=` pada link stylesheet supaya URL berubah tiap isi
    /// file berubah (cache immutable aman + lewati edge cache basi).
    css_version: Arc<String>,
}

fn find_dist_file(prefix: &str, suffix: &str, fallback: &str) -> String {
    if let Ok(entries) = std::fs::read_dir("dist") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(prefix) && name.ends_with(suffix) {
                return name;
            }
        }
    }
    fallback.to_string()
}

/// Hash FNV-1a 64-bit dari isi file, diambil 8 karakter hex pertama.
/// Deterministik antar restart (tanpa dependensi tambahan), berubah hanya
/// bila isi file berubah.
fn file_version_8(path: &str) -> String {
    let bytes = std::fs::read(path).unwrap_or_default();
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:08x}", (hash >> 32) as u32)
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    title: &'static str,
    js_file: String,
    wasm_file: String,
    css_version: String,
}

async fn index(State(state): State<AppState>) -> Html<String> {
    let page = IndexTemplate {
        title: "Bakso Pak Amin — Bakso Sapi Asli Sejak 2004",
        js_file: state.js_file.to_string(),
        wasm_file: state.wasm_file.to_string(),
        css_version: state.css_version.to_string(),
    };
    Html(page.render().expect("gagal render template"))
}

/// Header cache untuk aset statis:
/// - /pkg/* (JS/WASM ber-hash, immutable): 1 tahun + immutable.
/// - /assets/app.css (berversi ?v=<hash>, immutable): 1 tahun + immutable.
///   Tanpa ?v=, edge cache Cloudflare pernah menyajikan app.css lama dengan
///   max-age=14400 (entri basi dari sebelum middleware ini ada).
/// - /assets/* lain (gambar/font nama stabil): 1 tahun tanpa immutable,
///   supaya masih bisa di-revalidate bila file diganti.
/// - Selain itu (mis. /): tanpa header cache.
async fn cache_headers(req: Request<axum::body::Body>, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let mut res = next.run(req).await;
    if res.status() == StatusCode::OK {
        if path.starts_with("/pkg/") || path == "/assets/app.css" {
            res.headers_mut().insert(
                header::CACHE_CONTROL,
                "public, max-age=31536000, immutable"
                    .parse()
                    .expect("cache-control valid"),
            );
        } else if path.starts_with("/assets/") {
            res.headers_mut().insert(
                header::CACHE_CONTROL,
                "public, max-age=31536000".parse().expect("cache-control valid"),
            );
        }
    }
    res.into_response()
}

#[tokio::main]
async fn main() {
    let state = AppState {
        js_file: Arc::new(find_dist_file("app-", ".js", "app.js")),
        // Nama hasil Trunk: app-<hash>_bg.wasm (hash disisipkan setelah "app",
        // bukan "app_bg-<hash>.wasm").
        wasm_file: Arc::new(find_dist_file("app-", "_bg.wasm", "app_bg.wasm")),
        css_version: Arc::new(file_version_8("assets/app.css")),
    };
    println!("pkg: /pkg/{} + /pkg/{}", state.js_file, state.wasm_file);
    println!("css: /assets/app.css?v={}", state.css_version);

    let app = Router::new()
        .route("/", get(index))
        .nest_service("/pkg", ServeDir::new("dist"))
        .nest_service("/assets", ServeDir::new("assets"))
        .layer(middleware::from_fn(cache_headers))
        .layer(CompressionLayer::new())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("gagal bind port 3000");
    println!("listening on {}", listener.local_addr().unwrap());

    axum::serve(listener, app).await.expect("server error");
}
