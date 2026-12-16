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
    /// Isi assets/app.css dibaca saat startup dan di-inline ke <style>
    /// di template (putaran 3) — menghilangkan request render-blocking
    /// terpisah untuk stylesheet (150 md di mobile).
    css: Arc<String>,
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

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    title: &'static str,
    js_file: String,
    wasm_file: String,
    css: String,
}

async fn index(State(state): State<AppState>) -> Html<String> {
    let page = IndexTemplate {
        title: "Bakso Pak Amin — Bakso Sapi Asli Sejak 2004",
        js_file: state.js_file.to_string(),
        wasm_file: state.wasm_file.to_string(),
        css: state.css.to_string(),
    };
    Html(page.render().expect("gagal render template"))
}

/// Header cache untuk aset statis:
/// - /pkg/* (JS/WASM ber-hash, immutable): 1 tahun + immutable.
/// - /assets/app.css (1 tahun + immutable; dipertahankan walau sejak
///   putaran 3 halaman memakai CSS inline — bila suatu saat kembali
///   di-link sebagai file, cache-nya sudah benar).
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
        css: Arc::new(std::fs::read_to_string("assets/app.css").unwrap_or_default()),
    };
    println!("pkg: /pkg/{} + /pkg/{}", state.js_file, state.wasm_file);
    println!("css: inline {} byte dari assets/app.css", state.css.len());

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
