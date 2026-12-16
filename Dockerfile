# syntax=docker/dockerfile:1
FROM rust:bookworm AS builder
WORKDIR /app
# Trunk (prebuilt, tanpa compile) + Bun (untuk Tailwind CLI)
RUN rustup target add wasm32-unknown-unknown \
    && curl -sL -o /tmp/trunk.tar.gz https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz \
    && tar --no-same-owner -xzf /tmp/trunk.tar.gz -C /usr/local/bin trunk \
    && rm /tmp/trunk.tar.gz \
    && curl -fsSL https://bun.sh/install | bash \
    && ln -s /root/.bun/bin/bun /usr/local/bin/bun
ENV PATH="/root/.bun/bin:$PATH"
COPY Cargo.toml package.json bun.lock ./
COPY server ./server
COPY app ./app
COPY styles ./styles
COPY assets ./assets
RUN bun install
RUN cargo build --release -p server
WORKDIR /app/app
RUN trunk build --release --filehash false --dist ../dist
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
