# SeWaroeng `backend-v2` (Rust + Laravel Hybrid + PostgreSQL)

High-performance Rust backend powered by **Axum**, **SQLx**, **Tokio**, and **Argon2id**, sharing the exact PostgreSQL schema (with Row-Level Security / RLS) with the Laravel backend (`../backend`).

## Architecture
- **Rust Hot-Path API (`/api/v1/*`)**:
  - Health probe (`GET /api/v1/health`)
  - Auth & Sanctum-compatible tokens + Argon2id + transparent `$2y$`/`$2b$` bcrypt upgrade (`/api/v1/auth/*`, `/api/v1/me`)
  - Business/Tenant onboarding, profile, customizable `settings.enabled_modules`, and outlets (`/api/v1/tenants*`, `/api/v1/outlets*`)
  - Superadmin console (`/api/v1/platform/tenants`, `/api/v1/platform/subscription-plans`, `/api/v1/platform/tenants/{id}/subscription/assign`)
  - Catalog (`/api/v1/categories*`, `/api/v1/products*`, `/api/v1/prices*`)
  - Inventory & Stock Opname Inti/Eceran (`/api/v1/inventory/locations*`, `/api/v1/inventory/items*`, `/api/v1/inventory/opnames*`)
- **Hybrid Laravel Reverse-Proxy Fallback (`LARAVEL_UPSTREAM_URL`)**:
  - Any route not handled natively in Rust is transparently proxied to Laravel (`http://127.0.0.1:8000`) when configured (e.g., DomPDF exports, payment webhooks, WhatsApp webhooks, QR table ordering Blade view).

## Local Development
```bash
cp .env.example .env
cargo run
```
