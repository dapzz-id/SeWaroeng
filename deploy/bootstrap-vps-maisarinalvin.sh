#!/usr/bin/env bash
set -euo pipefail

# ==============================================================================
# SeWaroeng Initial Server Bootstrap for VPS "maisarinalvin"
# Supported OS: Ubuntu 22.04 / 24.04 LTS or Debian 12+
# Run as root or with sudo: sudo bash deploy/bootstrap-vps-maisarinalvin.sh
# ==============================================================================

if [ "${EUID}" -ne 0 ]; then
  echo "Please run as root (e.g. sudo bash deploy/bootstrap-vps-maisarinalvin.sh)"
  exit 1
fi

echo "==> [1/6] Updating apt packages & core utilities..."
apt-get update -y
apt-get install -y --no-install-recommends \
  curl git unzip build-essential pkg-config libssl-dev ca-certificates \
  gnupg lsb-release software-properties-common ufw nginx certbot python3-certbot-nginx

echo "==> [2/6] Installing PostgreSQL 16 (or distro latest) + contrib..."
apt-get install -y postgresql postgresql-contrib
systemctl enable --now postgresql

echo "==> [3/6] Installing PHP 8.3/8.4 CLI, FPM & Laravel extensions..."
apt-get install -y \
  php-fpm php-cli php-pgsql php-mbstring php-xml php-curl php-zip \
  php-gd php-intl php-bcmath || true

if ! command -v composer >/dev/null 2>&1; then
  echo "==> Installing Composer..."
  curl -sS https://getcomposer.org/installer | php -- --install-dir=/usr/local/bin --filename=composer
fi

echo "==> [4/6] Installing Node.js 20 LTS..."
if ! command -v node >/dev/null 2>&1; then
  curl -fsSL https://deb.nodesource.com/setup_20.x | bash -
  apt-get install -y nodejs
fi

echo "==> [5/6] Installing Rust toolchain (rustup) for backend-v2..."
if [ ! -f /root/.cargo/bin/cargo ]; then
  curl https://sh.rustup.rs -sSf | sh -s -- -y
fi
export PATH="/root/.cargo/bin:${PATH}"
rustc --version
cargo --version

echo "==> [6/6] Preparing /var/www/sewaroeng & basic UFW firewall..."
mkdir -p /var/www/sewaroeng
chown -R www-data:www-data /var/www/sewaroeng

ufw allow OpenSSH || true
ufw allow 'Nginx Full' || true

echo ""
echo "Bootstrap selesai! Lanjutkan langkah di docs/deployment/VPS_MAISARINALVIN_DEPLOYMENT.md"
