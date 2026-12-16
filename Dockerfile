# syntax=docker/dockerfile:1
FROM rust:bookworm AS builder
WORKDIR /app
# Trunk (prebuilt, tanpa compile) + Bun (untuk Tailwind CLI) + webp (cwebp)
RUN rustup target add wasm32-unknown-unknown \
    && curl -sL -o /tmp/trunk.tar.gz https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz \
    && tar --no-same-owner -xzf /tmp/trunk.tar.gz -C /usr/local/bin trunk \
    && rm /tmp/trunk.tar.gz \
    && curl -fsSL https://bun.sh/install | bash \
    && ln -s /root/.bun/bin/bun /usr/local/bin/bun \
    && apt-get update \
    && apt-get install -y --no-install-recommends webp \
    && rm -rf /var/lib/apt/lists/*
ENV PATH="/root/.bun/bin:$PATH"
COPY Cargo.toml package.json bun.lock ./
COPY server ./server
COPY app ./app
COPY styles ./styles
COPY assets ./assets
# Aset turunan (tidak di-commit ke repo, dibuat saat build):
# - Font Plus Jakarta Sans self-hosted: SATU file variable font (sumbu wght
#   200-800) mencakup semua weight; Google menyajikan URL yang sama untuk
#   tiap weight, jadi cukup satu file, bukan lima.
# - Gambar WebP hasil konversi dari JPG (lebih kecil, tetap tajam).
RUN mkdir -p assets/fonts \
    && curl -fsSL -o assets/fonts/plus-jakarta-sans.woff2 https://fonts.gstatic.com/s/plusjakartasans/v12/LDIoaomQNQcsA88c7O9yZ4KMCoOg4Ko20yw.woff2 \
    && cwebp -q 80 -resize 800 0 assets/hero.jpg -o assets/hero.webp \
    && cwebp -q 80 -resize 720 0 assets/bakso-urat.jpg -o assets/bakso-urat.webp \
    && cwebp -q 80 -resize 720 0 assets/bakso-telur.jpg -o assets/bakso-telur.webp \
    && cwebp -q 80 -resize 720 0 assets/mie-ayam-bakso.jpg -o assets/mie-ayam-bakso.webp
RUN bun install
RUN cargo build --release -p server
WORKDIR /app/app
# filehash default true -> nama file ber-hash (app-<hash>.js), supaya
# server bisa menyetel Cache-Control immutable untuk /pkg/*.
RUN trunk build --release --dist ../dist
WORKDIR /app
# Tailwind HARUS dijalankan lewat Bun: binary CLI-nya punya shebang
# `#!/usr/bin/env node`, dan image rust:bookworm tidak punya Node,
# sehingga eksekusi langsung gagal exit 127 (Portainer 17 Des 04:23).
RUN bun x tailwindcss -i ./styles/input.css -o ./assets/app.css --minify

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/hello-axum /usr/local/bin/hello-axum
COPY --from=builder /app/dist /app/dist
COPY --from=builder /app/assets /app/assets
WORKDIR /app
EXPOSE 3000
CMD ["hello-axum"]
