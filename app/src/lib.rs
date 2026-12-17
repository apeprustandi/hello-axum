use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

// Ekstensi yang dicek — sama seperti server (16 TLD Vercel).
const EXTS: &[&str] = &[
    ".agency", ".app", ".co", ".company", ".dev", ".digital", ".info", ".live", ".online", ".pro",
    ".site", ".space", ".store", ".studio", ".tech", ".website",
];

#[derive(Clone, PartialEq, Deserialize)]
struct DomainResult {
    domain: String,
    tld: String,
    available: bool,
    premium: bool,
}

#[derive(Clone, PartialEq, Deserialize)]
struct CheckResponse {
    query: String,
    cached: bool,
    results: Vec<DomainResult>,
}

#[component]
pub fn App() -> impl IntoView {
    view! {
        <Navbar />
        <main>
            <DomainChecker />
        </main>
        <Footer />
    }
}

/// Entry point WASM: tanpa ini tidak ada yang me-mount App ke <body>,
/// dan LTO membuang semua komponen sebagai dead code (wasm jadi stub
/// ~54 KB, halaman blank — kejadian 17 Des 07:52).
#[wasm_bindgen(start)]
pub fn main() {
    mount_to_body(App);
}

#[component]
fn Navbar() -> impl IntoView {
    view! {
        <header class="sticky top-0 z-50 border-b border-slate-200 bg-white/90 backdrop-blur">
            <div class="mx-auto flex max-w-4xl items-center justify-between px-4 py-3">
                <a href="/" class="flex items-center gap-2.5">
                    <span class="flex h-10 w-10 items-center justify-center rounded-full bg-brand-600 text-white">
                        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" class="h-5 w-5">
                            <circle cx="11" cy="11" r="8" />
                            <path d="m21 21-4.3-4.3" />
                        </svg>
                    </span>
                    <span class="leading-tight">
                        <span class="block text-lg font-extrabold tracking-tight">Cek Domain</span>
                        <span class="block text-xs font-medium text-stone-600">cek.duniakedol.app</span>
                    </span>
                </a>
                <a
                    href="https://duniakedol.store"
                    target="_blank"
                    rel="noopener"
                    class="text-sm font-semibold text-stone-700 transition hover:text-brand-600"
                >
                    "Dunia Kedol ↗"
                </a>
            </div>
        </header>
    }
}

#[component]
fn DomainChecker() -> impl IntoView {
    let (input, set_input) = signal(String::new());
    let (results, set_results) = signal(Option::<CheckResponse>::None);
    let (loading, set_loading) = signal(false);
    let (error, set_error) = signal(Option::<String>::None);
    let (copied, set_copied) = signal(Option::<String>::None);

    let do_search = move |name: String| {
        let name = name.trim().to_lowercase();
        let name = name.split('.').next().unwrap_or("").to_string();
        if name.is_empty()
            || name.len() > 63
            || name.starts_with('-')
            || name.ends_with('-')
            || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            set_error.set(Some(
                "Nama tidak valid. Pakai huruf, angka, dan tanda hubung saja (contoh: tokoku)."
                    .to_string(),
            ));
            return;
        }
        set_loading.set(true);
        set_error.set(None);
        spawn_local(async move {
            let url = format!("/api/domain/check?domain={}", urlencoding::encode(&name));
            let resp = gloo_net::http::Request::get(&url).send().await;
            match resp {
                Ok(r) if r.ok() => match r.json::<CheckResponse>().await {
                    Ok(data) => set_results.set(Some(data)),
                    Err(_) => set_error.set(Some(
                        "Respons server tidak bisa dibaca. Coba lagi.".to_string(),
                    )),
                },
                Ok(_) => set_error.set(Some(
                    "Server mengembalikan error. Coba lagi sebentar.".to_string(),
                )),
                Err(_) => set_error.set(Some(
                    "Tidak bisa menghubungi server. Periksa koneksimu lalu coba lagi.".to_string(),
                )),
            }
            set_loading.set(false);
        });
    };

    // Bila dibuka dengan ?domain=nama, isi input dan langsung cari.
    Effect::new(move |_| {
        if let Some(window) = web_sys::window() {
            if let Ok(search) = window.location().search() {
                for pair in search.trim_start_matches('?').split('&') {
                    if let Some((k, v)) = pair.split_once('=') {
                        if k == "domain" {
                            if let Ok(name) = urlencoding::decode(v) {
                                let name = name.into_owned();
                                if !name.is_empty() {
                                    set_input.set(name.clone());
                                    do_search(name);
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    // Hanya yang tersedia (dan bukan premium) yang ditampilkan.
    let visible = move || {
        results
            .get()
            .map(|r| {
                r.results
                    .into_iter()
                    .filter(|d| d.available && !d.premium)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let summary = move || {
        results
            .get()
            .map(|r| {
                let n = r.results.iter().filter(|d| d.available && !d.premium).count();
                format!("{} tersedia", n)
            })
            .unwrap_or_default()
    };

    let copy_domain = move |domain: String| {
        let d = domain.clone();
        spawn_local(async move {
            let mut ok = false;
            if let Some(window) = web_sys::window() {
                let clipboard = window.navigator().clipboard();
                if JsFuture::from(clipboard.write_text(&d)).await.is_ok() {
                    ok = true;
                }
            }
            if ok {
                set_copied.set(Some(d.clone()));
                let d2 = d;
                spawn_local(async move {
                    gloo_timers::future::TimeoutFuture::new(1500).await;
                    set_copied.update(|c| {
                        if *c == Some(d2.clone()) {
                            *c = None;
                        }
                    });
                });
            }
        });
    };

    view! {
        <section class="mx-auto max-w-4xl px-4 pb-20 pt-12 md:pt-16">
            <div class="reveal text-center">
                <span class="inline-flex items-center gap-2 rounded-full bg-brand-100 px-4 py-1.5 text-xs font-bold text-brand-700">
                    "16 ekstensi dicek sekaligus"
                </span>
                <h1 class="mt-5 text-4xl font-extrabold leading-[1.1] tracking-tight sm:text-5xl">
                    "Cek Domain"
                </h1>
                <p class="mx-auto mt-4 max-w-xl text-lg leading-relaxed text-stone-600">
                    "Ketik nama yang kamu mau — kami cek ketersediaannya di 16 ekstensi sekaligus."
                </p>
            </div>

            <form
                class="reveal mx-auto mt-8 flex max-w-xl flex-col gap-3 sm:flex-row"
                on:submit=move |ev| {
                    ev.prevent_default();
                    do_search(input.get());
                }
            >
                <input
                    type="text"
                    placeholder="Nama domain yang dicek"
                    prop:value=move || input.get()
                    on:input=move |ev| set_input.set(event_target_value(&ev))
                    class="min-w-0 flex-1 rounded-full border border-slate-200 bg-white px-5 py-3.5 text-base outline-none transition placeholder:text-stone-400 focus:border-brand-500 focus:ring-4 focus:ring-brand-500/15"
                />
                <button
                    type="submit"
                    disabled=move || loading.get()
                    class="rounded-full bg-brand-600 px-8 py-3.5 text-sm font-bold text-white shadow-xl shadow-brand-600/30 transition hover:bg-brand-700 disabled:opacity-60"
                >
                    {move || if loading.get() { "Mengecek…" } else { "Cek Domain" }}
                </button>
            </form>

            <div class="mt-5 flex flex-wrap justify-center gap-2">
                {EXTS.iter().map(|e| view! {
                    <span class="rounded-full bg-brand-100 px-3 py-1 text-xs font-bold text-stone-700">{*e}</span>
                }).collect::<Vec<_>>()}
            </div>

            <Show when=move || error.get().is_some()>
                <div class="mx-auto mt-8 max-w-xl rounded-3xl border border-red-200 bg-red-50 p-5 text-center">
                    <p class="text-sm font-bold text-red-700">{move || error.get().unwrap_or_default()}</p>
                    <button
                        on:click=move |_| do_search(input.get())
                        class="mt-3 rounded-full bg-red-600 px-5 py-2 text-sm font-bold text-white hover:bg-red-700"
                    >
                        "Coba Lagi"
                    </button>
                </div>
            </Show>

            <Show when=move || loading.get()>
                <div class="mt-10 text-center">
                    <p class="text-sm font-semibold text-stone-600">"Mengecek 16 ekstensi di Vercel…"</p>
                    <div class="mt-6 grid gap-4 sm:grid-cols-2">
                        {(0..6).map(|_| view! {
                            <div class="animate-pulse rounded-3xl border border-slate-200 bg-white p-5">
                                <div class="h-5 w-2/3 rounded bg-stone-200"></div>
                                <div class="mt-3 h-4 w-1/3 rounded bg-stone-200"></div>
                            </div>
                        }).collect::<Vec<_>>()}
                    </div>
                </div>
            </Show>

            <Show when=move || results.get().is_some() && !loading.get()>
                <div class="mt-10">
                    <p class="text-base font-extrabold">
                        {move || summary()}
                    </p>
                    <Show
                        when=move || !visible().is_empty()
                        fallback=|| view! {
                            <div class="mt-5 rounded-3xl border border-slate-200 bg-white p-6 text-center shadow-sm">
                                <p class="font-bold">"Tidak ada yang tersedia"</p>
                                <p class="mt-1 text-sm text-stone-600">"Semua 16 ekstensi sudah terpakai untuk nama ini. Coba nama lain."</p>
                            </div>
                        }
                    >
                        <div class="mt-5 grid gap-4 sm:grid-cols-2">
                            <For
                                each=visible
                                key=|d| d.domain.clone()
                                children=move |d| {
                                    let domain = StoredValue::new(d.domain.clone());
                                    let domain_for_check = d.domain.clone();
                                    let is_copied = Memo::new(move |_| {
                                        copied.get() == Some(domain_for_check.clone())
                                    });
                                    view! {
                                        <article class="flex items-center justify-between gap-3 rounded-3xl border border-slate-200 bg-white p-5 shadow-sm transition hover:-translate-y-0.5 hover:shadow-xl">
                                            <div>
                                                <p class="text-base font-extrabold leading-snug break-all">{d.domain.clone()}</p>
                                                <p class="mt-1 text-xs font-semibold text-stone-600">{d.tld.clone()}</p>
                                            </div>
                                            <div class="flex shrink-0 items-center gap-2">
                                                <span class="whitespace-nowrap rounded-full bg-green-100 px-3 py-1 text-xs font-extrabold text-green-800">"Tersedia"</span>
                                                <button
                                                    on:click=move |_| copy_domain(domain.get_value())
                                                    class="rounded-full bg-stone-900 px-4 py-2 text-xs font-bold text-white transition hover:bg-brand-600"
                                                >
                                                    {move || if is_copied.get() { "Disalin ✓" } else { "Salin" }}
                                                </button>
                                            </div>
                                        </article>
                                    }
                                }
                            />
                        </div>
                    </Show>
                </div>
            </Show>

            <Show when=move || results.get().is_none() && !loading.get() && error.get().is_none()>
                <div class="mx-auto mt-10 max-w-xl rounded-3xl border border-slate-200 bg-white p-6 text-center shadow-sm">
                    <p class="text-3xl">"🔍"</p>
                    <p class="mt-3 font-bold">"Belum ada pencarian"</p>
                    <p class="mt-1 text-sm leading-relaxed text-stone-600">
                        "Coba nama usahamu, nama panggilan, atau kata yang mudah diingat. Nama yang pendek dan tanpa angka biasanya paling cepat laku."
                    </p>
                </div>
            </Show>
        </section>
    }
}

#[component]
fn Footer() -> impl IntoView {
    view! {
        <footer class="border-t border-slate-200 bg-white">
            <div class="mx-auto max-w-4xl px-4 py-8 text-center">
                <p class="text-sm font-bold">"Cek Domain"</p>
                <p class="mt-1 text-xs leading-relaxed text-stone-600">
                    "Cek ketersediaan nama domain di 16 ekstensi sekaligus."
                </p>
                <p class="mt-3 text-xs text-stone-600">
                    "© 2026 Cek Domain · cek.duniakedol.app · Bagian dari "
                    <a href="https://duniakedol.store" target="_blank" rel="noopener" class="font-semibold text-brand-600 hover:underline">"Dunia Kedol"</a>
                </p>
            </div>
        </footer>
    }
}
