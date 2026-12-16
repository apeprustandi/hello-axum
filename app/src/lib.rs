use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

// Nomor WhatsApp pemesanan (ganti dengan nomor asli Bakso Pak Amin)
const WA_NUMBER: &str = "6281234567890";

// Ekstensi yang dicek di /domain — sama seperti server (16 TLD Vercel).
const EXTS: &[&str] = &[
    ".agency", ".app", ".co", ".company", ".dev", ".digital", ".info", ".live", ".online", ".pro",
    ".site", ".space", ".store", ".studio", ".tech", ".website",
];

// Kurs perkiraan USD -> IDR untuk estimasi harga (ditampilkan dengan
// label "perkiraan" supaya tidak dikira harga resmi).
const USD_IDR: f64 = 16500.0;

#[derive(Clone, PartialEq, Deserialize)]
struct DomainResult {
    domain: String,
    tld: String,
    available: bool,
    premium: bool,
    price: Option<f64>,
    renewal_price: Option<f64>,
}

#[derive(Clone, PartialEq, Deserialize)]
struct CheckResponse {
    query: String,
    cached: bool,
    results: Vec<DomainResult>,
}

fn format_usd(n: f64) -> String {
    if n.fract() == 0.0 {
        format!("${:.0}", n)
    } else {
        format!("${:.2}", n)
    }
}

fn format_idr_estimate(usd: f64) -> String {
    format_rp((usd * USD_IDR).round() as u32)
}

// Versi URL gambar (?v=...). Naikkan tiap kali file gambar di assets/
// diganti, supaya browser + edge cache tidak menyajikan gambar lama
// (kasus putaran 2: desktop masih mengukur webp lama 720x389 padahal
// file baru 400x400 sudah live karena URL sama + cache 1 tahun).
const IMG_V: &str = "r3";

#[derive(Clone, PartialEq)]
struct MenuItem {
    id: u32,
    name: &'static str,
    desc: &'static str,
    price: u32,
    category: &'static str,
    img: Option<&'static str>,
    badge: Option<&'static str>,
}

const MENU: &[MenuItem] = &[
    MenuItem { id: 1, name: "Bakso Urat Jumbo", desc: "Daging sapi urat pilihan, kenyal gurih, porsi besar.", price: 18000, category: "Bakso", img: Some("/assets/bakso-urat.webp"), badge: Some("Paling Laris") },
    MenuItem { id: 2, name: "Bakso Telur Asin", desc: "Bakso sapi isi telur asin, gurihnya nendang.", price: 20000, category: "Bakso", img: Some("/assets/bakso-telur.webp"), badge: Some("Favorit") },
    MenuItem { id: 3, name: "Bakso Beranak", desc: "Bakso jumbo isi bakso kecil + telur puyuh di dalamnya.", price: 25000, category: "Bakso", img: None, badge: None },
    MenuItem { id: 4, name: "Bakso Iga Sapi", desc: "Iga sapi empuk direbus 8 jam, kuah kaldu pekat.", price: 28000, category: "Bakso", img: None, badge: Some("Premium") },
    MenuItem { id: 5, name: "Mie Ayam Bakso", desc: "Mie kuning kenyal, ayam kecap, + 3 bakso sapi.", price: 17000, category: "Mie", img: Some("/assets/mie-ayam-bakso.webp"), badge: None },
    MenuItem { id: 6, name: "Mie Ayam Bakso Telur", desc: "Mie ayam komplit dengan bakso telur asin.", price: 22000, category: "Mie", img: Some("/assets/mie-ayam-bakso.webp"), badge: None },
    MenuItem { id: 7, name: "Es Teh Manis", desc: "Teh melati diseduh segar, manisnya pas.", price: 5000, category: "Minuman", img: None, badge: None },
    MenuItem { id: 8, name: "Es Jeruk Peras", desc: "Jeruk peras asli, segar pelepas dahaga.", price: 6000, category: "Minuman", img: None, badge: None },
    MenuItem { id: 9, name: "Paket Keluarga", desc: "4 porsi bakso + 4 es teh. Hemat buat rame-rame.", price: 85000, category: "Paket", img: Some("/assets/hero.webp"), badge: Some("Hemat") },
];

const CATEGORIES: &[&str] = &["Semua", "Bakso", "Mie", "Minuman", "Paket"];

const TESTIMONIALS: &[(&str, &str, &str)] = &[
    ("Rina W.", "Pelanggan sejak 2010", "Baksonya konsisten enak dari dulu. Kuahnya gurih banget, bakso uratnya juara. Tiap minggu pasti mampir!"),
    ("Budi S.", "Driver ojol", "Langganan tiap istirahat siang. Porsi besar, harga bersahabat, pelayanan cepat. Bakso iga-nya wajib coba."),
    ("Sari M.", "Ibu rumah tangga", "Pesan paket keluarga buat di rumah, anak-anak suka semua. Pengiriman cepat, masih panas pas sampai."),
];

fn format_rp(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("Rp{out}")
}

fn price_of(id: u32) -> u32 {
    MENU.iter().find(|m| m.id == id).map(|m| m.price).unwrap_or(0)
}

fn name_of(id: u32) -> &'static str {
    MENU.iter().find(|m| m.id == id).map(|m| m.name).unwrap_or("")
}

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}

#[component]
pub fn App() -> impl IntoView {
    // Routing sederhana berdasarkan pathname: /domain menampilkan
    // pemeriksa domain, selain itu landing page bakso. Navigasi antar
    // halaman memakai link biasa (full reload) supaya tidak perlu
    // menambah crate router ke bundle WASM.
    let is_domain = web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .map(|p| p == "/domain" || p.starts_with("/domain/"))
        .unwrap_or(false);

    let cart = RwSignal::new(HashMap::<u32, u32>::new());
    let cart_open = RwSignal::new(false);
    let toast = RwSignal::new(String::new());

    let cart_count = Memo::new(move |_| cart.get().values().sum::<u32>());
    let cart_total = Memo::new(move |_| {
        cart.get().iter().map(|(id, q)| price_of(*id) * q).sum::<u32>()
    });

    let show_toast = move |msg: String| {
        toast.set(msg);
        spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(2200).await;
            toast.set(String::new());
        });
    };

    view! {
        <Navbar cart_count=cart_count cart_open=cart_open is_domain=is_domain />
        <main>
            {if is_domain {
                view! { <DomainChecker /> }.into_any()
            } else {
                view! {
                    <Hero />
                    <Marquee />
                    <Keunggulan />
                    <MenuSection cart=cart show_toast=show_toast />
                    <CaraPesan />
                    <Testimoni />
                    <Lokasi />
                }.into_any()
            }}
        </main>
        <Footer />
        <Show when=move || !is_domain>
            <CartButton cart_count=cart_count cart_total=cart_total cart_open=cart_open />
            <CartDrawer cart=cart cart_total=cart_total cart_open=cart_open />
        </Show>
        <Show when=move || !toast.get().is_empty()>
            <div class="fixed bottom-24 left-1/2 z-[60] -translate-x-1/2 rounded-full bg-stone-900 px-5 py-2.5 text-sm font-semibold text-white shadow-xl">
                {move || toast.get()}
            </div>
        </Show>
    }
}

#[component]
fn Navbar(cart_count: Memo<u32>, cart_open: RwSignal<bool>, is_domain: bool) -> impl IntoView {
    let menu_open = RwSignal::new(false);
    // Link anchor ditulis absolut ("/#menu") supaya tetap benar saat
    // diklik dari halaman /domain.
    let links = [("Beranda", "/"), ("Menu", "/#menu"), ("Tentang", "/#tentang"), ("Testimoni", "/#testimoni"), ("Kontak", "/#kontak"), ("Cek Domain", "/domain")];
    view! {
        <header class="sticky top-0 z-50 border-b border-orange-100 bg-cream/90 backdrop-blur">
            <div class="mx-auto flex max-w-6xl items-center justify-between px-4 py-3">
                <a href="/" class="flex items-center gap-2.5">
                    <span class="flex h-10 w-10 items-center justify-center rounded-full bg-brand-600 text-xl font-extrabold text-white">"B"</span>
                    <span class="leading-tight">
                        <span class="block text-lg font-extrabold tracking-tight">Bakso Pak Amin</span>
                        <span class="block text-xs font-medium text-stone-600">Bakso sapi asli sejak 2004</span>
                    </span>
                </a>
                <nav class="hidden items-center gap-7 text-sm font-semibold text-stone-700 md:flex">
                    {links.into_iter().map(|(label, href)| {
                        let active = (href == "/domain" && is_domain) || (href == "/" && !is_domain);
                        view! {
                            <a href=href class="transition hover:text-brand-600" class:text-brand-600=active>{label}</a>
                        }
                    }).collect::<Vec<_>>()}
                </nav>
                <div class="flex items-center gap-2">
                    <Show when=move || !is_domain>
                        <button
                            on:click=move |_| cart_open.set(true)
                            class="relative flex items-center gap-2 rounded-full bg-brand-600 px-4 py-2 text-sm font-bold text-white shadow-lg shadow-brand-600/25 transition hover:bg-brand-700"
                        >
                            "Keranjang"
                            <span class="flex h-5 min-w-5 items-center justify-center rounded-full bg-white px-1 text-xs font-extrabold text-brand-700">
                                {move || cart_count.get()}
                            </span>
                        </button>
                    </Show>
                    <button
                        on:click=move |_| menu_open.update(|v| *v = !*v)
                        class="rounded-full border border-stone-200 bg-white px-3 py-2 text-sm font-bold md:hidden"
                    >
                        "Menu"
                    </button>
                </div>
            </div>
            <div class:hidden=move || !menu_open.get() class="border-t border-orange-100 bg-cream px-4 py-3 md:hidden">
                <nav class="flex flex-col gap-3 text-sm font-semibold text-stone-700">
                    {links.into_iter().map(|(label, href)| view! {
                        <a href=href on:click=move |_| menu_open.set(false) class="transition hover:text-brand-600">{label}</a>
                    }).collect::<Vec<_>>()}
                </nav>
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
    let (only_available, set_only_available) = signal(false);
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
                "Nama tidak valid. Pakai huruf, angka, dan tanda hubung saja (contoh: baksoamin)."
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

    let visible = move || {
        results
            .get()
            .map(|r| {
                r.results
                    .into_iter()
                    .filter(|d| !only_available.get() || d.available)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let summary = move || {
        results.get().map(|r| {
            let avail: Vec<&DomainResult> = r.results.iter().filter(|d| d.available && !d.premium).collect();
            let cheapest = avail
                .iter()
                .filter_map(|d| d.price)
                .fold(f64::MAX, f64::min);
            let cheapest_text = if cheapest == f64::MAX {
                String::new()
            } else {
                format!(" · termurah {}", format_usd(cheapest))
            };
            format!(
                "{} dari {} tersedia{}",
                avail.len(),
                r.results.len(),
                cheapest_text
            )
        })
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
                    "Ketik nama yang kamu mau — kami cek ketersediaannya di 16 ekstensi, lengkap dengan harga tahun pertama dan perpanjangan."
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
                    prop:value=move || input.get()
                    on:input=move |ev| set_input.set(event_target_value(&ev))
                    placeholder="contoh: baksoamin"
                    autocomplete="off"
                    autocapitalize="off"
                    spellcheck=false
                    aria-label="Nama domain yang dicek"
                    class="flex-1 rounded-full border-2 border-stone-200 bg-white px-5 py-3.5 text-base font-semibold outline-none transition focus:border-brand-600"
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
                    <span class="rounded-full bg-orange-100 px-3 py-1 text-xs font-bold text-stone-700">{*e}</span>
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
                            <div class="animate-pulse rounded-3xl border border-orange-100 bg-white p-5">
                                <div class="h-5 w-2/3 rounded bg-stone-200"></div>
                                <div class="mt-3 h-4 w-1/3 rounded bg-stone-200"></div>
                            </div>
                        }).collect::<Vec<_>>()}
                    </div>
                </div>
            </Show>

            <Show when=move || results.get().is_some() && !loading.get()>
                <div class="mt-10">
                    <div class="flex flex-wrap items-center justify-between gap-3">
                        <p class="text-base font-extrabold">
                            {move || summary().unwrap_or_default()}
                            {move || results.get().map(|r| if r.cached { " · dari cache" } else { "" }).unwrap_or("")}
                        </p>
                        <label class="flex cursor-pointer items-center gap-2 text-sm font-semibold text-stone-700">
                            <input
                                type="checkbox"
                                prop:checked=move || only_available.get()
                                on:change=move |ev| set_only_available.set(event_target_checked(&ev))
                                class="h-4 w-4 accent-red-600"
                            />
                            "Hanya yang tersedia"
                        </label>
                    </div>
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
                                    <article class="rounded-3xl border border-orange-100 bg-white p-5 shadow-sm transition hover:-translate-y-0.5 hover:shadow-xl">
                                        <div class="flex items-start justify-between gap-3">
                                            <div>
                                                <p class="text-base font-extrabold leading-snug break-all">{d.domain.clone()}</p>
                                                <p class="mt-1 text-xs font-semibold text-stone-600">{d.tld.clone()}</p>
                                            </div>
                                            {if d.available && !d.premium {
                                                view! { <span class="whitespace-nowrap rounded-full bg-green-100 px-3 py-1 text-xs font-extrabold text-green-800">"Tersedia"</span> }.into_any()
                                            } else if d.premium {
                                                view! { <span class="whitespace-nowrap rounded-full bg-amber-100 px-3 py-1 text-xs font-extrabold text-amber-800">"Premium"</span> }.into_any()
                                            } else {
                                                view! { <span class="whitespace-nowrap rounded-full bg-stone-200 px-3 py-1 text-xs font-extrabold text-stone-700">"Terpakai"</span> }.into_any()
                                            }}
                                        </div>
                                        <div class="mt-4 flex items-end justify-between gap-3">
                                            <div>
                                                {match (d.price, d.renewal_price) {
                                                    (Some(p), Some(r)) => view! {
                                                        <p class="text-lg font-extrabold text-brand-600">{format_usd(p)}<span class="text-xs font-semibold text-stone-600">" /thn pertama"</span></p>
                                                        <p class="mt-0.5 text-xs text-stone-600">{format!("Perpanjang {}/thn · ≈ {}*", format_usd(r), format_idr_estimate(p))}</p>
                                                    }.into_any(),
                                                    (Some(p), None) => view! {
                                                        <p class="text-lg font-extrabold text-brand-600">{format_usd(p)}<span class="text-xs font-semibold text-stone-600">" /thn pertama"</span></p>
                                                        <p class="mt-0.5 text-xs text-stone-600">{format!("≈ {}*", format_idr_estimate(p))}</p>
                                                    }.into_any(),
                                                    _ => view! {
                                                        <p class="text-sm font-semibold text-stone-600">"Harga tidak ditampilkan"</p>
                                                    }.into_any(),
                                                }}
                                            </div>
                                            <Show when=move || d.available && !d.premium>
                                                <button
                                                    on:click=move |_| copy_domain(domain.get_value())
                                                    class="rounded-full bg-stone-900 px-4 py-2 text-xs font-bold text-white transition hover:bg-brand-600"
                                                >
                                                    {move || if is_copied.get() { "Disalin ✓" } else { "Salin" }}
                                                </button>
                                            </Show>
                                        </div>
                                    </article>
                                }
                            }
                        />
                    </div>
                    <p class="mt-6 text-center text-xs text-stone-600">
                        "* Estimasi rupiah memakai kurs perkiraan Rp16.500 per dolar. Harga asli dalam dolar AS, sesuai Vercel Registrar."
                    </p>
                    <p class="mt-2 text-center text-xs text-stone-600">
                        "Ekstensi .app, .dev, .online, .site, .space, .store, .tech, dan .website bisa diklaim gratis dengan slot Pro Vercel."
                    </p>
                </div>
            </Show>

            <Show when=move || results.get().is_none() && !loading.get() && error.get().is_none()>
                <div class="mx-auto mt-10 max-w-xl rounded-3xl border border-orange-100 bg-white p-6 text-center shadow-sm">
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
fn Hero() -> impl IntoView {
    view! {
        <section id="beranda" class="mx-auto grid max-w-6xl items-center gap-10 px-4 pb-16 pt-12 md:grid-cols-2 md:pt-20">
            <div class="reveal">
                <span class="inline-flex items-center gap-2 rounded-full bg-brand-100 px-4 py-1.5 text-xs font-bold text-brand-700">
                    "★ 4.9 dari 350+ ulasan · Sejak 2004"
                </span>
                <h1 class="mt-5 text-4xl font-extrabold leading-[1.1] tracking-tight sm:text-5xl lg:text-6xl">
                    "Bakso sapi asli, kuah gurih "
                    <span class="text-brand-600">"menggoda."</span>
                </h1>
                <p class="mt-5 max-w-lg text-lg leading-relaxed text-stone-600">
                    "Daging sapi pilihan digiling segar setiap pagi, direbus dalam kaldu 8 jam tanpa pengawet. Sekali coba, pasti balik lagi."
                </p>
                <div class="mt-8 flex flex-wrap items-center gap-3">
                    <a href="#menu" class="rounded-full bg-brand-600 px-6 py-3.5 text-sm font-bold text-white shadow-xl shadow-brand-600/30 transition hover:-translate-y-0.5 hover:bg-brand-700">
                        "Lihat Menu"
                    </a>
                    <a href="#kontak" class="rounded-full border-2 border-stone-900 bg-white px-6 py-3 text-sm font-bold transition hover:bg-stone-900 hover:text-white">
                        "Lokasi & Jam Buka"
                    </a>
                </div>
                <div class="mt-10 grid max-w-md grid-cols-3 gap-4">
                    <StatCounter target=20 suffix="+" label="Tahun berjualan" />
                    <StatCounter target=12500 suffix="+" label="Porsi / bulan" />
                    <StatCounter target=49 suffix="/10" label="Rating pelanggan" decimals=true />
                </div>
            </div>
            <div class="reveal relative">
                <div class="overflow-hidden rounded-[2rem] shadow-2xl shadow-orange-900/20">
                    <img src=format!("/assets/hero.webp?v={}", IMG_V) alt="Semangkuk bakso Pak Amin" fetchpriority="high" width="640" height="480" class="h-80 w-full object-cover sm:h-96 lg:h-[28rem]" />
                </div>
                <div class="animate-float absolute -left-3 top-8 rounded-2xl bg-white px-4 py-3 shadow-xl sm:-left-6">
                    <p class="text-xs font-semibold text-stone-600">"Kuah kaldu"</p>
                    <p class="text-sm font-extrabold">"Direbus 8 jam"</p>
                </div>
                <div class="animate-float-slow absolute -bottom-4 right-4 rounded-2xl bg-white px-4 py-3 shadow-xl">
                    <p class="text-xs font-semibold text-stone-600">"Harga mulai"</p>
                    <p class="text-sm font-extrabold text-brand-600">"Rp5.000"</p>
                </div>
            </div>
        </section>
    }
}

#[component]
fn StatCounter(target: u32, suffix: &'static str, label: &'static str, #[prop(optional)] decimals: bool) -> impl IntoView {
    let (val, set_val) = signal(0u32);
    Effect::new(move |_| {
        let target = target;
        spawn_local(async move {
            let steps = 40u32;
            for i in 1..=steps {
                let v = target * i / steps;
                set_val.set(v);
                gloo_timers::future::TimeoutFuture::new(28).await;
            }
        });
    });
    let text = move || {
        let v = val.get();
        if decimals {
            format!("{}.{}", v / 10, v % 10)
        } else if v >= 1000 {
            format!("{}.{:03}", v / 1000, v % 1000)
        } else {
            v.to_string()
        }
    };
    view! {
        <div>
            <p class="text-2xl font-extrabold tracking-tight sm:text-3xl">
                {text}
                <span class="text-brand-600">{suffix}</span>
            </p>
            <p class="mt-1 text-xs font-medium text-stone-600">{label}</p>
        </div>
    }
}

#[component]
fn Marquee() -> impl IntoView {
    let items = ["Bakso Urat", "Bakso Telur Asin", "Bakso Beranak", "Bakso Iga Sapi", "Mie Ayam Bakso", "Paket Keluarga", "Es Teh Manis"];
    let row = || {
        items
            .iter()
            .map(|i| {
                view! {
                    <span class="mx-4 flex items-center gap-4 text-sm font-extrabold tracking-widest text-white uppercase">
                        {*i} <span class="text-amber-300">"•"</span>
                    </span>
                }
            })
            .collect::<Vec<_>>()
    };
    view! {
        <div class="overflow-hidden bg-brand-700 py-3.5">
            <div class="animate-marquee flex w-max">
                <div class="flex">{row()}</div>
                <div class="flex">{row()}</div>
            </div>
        </div>
    }
}

#[component]
fn Keunggulan() -> impl IntoView {
    let feats = [
        ("Daging Sapi Asli", "100% daging sapi pilihan, digiling segar setiap pagi. Tanpa campuran aneh-aneh."),
        ("Kuah Kaldu 8 Jam", "Tulang sapi direbus perlahan 8 jam sampai kaldunya pekat dan gurih alami."),
        ("Tanpa Pengawet", "Habis dalam sehari, dibuat baru besok pagi. Aman buat anak-anak."),
        ("Harga Bersahabat", "Mulai Rp5.000, porsi besar dan mengenyangkan. Enak tidak harus mahal."),
    ];
    view! {
        <section id="tentang" class="mx-auto max-w-6xl px-4 py-16">
            <div class="reveal text-center">
                <h2 class="text-3xl font-extrabold tracking-tight sm:text-4xl">"Kenapa Bakso Pak Amin?"</h2>
                <p class="mx-auto mt-3 max-w-xl text-stone-700">"Resep keluarga sejak 2004, dipertahankan turun-temurun tanpa kompromi soal rasa."</p>
            </div>
            <div class="mt-10 grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
                {feats.into_iter().enumerate().map(|(i, (title, desc))| view! {
                    <div class="reveal rounded-3xl border border-orange-100 bg-white p-6 shadow-sm transition hover:-translate-y-1 hover:shadow-xl">
                        <span class="flex h-11 w-11 items-center justify-center rounded-2xl bg-brand-600 text-lg font-extrabold text-white">{i + 1}</span>
                        <h3 class="mt-4 text-lg font-bold">{title}</h3>
                        <p class="mt-2 text-sm leading-relaxed text-stone-600">{desc}</p>
                    </div>
                }).collect::<Vec<_>>()}
            </div>
        </section>
    }
}

#[component]
fn MenuSection(cart: RwSignal<HashMap<u32, u32>>, show_toast: impl Fn(String) + Copy + Send + Sync + 'static) -> impl IntoView {
    let (filter, set_filter) = signal("Semua");
    let visible = move || {
        let f = filter.get();
        MENU.iter()
            .filter(|m| f == "Semua" || m.category == f)
            .cloned()
            .collect::<Vec<_>>()
    };
    view! {
        <section id="menu" class="bg-white py-16">
            <div class="mx-auto max-w-6xl px-4">
                <div class="reveal text-center">
                    <h2 class="text-3xl font-extrabold tracking-tight sm:text-4xl">"Menu Andalan"</h2>
                    <p class="mx-auto mt-3 max-w-xl text-stone-600">"Pilih favoritmu, atur jumlahnya, lalu pesan langsung via WhatsApp."</p>
                </div>
                <div class="mt-8 flex flex-wrap justify-center gap-2">
                    {CATEGORIES.iter().map(|c| {
                        let c = *c;
                        view! {
                            <button
                                on:click=move |_| set_filter.set(c)
                                class=("rounded-full px-5 py-2.5 text-sm font-bold transition", move || filter.get() == c)
                                class:bg-brand-600=move || filter.get() == c
                                class:text-white=move || filter.get() == c
                                class:bg-orange-100=move || filter.get() != c
                                class:text-stone-700=move || filter.get() != c
                            >
                                {c}
                            </button>
                        }
                    }).collect::<Vec<_>>()}
                </div>
                <div class="mt-10 grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
                    <For
                        each=visible
                        key=|m| m.id
                        children=move |m| view! { <MenuCard item=m cart=cart show_toast=show_toast /> }
                    />
                </div>
            </div>
        </section>
    }
}

#[component]
fn MenuCard(item: MenuItem, cart: RwSignal<HashMap<u32, u32>>, show_toast: impl Fn(String) + Copy + Send + Sync + 'static) -> impl IntoView {
    let qty = move || cart.get().get(&item.id).copied().unwrap_or(0);
    let item_name = item.name;
    view! {
        <article class="reveal overflow-hidden rounded-3xl border border-orange-100 bg-cream shadow-sm transition hover:-translate-y-1 hover:shadow-xl">
            <div class="relative h-48">
                {match item.img {
                    Some(src) => {
                        let src = format!("{}?v={}", src, IMG_V);
                        view! {
                        <img src=src alt=item.name loading="lazy" decoding="async" width="400" height="400" class="h-full w-full object-cover" />
                    }.into_any()
                    }
                    None => view! {
                        <div class="flex h-full w-full items-center justify-center bg-gradient-to-br from-brand-600 via-red-500 to-amber-500">
                            <span class="text-7xl font-extrabold text-white/90">{item.name.chars().next().unwrap_or('B')}</span>
                        </div>
                    }.into_any(),
                }}
                {item.badge.map(|b| view! {
                    <span class="absolute left-3 top-3 rounded-full bg-amber-400 px-3 py-1 text-xs font-extrabold text-stone-900">{b}</span>
                })}
                <span class="absolute right-3 top-3 rounded-full bg-white/95 px-3 py-1 text-xs font-bold text-stone-700">{item.category}</span>
            </div>
            <div class="p-5">
                <div class="flex items-start justify-between gap-3">
                    <h3 class="text-lg font-bold leading-snug">{item.name}</h3>
                    <p class="whitespace-nowrap text-lg font-extrabold text-brand-600">{format_rp(item.price)}</p>
                </div>
                <p class="mt-2 text-sm leading-relaxed text-stone-600">{item.desc}</p>
                <div class="mt-4 flex items-center justify-between">
                    <Show when=move || qty() == 0 fallback=move || view! {
                        <div class="flex items-center gap-3">
                            <button
                                on:click=move |_| cart.update(|c| {
                                    let e = c.entry(item.id).or_insert(0);
                                    if *e > 0 { *e -= 1; }
                                    if *e == 0 { c.remove(&item.id); }
                                })
                                aria-label=format!("Kurangi jumlah {}", item_name)
                                class="flex h-9 w-9 items-center justify-center rounded-full border border-stone-300 bg-white text-lg font-bold hover:border-brand-600 hover:text-brand-600"
                            >"−"</button>
                            <span class="min-w-6 text-center text-base font-extrabold">{move || qty()}</span>
                            <button
                                on:click=move |_| cart.update(|c| { *c.entry(item.id).or_insert(0) += 1; })
                                aria-label=format!("Tambah jumlah {}", item_name)
                                class="flex h-9 w-9 items-center justify-center rounded-full bg-brand-600 text-lg font-bold text-white hover:bg-brand-700"
                            >"+" </button>
                        </div>
                    }>
                        <button
                            on:click=move |_| {
                                cart.update(|c| { *c.entry(item.id).or_insert(0) += 1; });
                                show_toast(format!("{item_name} masuk keranjang"));
                            }
                            class="rounded-full bg-stone-900 px-5 py-2.5 text-sm font-bold text-white transition hover:bg-brand-600"
                        >
                            "+ Tambah"
                        </button>
                    </Show>
                    <span class="text-xs font-semibold text-stone-600">{move || if qty() > 0 { format!("Subtotal {}", format_rp(item.price * qty())) } else { String::new() }}</span>
                </div>
            </div>
        </article>
    }
}

#[component]
fn CaraPesan() -> impl IntoView {
    let steps = [
        ("1", "Pilih Menu", "Telusuri menu di atas, atur jumlah porsi yang diinginkan."),
        ("2", "Checkout WhatsApp", "Buka keranjang, lalu tekan tombol pesan — pesananmu otomatis terkirim ke WhatsApp kami."),
        ("3", "Diantar / Ambil", "Pesan diantar panas-panas, atau ambil langsung di warung."),
    ];
    view! {
        <section class="mx-auto max-w-6xl px-4 py-16">
            <div class="reveal text-center">
                <h2 class="text-3xl font-extrabold tracking-tight sm:text-4xl">"Cara Pesan, Gampang Banget"</h2>
            </div>
            <div class="mt-10 grid gap-5 md:grid-cols-3">
                {steps.into_iter().map(|(n, title, desc)| view! {
                    <div class="reveal rounded-3xl bg-white p-6 text-center shadow-sm">
                        <span class="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-amber-400 text-xl font-extrabold text-stone-900">{n}</span>
                        <h3 class="mt-4 text-lg font-bold">{title}</h3>
                        <p class="mt-2 text-sm leading-relaxed text-stone-600">{desc}</p>
                    </div>
                }).collect::<Vec<_>>()}
            </div>
        </section>
    }
}

#[component]
fn Testimoni() -> impl IntoView {
    let (idx, set_idx) = signal(0usize);
    Effect::new(move |_| {
        spawn_local(async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(5000).await;
                set_idx.update(|i| *i = (*i + 1) % TESTIMONIALS.len());
            }
        });
    });
    let current = move || TESTIMONIALS[idx.get()];
    view! {
        <section id="testimoni" class="bg-brand-700 py-16 text-white">
            <div class="mx-auto max-w-3xl px-4 text-center">
                <h2 class="reveal text-3xl font-extrabold tracking-tight sm:text-4xl">"Kata Mereka"</h2>
                <div class="reveal mt-8 rounded-3xl bg-white/10 p-8 backdrop-blur">
                    <p class="text-5xl font-extrabold text-amber-300">"“"</p>
                    <p class="text-lg leading-relaxed sm:text-xl">{move || current().0}</p>
                    <p class="mt-6 font-bold">{move || current().1}</p>
                    <p class="text-sm text-red-100">{move || current().2}</p>
                </div>
                <div class="mt-6 flex justify-center gap-2">
                    {TESTIMONIALS.iter().enumerate().map(|(i, _)| view! {
                        // Area sentuh 24x24 px (dot visual tetap 10 px di dalamnya)
                        // agar lolos audit target sentuh Lighthouse.
                        <button
                            on:click=move |_| set_idx.set(i)
                            class=move || if idx.get() == i { "flex h-6 w-10 items-center justify-center" } else { "flex h-6 w-6 items-center justify-center" }
                            aria-label=format!("Testimoni {}", i + 1)
                        >
                            <span class=move || if idx.get() == i { "h-2.5 w-8 rounded-full bg-amber-400 transition-all" } else { "h-2.5 w-2.5 rounded-full bg-white/40 transition-all" } />
                        </button>
                    }).collect::<Vec<_>>()}
                </div>
            </div>
        </section>
    }
}

#[component]
fn Lokasi() -> impl IntoView {
    view! {
        <section id="kontak" class="mx-auto max-w-6xl px-4 py-16">
            <div class="reveal grid gap-8 rounded-[2rem] bg-stone-900 p-8 text-white md:grid-cols-2 md:p-10">
                <div>
                    <h2 class="text-3xl font-extrabold tracking-tight">"Mampir ke Warung"</h2>
                    <p class="mt-3 leading-relaxed text-stone-300">
                        "Warung Bakso Pak Amin buka setiap hari. Dine-in, bungkus, atau pesan antar — semuanya bisa."
                    </p>
                    <ul class="mt-6 space-y-3 text-sm">
                        <li><span class="font-bold text-amber-300">"Alamat: "</span>"Jl. Merdeka No. 88 (dekat alun-alun)"</li>
                        <li><span class="font-bold text-amber-300">"Jam buka: "</span>"Setiap hari, 09.00 – 21.00 WIB"</li>
                        <li><span class="font-bold text-amber-300">"Telepon / WA: "</span>"0812-3456-7890"</li>
                    </ul>
                </div>
                <div class="flex flex-col justify-center gap-3">
                    <a
                        href=format!("https://wa.me/{WA_NUMBER}?text={}", urlencoding::encode("Halo Bakso Pak Amin, saya mau pesan."))
                        target="_blank" rel="noopener"
                        class="rounded-full bg-green-700 px-6 py-3.5 text-center text-sm font-bold text-white shadow-lg transition hover:-translate-y-0.5 hover:bg-green-800"
                    >
                        "Chat WhatsApp"
                    </a>
                    <a href="#menu" class="rounded-full border-2 border-white/40 px-6 py-3 text-center text-sm font-bold transition hover:bg-white hover:text-stone-900">
                        "Pesan dari Menu"
                    </a>
                    <p class="text-center text-xs text-stone-400">"Gratis ongkir radius 3 km, minimal order Rp30.000"</p>
                </div>
            </div>
        </section>
    }
}

#[component]
fn Footer() -> impl IntoView {
    view! {
        <footer class="border-t border-orange-100 bg-white py-8">
            <div class="mx-auto flex max-w-6xl flex-col items-center justify-between gap-3 px-4 text-center sm:flex-row sm:text-left">
                <p class="text-sm font-bold">"Bakso Pak Amin"</p>
                <p class="text-xs text-stone-600">"Bakso sapi asli sejak 2004 · Dibuat segar setiap pagi"</p>
                <p class="text-xs text-stone-600">"© 2026 Bakso Pak Amin"</p>
            </div>
        </footer>
    }
}

#[component]
fn CartButton(cart_count: Memo<u32>, cart_total: Memo<u32>, cart_open: RwSignal<bool>) -> impl IntoView {
    view! {
        <Show when=move || { cart_count.get() > 0 }>
            <button
                on:click=move |_| cart_open.set(true)
                class="fixed bottom-5 right-5 z-50 flex items-center gap-3 rounded-full bg-brand-600 px-5 py-3.5 text-sm font-bold text-white shadow-2xl shadow-brand-600/40 transition hover:-translate-y-0.5 hover:bg-brand-700"
            >
                <span>{move || format!("{} item", cart_count.get())}</span>
                <span class="h-4 w-px bg-white/40"></span>
                <span>{move || format_rp(cart_total.get())}</span>
            </button>
        </Show>
    }
}

#[component]
fn CartDrawer(cart: RwSignal<HashMap<u32, u32>>, cart_total: Memo<u32>, cart_open: RwSignal<bool>) -> impl IntoView {
    let items = move || {
        cart.get()
            .iter()
            .map(|(id, q)| (*id, *q))
            .collect::<Vec<_>>()
    };
    let checkout_url = move || {
        let mut lines = vec!["Halo Bakso Pak Amin, saya mau pesan:".to_string()];
        for (id, q) in cart.get().iter() {
            lines.push(format!("- {} x{} — {}", name_of(*id), q, format_rp(price_of(*id) * q)));
        }
        lines.push(format!("Total: {}", format_rp(cart_total.get())));
        format!(
            "https://wa.me/{WA_NUMBER}?text={}",
            urlencoding::encode(&lines.join("\n"))
        )
    };
    view! {
        <Show when=move || cart_open.get()>
            <div class="fixed inset-0 z-[70] flex justify-end">
                <div class="absolute inset-0 bg-stone-900/60" on:click=move |_| cart_open.set(false)></div>
                <aside class="relative flex h-full w-full max-w-sm flex-col bg-white shadow-2xl">
                    <div class="flex items-center justify-between border-b border-orange-100 px-5 py-4">
                        <h3 class="text-lg font-extrabold">"Keranjang Pesanan"</h3>
                        <button on:click=move |_| cart_open.set(false) class="rounded-full bg-orange-100 px-3 py-1.5 text-sm font-bold hover:bg-orange-200">"Tutup"</button>
                    </div>
                    <div class="flex-1 overflow-y-auto px-5 py-4">
                        <Show
                            when=move || !cart.get().is_empty()
                            fallback=|| view! {
                                <div class="py-16 text-center">
                                    <p class="text-4xl">"🍜"</p>
                                    <p class="mt-4 font-bold">"Keranjang masih kosong"</p>
                                    <p class="mt-1 text-sm text-stone-600">"Yuk pilih menu favoritmu di atas."</p>
                                </div>
                            }
                        >
                            <ul class="space-y-4">
                                {move || items().into_iter().map(|(id, q)| view! {
                                    <li class="flex items-center justify-between gap-3 rounded-2xl bg-cream p-3">
                                        <div>
                                            <p class="text-sm font-bold">{name_of(id)}</p>
                                            <p class="text-xs text-stone-600">{format!("{} / porsi", format_rp(price_of(id)))}</p>
                                        </div>
                                        <div class="flex items-center gap-2">
                                            <button
                                                on:click=move |_| cart.update(|c| {
                                                    let e = c.entry(id).or_insert(0);
                                                    if *e > 0 { *e -= 1; }
                                                    if *e == 0 { c.remove(&id); }
                                                })
                                                aria-label=format!("Kurangi jumlah {}", name_of(id))
                                                class="flex h-8 w-8 items-center justify-center rounded-full border border-stone-300 bg-white font-bold hover:border-brand-600 hover:text-brand-600"
                                            >"−"</button>
                                            <span class="min-w-5 text-center text-sm font-extrabold">{q}</span>
                                            <button
                                                on:click=move |_| cart.update(|c| { *c.entry(id).or_insert(0) += 1; })
                                                aria-label=format!("Tambah jumlah {}", name_of(id))
                                                class="flex h-8 w-8 items-center justify-center rounded-full bg-brand-600 font-bold text-white hover:bg-brand-700"
                                            >"+"</button>
                                        </div>
                                    </li>
                                }).collect::<Vec<_>>()}
                            </ul>
                        </Show>
                    </div>
                    <div class="border-t border-orange-100 px-5 py-4">
                        <div class="flex items-center justify-between text-base font-extrabold">
                            <span>"Total"</span>
                            <span class="text-brand-600">{move || format_rp(cart_total.get())}</span>
                        </div>
                        <a
                            href=checkout_url
                            target="_blank" rel="noopener"
                            class=("mt-4 block rounded-full py-3.5 text-center text-sm font-bold text-white transition", move || cart.get().is_empty())
                            class:bg-green-700=move || !cart.get().is_empty()
                            class:hover:bg-green-800=move || !cart.get().is_empty()
                            class:bg-stone-300=move || cart.get().is_empty()
                            class:pointer-events-none=move || cart.get().is_empty()
                        >
                            "Pesan via WhatsApp"
                        </a>
                    </div>
                </aside>
            </div>
        </Show>
    }
}
