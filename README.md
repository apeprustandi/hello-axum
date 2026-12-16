# Bakso Pak Amin

Landing page penjualan Bakso Pak Amin — bakso sapi asli sejak 2004.

## Stack

- **Server:** Rust + Axum 0.8, template HTML via **Askama**
- **Interaktif/animasi:** **Leptos 0.8** (CSR, WebAssembly) — filter menu, keranjang, counter statistik, carousel testimoni
- **Styling:** **Tailwind CSS v4** (dikompilasi dengan Tailwind CLI saat build)
- **Deploy:** Docker + Portainer stack (Git, auto-update polling 5 menit)

## Struktur

- `server/` — server Axum + template Askama (`server/templates/index.html`)
- `app/` — aplikasi Leptos (komponen landing page + pemeriksa domain)
- `styles/input.css` — Tailwind v4 + tema & animasi kustom
- `assets/` — gambar + `app.css` hasil kompilasi Tailwind (dibangun saat build)

## Cek Domain (`/domain`)

Halaman pemeriksa domain, seperti repo `cek-domain-api` tapi lebih lengkap:

- `GET /domain` — halaman interaktif (Leptos)
- `GET /api/domain/check?domain=<nama>` — API server: memanggil
  `POST https://api.vercel.com/v1/registrar/domains/search` (tanpa token)
  untuk 16 ekstensi sekaligus (`.agency` `.app` `.co` `.company` `.dev`
  `.digital` `.info` `.live` `.online` `.pro` `.site` `.space` `.store`
  `.studio` `.tech` `.website`), lalu mengembalikan semua hasil —
  tersedia / terpakai / premium — beserta harga tahun pertama dan
  perpanjangan (USD) dari Vercel. Hasil diurutkan: tersedia dulu, lalu
  termurah. Hasil yang sama di-cache 5 menit di memori server.
- Halaman menampilkan harga + estimasi rupiah (kurs perkiraan Rp16.500),
  filter "hanya yang tersedia", tombol salin per domain, dan mendukung
  `?domain=<nama>` untuk pencarian langsung.

## Jalankan lokal

```sh
cargo build --release -p server
trunk build app/index.html --release --filehash false --dist dist
tailwindcss -i ./styles/input.css -o ./assets/app.css --minify
./target/release/hello-axum
```

Lalu buka http://localhost:3000

## Catatan

- Nomor WhatsApp pemesanan ada di `app/src/lib.rs` (konstanta `WA_NUMBER`) dan di
  `app/src/lib.rs` bagian Lokasi — ganti dengan nomor asli sebelum dipakai jualan.
- Alamat warung di bagian Lokasi masih contoh — sesuaikan dengan alamat asli.
