# Cek Domain — cek.duniakedol.app

Pemeriksa ketersediaan nama domain di 16 ekstensi sekaligus. Dulu situs ini
landing page Bakso Pak Amin; sejak 17 Des 2026 halaman utama diganti penuh
menjadi pemeriksa domain (landing page bakso + gambarnya dihapus).

## Stack

- **Server:** Rust + Axum 0.8, template HTML via **Askama**
- **Interaktif:** **Leptos 0.8** (CSR, WebAssembly) — pemeriksa domain
- **Styling:** **Tailwind CSS v4** (dikompilasi dengan Tailwind CLI saat build)
- **Deploy:** Docker + Portainer stack (Git, auto-update polling 5 menit)

## Struktur

- `server/` — server Axum + template Askama (`server/templates/index.html`)
- `app/` — aplikasi Leptos (pemeriksa domain)
- `styles/input.css` — Tailwind v4 + tema kustom (brand biru)
- `assets/` — font + `app.css` hasil kompilasi Tailwind (dibangun saat build)

## Cek Domain (halaman utama `/`)

Halaman pemeriksa domain, seperti repo `cek-domain-api` tapi lebih lengkap:

- `GET /` — halaman interaktif (Leptos). Rute lama `/domain` juga
  menyajikan halaman yang sama (tanpa redirect); rute utamanya `/`.
- `GET /api/domain/check?domain=<nama>` — API server: memanggil
  `POST https://api.vercel.com/v1/registrar/domains/search` (tanpa token)
  untuk 16 ekstensi sekaligus (`.agency` `.app` `.co` `.company` `.dev`
  `.digital` `.info` `.live` `.online` `.pro` `.site` `.space` `.store`
  `.studio` `.tech` `.website`), lalu mengembalikan semua hasil —
  tersedia / terpakai / premium — beserta harga tahun pertama dan
  perpanjangan (USD) dari Vercel. Hasil diurutkan: tersedia dulu, lalu
  termurah. Hasil yang sama di-cache 5 menit di memori server.
- Halaman HANYA menampilkan nama domain + status "Tersedia" (yang
  terpakai/premium disembunyikan) + tombol Salin per domain; harga tidak
  ditampilkan di halaman, hanya ada di respons JSON API. Mendukung
  `?domain=<nama>` untuk pencarian langsung.

## Jalankan lokal

```sh
cargo build --release -p server
trunk build app/index.html --release --filehash false --dist dist
tailwindcss -i ./styles/input.css -o ./assets/app.css --minify
./target/release/hello-axum
```

Lalu buka http://localhost:3000
