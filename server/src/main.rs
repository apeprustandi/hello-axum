use askama::Template;
use axum::{
    extract::{Query, State},
    http::{header, Request, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Json, Response},
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;

/// Ekstensi yang dicek di /domain — sama seperti repo cek-domain-api
/// (server.js, branch main): 16 TLD yang didukung Vercel Registrar.
const EXTS: &[&str] = &[
    ".agency", ".app", ".co", ".company", ".dev", ".digital", ".info", ".live", ".online", ".pro",
    ".site", ".space", ".store", ".studio", ".tech", ".website",
];

/// Endpoint pencarian Vercel Registrar — publik, tanpa token
/// (dipakai repo cek-domain-api persis seperti ini).
const VERCEL_SEARCH_URL: &str = "https://api.vercel.com/v1/registrar/domains/search";

/// Hasil cek nama yang sama di-cache 5 menit supaya pencarian berulang
/// tidak menghantam API Vercel terus-menerus.
const CACHE_TTL: Duration = Duration::from_secs(300);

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
    /// HTTP client untuk panggilan ke API Vercel (cek domain).
    http: reqwest::Client,
    /// Cache hasil cek domain: nama bersih -> (waktu simpan, hasil).
    domain_cache: Arc<Mutex<HashMap<String, (Instant, Vec<DomainResult>)>>>,
}

/// Satu baris hasil dari API Vercel. `price`/`renewal_price` dalam USD
/// untuk tahun pertama / perpanjangan — repo cek-domain-api membuang
/// keduanya, di sini ditampilkan (lebih bagus).
#[derive(Deserialize, Clone)]
struct VercelDomain {
    #[serde(default, alias = "name")]
    domain: String,
    #[serde(default)]
    available: bool,
    #[serde(default)]
    premium: bool,
    #[serde(default)]
    price: Option<f64>,
    #[serde(default, rename = "renewalPrice")]
    renewal_price: Option<f64>,
}

#[derive(Deserialize)]
struct VercelSearchResponse {
    #[serde(default)]
    results: Vec<VercelDomain>,
    #[serde(default)]
    domains: Vec<VercelDomain>,
}

#[derive(Serialize, Clone)]
struct DomainResult {
    domain: String,
    tld: String,
    available: bool,
    premium: bool,
    price: Option<f64>,
    renewal_price: Option<f64>,
}

#[derive(Serialize)]
struct CheckResponse {
    query: String,
    cached: bool,
    results: Vec<DomainResult>,
}

#[derive(Deserialize)]
struct CheckQuery {
    domain: String,
}

/// Bersihkan input jadi nama domain yang valid: huruf kecil, buang spasi,
/// buang bagian TLD bila user mengetik "nama.com", hanya [a-z0-9-],
/// panjang 1-63, tidak diawali/diakhiri '-'. None bila tidak valid.
fn clean_name(raw: &str) -> Option<String> {
    let base = raw.trim().to_lowercase();
    let base = base.split('.').next().unwrap_or("");
    if base.is_empty() || base.len() > 63 {
        return None;
    }
    if base.starts_with('-') || base.ends_with('-') {
        return None;
    }
    if !base.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        return None;
    }
    Some(base.to_string())
}

async fn check_domain(
    State(state): State<AppState>,
    Query(q): Query<CheckQuery>,
) -> Result<Json<CheckResponse>, (StatusCode, Json<serde_json::Value>)> {
    let err = |msg: &str| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
    };
    let Some(name) = clean_name(&q.domain) else {
        return Err(err(
            "Nama domain tidak valid. Pakai huruf, angka, dan tanda hubung saja (contoh: baksoamin).",
        ));
    };

    // Cache dulu: hit berarti tidak perlu memanggil Vercel lagi.
    {
        let cache = state.domain_cache.lock().await;
        if let Some((saved_at, results)) = cache.get(&name) {
            if saved_at.elapsed() < CACHE_TTL {
                return Ok(Json(CheckResponse {
                    query: name,
                    cached: true,
                    results: results.clone(),
                }));
            }
        }
    }

    let targets: Vec<String> = EXTS.iter().map(|ext| format!("{name}{ext}")).collect();
    let resp = state
        .http
        .post(VERCEL_SEARCH_URL)
        .json(&serde_json::json!({ "domains": targets }))
        .send()
        .await;
    let Ok(resp) = resp else {
        return Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": "Gagal menghubungi API Vercel. Coba lagi sebentar." })),
        ));
    };
    if !resp.status().is_success() {
        return Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": "API Vercel mengembalikan error. Coba lagi sebentar." })),
        ));
    }
    let parsed: VercelSearchResponse = match resp.json().await {
        Ok(p) => p,
        Err(_) => {
            return Err((
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": "Respons API Vercel tidak bisa dibaca." })),
            ));
        }
    };
    let mut all = parsed.results;
    all.extend(parsed.domains);

    let mut results: Vec<DomainResult> = all
        .into_iter()
        .filter_map(|d| {
            let tld = EXTS
                .iter()
                .find(|ext| d.domain.ends_with(*ext))
                .map(|e| e.to_string())?;
            Some(DomainResult {
                domain: d.domain,
                tld,
                available: d.available,
                premium: d.premium,
                price: d.price,
                renewal_price: d.renewal_price,
            })
        })
        .collect();
    // Tersedia dulu, bukan premium dulu, lalu harga termurah.
    // Harga None (tidak diketahui) dianggap paling mahal.
    results.sort_by(|a, b| {
        b.available
            .cmp(&a.available)
            .then(a.premium.cmp(&b.premium))
            .then(
                a.price
                    .unwrap_or(f64::MAX)
                    .partial_cmp(&b.price.unwrap_or(f64::MAX))
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });

    {
        let mut cache = state.domain_cache.lock().await;
        cache.insert(name.clone(), (Instant::now(), results.clone()));
    }

    Ok(Json(CheckResponse {
        query: name,
        cached: false,
        results,
    }))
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
    description: &'static str,
    /// Halaman /domain tidak butuh gambar hero — jangan preload.
    preload_hero: bool,
    js_file: String,
    wasm_file: String,
    css: String,
}

async fn index(State(state): State<AppState>) -> Html<String> {
    let page = IndexTemplate {
        title: "Bakso Pak Amin — Bakso Sapi Asli Sejak 2004",
        description: "Bakso Pak Amin — Bakso sapi asli sejak 2004. Daging sapi pilihan, kuah kaldu 8 jam, tanpa pengawet. Pesan antar via WhatsApp.",
        preload_hero: true,
        js_file: state.js_file.to_string(),
        wasm_file: state.wasm_file.to_string(),
        css: state.css.to_string(),
    };
    Html(page.render().expect("gagal render template"))
}

async fn domain_page(State(state): State<AppState>) -> Html<String> {
    let page = IndexTemplate {
        title: "Cek Domain — Cari Nama Domain Tersedia",
        description: "Cek ketersediaan nama domain di 16 ekstensi sekaligus, lengkap dengan harga tahun pertama dan perpanjangan.",
        preload_hero: false,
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
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("gagal membuat HTTP client"),
        domain_cache: Arc::new(Mutex::new(HashMap::new())),
    };
    println!("pkg: /pkg/{} + /pkg/{}", state.js_file, state.wasm_file);
    println!("css: inline {} byte dari assets/app.css", state.css.len());

    let app = Router::new()
        .route("/", get(index))
        .route("/domain", get(domain_page))
        .route("/api/domain/check", get(check_domain))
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
