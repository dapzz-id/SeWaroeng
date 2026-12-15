# Panduan Upload & Deploy Awal ke VPS `maisarinalvin` (Rust `backend-v2` + Laravel + PostgreSQL)

Dokumen ini menjelaskan langkah demi langkah untuk meng-upload dan men-deploy SeWaroeng dari awal ke VPS **maisarinalvin** dengan arsitektur **Hybrid Rust (`backend-v2`) + Laravel (`backend`) + PostgreSQL + Flutter Web**.

---

## Arsitektur di VPS `maisarinalvin`

```text
Internet (HTTPS 443 via Nginx + Let's Encrypt)
 ├── sewaroeng.<domain>       -> /var/www/sewaroeng/frontend/build/web (Flutter Web)
 └── api.<domain>             -> 127.0.0.1:8080 (Rust backend-v2 / Axum)
                                     ├── Hot-path API (/health, /auth, /tenants, /platform, /catalog, /inventory, /opnames) -> PostgreSQL 127.0.0.1:5432
                                     └── Fallback routes (PDF export, webhooks, QR Blade, dll.) -> 127.0.0.1:8000 (Laravel PHP-FPM internal)
```

---

## Langkah 1 — Persiapan DNS & Akses SSH

1. Di panel DNS domain Anda, arahkan **A Record** ke IP publik VPS `maisarinalvin`:
   - `sewaroeng.<domain-anda>` -> `<IP_VPS_MAISARINALVIN>`
   - `api.<domain-anda>` -> `<IP_VPS_MAISARINALVIN>`
2. Masuk ke VPS via SSH:
   ```bash
   ssh root@<IP_VPS_MAISARINALVIN>
   ```

---

## Langkah 2 — Clone Repository dari GitHub & Bootstrap Server

1. Clone repo ke `/var/www/sewaroeng`:
   ```bash
   mkdir -p /var/www
   git clone -b v2 https://github.com/dapzz-id/SeWaroeng.git /var/www/sewaroeng
   cd /var/www/sewaroeng
   ```
2. Jalankan script bootstrap (menginstall PostgreSQL, PHP-FPM, Composer, Node.js, Rust, Nginx, Certbot, UFW):
   ```bash
   sudo bash deploy/bootstrap-vps-maisarinalvin.sh
   export PATH="/root/.cargo/bin:$PATH"
   ```

---

## Langkah 3 — Setup Database PostgreSQL & Migrasi Laravel

1. Masuk ke PostgreSQL dan buat user + database:
   ```bash
   sudo -u postgres psql
   ```
   Lalu jalankan di prompt `psql`:
   ```sql
   CREATE USER sewaroeng_user WITH PASSWORD 'GANTI_DENGAN_PASSWORD_KUAT';
   CREATE DATABASE sewaroeng OWNER sewaroeng_user;
   \c sewaroeng
   CREATE EXTENSION IF NOT EXISTS btree_gist;
   GRANT ALL PRIVILEGES ON DATABASE sewaroeng TO sewaroeng_user;
   \q
   ```
   *(Catatan: Jika tabel menggunakan `FORCE ROW LEVEL SECURITY`, pastikan user DB atau role memiliki `BYPASSRLS` jika dibutuhkan oleh migrasi/seeder, atau gunakan role owner/superuser khusus aplikasi di network internal loopback.)*

2. Konfigurasi Laravel (`backend/`) untuk migrasi, seeder, queue worker, dan internal upstream:
   ```bash
   cd /var/www/sewaroeng/backend
   cp .env.example .env
   nano .env
   ```
   Pastikan nilai minimal di `backend/.env`:
   ```dotenv
   APP_ENV=production
   APP_DEBUG=false
   APP_URL=https://api.<domain-anda>
   DB_CONNECTION=pgsql
   DB_HOST=127.0.0.1
   DB_PORT=5432
   DB_DATABASE=sewaroeng
   DB_USERNAME=sewaroeng_user
   DB_PASSWORD=GANTI_DENGAN_PASSWORD_KUAT
   SESSION_DRIVER=database
   QUEUE_CONNECTION=database
   CACHE_STORE=database
   ```

3. Install dependensi PHP & Bootstrap assets, lalu jalankan migrasi & seeder:
   ```bash
   composer install --no-dev --optimize-autoloader
   php artisan key:generate --force
   npm ci && npm run build
   php artisan migrate --force
   php artisan db:seed --force
   # Opsional jika ingin akun demo awal (admin@sewaroeng.id / owner@sewaroeng.id / kasir@sewaroeng.id):
   # php artisan db:seed --class=DemoSeeder --force
   php artisan config:cache
   php artisan route:cache
   chown -R www-data:www-data /var/www/sewaroeng/backend/storage /var/www/sewaroeng/backend/bootstrap/cache
   ```

---

## Langkah 4 — Build & Jalankan Rust `backend-v2`

1. Konfigurasi environment `backend-v2`:
   ```bash
   cd /var/www/sewaroeng/backend-v2
   cp .env.example .env
   nano .env
   ```
   Isi `backend-v2/.env`:
   ```dotenv
   APP_ENV=production
   HOST=127.0.0.1
   PORT=8080
   DATABASE_URL=postgres://sewaroeng_user:GANTI_DENGAN_PASSWORD_KUAT@127.0.0.1:5432/sewaroeng
   DB_MAX_CONNECTIONS=20
   LARAVEL_UPSTREAM_URL=http://127.0.0.1:8000
   CORS_ALLOWED_ORIGINS=https://sewaroeng.<domain-anda>
   RUST_LOG=info,sewaroeng_backend_v2=info
   ```

2. Build binary rilis Rust:
   ```bash
   cargo build --release
   ```

3. Pasang & aktifkan service systemd `sewaroeng-backend-v2.service`:
   ```bash
   cp /var/www/sewaroeng/deploy/systemd/sewaroeng-backend-v2.service /etc/systemd/system/
   systemctl daemon-reload
   systemctl enable --now sewaroeng-backend-v2
   systemctl status sewaroeng-backend-v2
   ```

4. Verifikasi Rust API langsung di VPS:
   ```bash
   curl -i http://127.0.0.1:8080/api/v1/health
   ```
   Pastikan respon mengembalikan `"engine":"rust-axum-v2"` dan `"database":"ok"`.

---

## Langkah 5 — Build & Upload Flutter Web (`frontend/`)

Jalankan di komputer lokal Anda (atau di VPS jika Flutter terpasang), lalu upload folder `frontend/build/web` ke VPS:

```powershell
# Di komputer lokal Windows (folder d:\A\SeWaroeng\frontend):
flutter build web --release --dart-define=API_BASE_URL=https://api.<domain-anda>
scp -r build/web/* root@<IP_VPS_MAISARINALVIN>:/var/www/sewaroeng/web-public/
```

Pastikan di VPS permission foldernya benar:
```bash
mkdir -p /var/www/sewaroeng/web-public
chown -R www-data:www-data /var/www/sewaroeng/web-public
```

---

## Langkah 6 — Konfigurasi Nginx + HTTPS (Certbot)

1. Cek socket PHP-FPM yang terpasang:
   ```bash
   ls /run/php/
   ```
   *(Misal: `/run/php/php8.3-fpm.sock` atau `/run/php/php8.4-fpm.sock`)*

2. Render konfigurasi Nginx API Hybrid Rust (`api.<domain-anda>`) dari template:
   ```bash
   export API_HOST="api.<domain-anda>"
   export APP_ROOT="/var/www/sewaroeng"
   export PHP_SOCKET="unix:/run/php/php8.3-fpm.sock"
   envsubst '${API_HOST} ${APP_ROOT} ${PHP_SOCKET}' \
     < /var/www/sewaroeng/deploy/nginx/templates/api-hybrid-rust.conf.template \
     > /etc/nginx/sites-available/sewaroeng-api.conf
   ln -sf /etc/nginx/sites-available/sewaroeng-api.conf /etc/nginx/sites-enabled/
   ```

3. Buat Nginx vhost untuk Flutter Web (`sewaroeng.<domain-anda>`) di `/etc/nginx/sites-available/sewaroeng-web.conf`:
   ```nginx
   server {
       listen 80;
       listen [::]:80;
       server_name sewaroeng.<domain-anda>;

       root /var/www/sewaroeng/web-public;
       index index.html;

       location / {
           try_files $uri $uri/ /index.html;
       }
   }
   ```
   Aktifkan dan reload Nginx:
   ```bash
   ln -sf /etc/nginx/sites-available/sewaroeng-web.conf /etc/nginx/sites-enabled/
   nginx -t && systemctl reload nginx
   ```

4. Aktifkan SSL HTTPS otomatis via Certbot:
   ```bash
   certbot --nginx -d sewaroeng.<domain-anda> -d api.<domain-anda>
   ufw enable
   ```

---

## Langkah 7 — Checklist Verifikasi Akhir & Update Harian

- Cek health endpoint HTTPS:
  ```bash
  curl https://api.<domain-anda>/api/v1/health
  ```
- Cek log live Rust `backend-v2`:
  ```bash
  journalctl -u sewaroeng-backend-v2 -f
  ```
- Untuk update kode di hari berikutnya pada VPS `maisarinalvin`:
  ```bash
  cd /var/www/sewaroeng
  git pull origin v2
  cd backend && composer install --no-dev --optimize-autoloader && php artisan migrate --force
  cd ../backend-v2 && cargo build --release && systemctl restart sewaroeng-backend-v2
  ```
