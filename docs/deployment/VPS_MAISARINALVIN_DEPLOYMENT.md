# Panduan Deploy & Update VPS `maisarinalvin` (100% Pure Rust `backend-v2` + PostgreSQL + Cloudflare)

Dokumen ini menjelaskan arsitektur **100% Pure Standalone Rust (`backend-v2`) + PostgreSQL + Flutter Web** di VPS **maisarinalvin** di belakang **Cloudflare Full (Strict) SSL**.

- **Zero PHP-FPM / Laravel Runtime di Produksi**: Seluruh endpoint `/api/v1/*`, `GET /`, `GET /order/{token}`, export CSV/PDF, dashboard, POS, akuntansi, loyalty, dan webhook ditangani langsung oleh binary Rust Axum (`sewaroeng-backend-v2`) di `127.0.0.1:8090`.
- Folder `backend/` hanya digunakan sesekali lewat CLI jika ada migrasi skema database baru (`php artisan migrate`).

---

## Arsitektur di VPS `maisarinalvin`

```text
Internet -> Cloudflare Edge (Proxy Oranye ON, SSL Full Strict)
 └── Nginx (443 SSL Cloudflare Origin Certificate)
      ├── sewaroeng.neuracakrawira.asia -> /var/www/sewaroeng/web-public (Flutter Web)
      └── api-swg.neuracakrawira.asia   -> 127.0.0.1:8090 (100% Pure Rust Axum backend-v2)
                                              └── PostgreSQL 127.0.0.1:5432 (sewaroeng)
```

*(Catatan: Port `8080` pada VPS digunakan layanan lain (`KawalOps`), sehingga SeWaroeng Pure Rust berjalan pada `PORT=8090`.)*

---

## Langkah 1 — Konfigurasi Cloudflare & SSL Origin Certificate

1. Di Cloudflare DNS, aktifkan **Proxy Status = Proxied (awan oranye)** untuk:
   - `sewaroeng.neuracakrawira.asia` -> `<IP_VPS_MAISARINALVIN>`
   - `api-swg.neuracakrawira.asia` -> `<IP_VPS_MAISARINALVIN>`
2. Di Cloudflare **SSL/TLS -> Overview**, pilih **Full (strict)**.
3. Di **SSL/TLS -> Origin Server**, buat Origin Certificate dan simpan ke VPS:
   - `/etc/ssl/cloudflare/origin.pem`
   - `/etc/ssl/cloudflare/origin.key` (`chmod 600`)

---

## Langkah 2 — Konfigurasi `.env` Pure Rust (`backend-v2/.env`)

```dotenv
APP_ENV=production
HOST=127.0.0.1
PORT=8090
DATABASE_URL=postgres://sewaroeng_user:PASSWORD_DB@127.0.0.1:5432/sewaroeng
DB_MAX_CONNECTIONS=20
CORS_ALLOWED_ORIGINS=https://sewaroeng.neuracakrawira.asia
RUST_LOG=info,sewaroeng_backend_v2=info
```

*(Tidak perlu `LARAVEL_UPSTREAM_URL` atau PHP-FPM listener.)*

---

## Langkah 3 — Build Binary Rust & Aktifkan Systemd Service

```bash
cd /var/www/sewaroeng/backend-v2
export PATH="/root/.cargo/bin:$PATH"
cargo build --release
chown -R www-data:www-data /var/www/sewaroeng/backend-v2
chmod 640 /var/www/sewaroeng/backend-v2/.env

cp /var/www/sewaroeng/deploy/systemd/sewaroeng-backend-v2.service /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now sewaroeng-backend-v2
```

---

## Langkah 4 — Render Nginx Pure Rust (Tanpa PHP-FPM)

Gunakan template `deploy/nginx/templates/api-pure-rust.conf.template`:

```bash
export API_HOST="api-swg.neuracakrawira.asia"
envsubst '${API_HOST}' \
  < /var/www/sewaroeng/deploy/nginx/templates/api-pure-rust.conf.template \
  > /etc/nginx/sites-available/sewaroeng-api.conf
ln -sf /etc/nginx/sites-available/sewaroeng-api.conf /etc/nginx/sites-enabled/
nginx -t && systemctl reload nginx
```

---

## Langkah 5 — Verifikasi & Update Harian

- Cek health endpoint HTTPS:
  ```bash
  curl -s https://api-swg.neuracakrawira.asia/api/v1/health ; echo
  ```
  Pastikan response JSON menampilkan `"engine":"rust-axum-v2-standalone"` dan `"database":"ok"`.
- Update dari branch `v2` di VPS `maisarinalvin`:
  ```bash
  cd /var/www/sewaroeng
  git pull origin v2
  cd /var/www/sewaroeng/backend-v2
  sed -i '/^LARAVEL_UPSTREAM_URL=/d' .env
  export PATH="/root/.cargo/bin:$PATH"
  cargo build --release
  chown -R www-data:www-data /var/www/sewaroeng/backend-v2
  systemctl restart sewaroeng-backend-v2
  ```
