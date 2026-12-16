# hello-axum

API sederhana Rust + Axum. Satu endpoint:

- `GET /` → `Hello, World!`

## Jalankan lokal

```sh
cargo run
```

Lalu buka http://localhost:3000

## Deploy via Portainer (stack)

Stack ini memakai `docker-compose.yml` (build dari `Dockerfile`, port host `3005` → container `3000`).
