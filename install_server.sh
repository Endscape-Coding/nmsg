#!/usr/bin/env bash
set -euo pipefail

INSTALL_DIR="/opt/nmsg-server"
BIN_PATH="${INSTALL_DIR}/nmsg-server"
BIN_URL="https://github.com/Endscape-Coding/nmsg/releases/download/v0.1.0-beta/nmsg-server-0.1.0_BETA-x86_64-musl"
DB_NAME="nmsg_server"
DB_USER="nmsg_server"
DB_PASS=$(openssl rand -base64 32 | tr -dc 'A-Za-z0-9' | head -c 32)
PROXY="${PROXY:-caddy}"
DOMAIN="${DOMAIN:-nmsg.duckdns.org}"

detect_os() {
    if [ -f /etc/os-release ]; then
        . /etc/os-release
        OS_ID="$ID"
    else
        echo "Не удалось определить дистрибутив("
        exit 1
    fi
}

install_deps() {
    case "$OS_ID" in
        void)
            sudo xbps-install -Sy postgresql16 postgresql16-client openssl curl tar
            ;;
        ubuntu|debian)
            sudo apt update
            sudo apt install -y postgresql postgresql-contrib openssl curl tar
            ;;
        arch)
            sudo pacman -Sy --noconfirm postgresql openssl curl tar
            ;;
        opensuse*|suse)
            sudo zypper --non-interactive install postgresql postgresql-server postgresql-contrib openssl curl tar
            ;;
        fedora|rhel|centos)
            sudo dnf install -y postgresql-server postgresql-contrib openssl curl tar
            ;;
        *)
            echo "Дистрибутив не поддерживается: $OS_ID"
            exit 1
            ;;
    esac
}

setup_postgres() {
    case "$OS_ID" in
        void)
            sudo mkdir -p /var/lib/postgresql/data
            sudo chown postgres:postgres /var/lib/postgresql/data
            if [ ! -f /var/lib/postgresql/data/PG_VERSION ]; then
                sudo -u postgres initdb -D /var/lib/postgresql/data
            fi
            sudo mkdir -p /etc/sv/postgresql/log
            sudo tee /etc/sv/postgresql/run > /dev/null <<'EOF'
#!/bin/sh
exec chpst -u postgres postgres -D /var/lib/postgresql/data 2>&1
EOF
            sudo chmod +x /etc/sv/postgresql/run
            sudo tee /etc/sv/postgresql/log/run > /dev/null <<'EOF'
#!/bin/sh
exec svlogd -tt /var/log/postgresql
EOF
            sudo chmod +x /etc/sv/postgresql/log/run
            sudo mkdir -p /var/log/postgresql
            sudo ln -sf /etc/sv/postgresql /var/service/
            sudo sv start postgresql 2>/dev/null || true
            ;;
        ubuntu|debian)
            sudo systemctl enable --now postgresql
            ;;
        arch)
            if [ ! -f /var/lib/postgres/data/PG_VERSION ]; then
                sudo -u postgres initdb -D /var/lib/postgres/data
            fi
            sudo systemctl enable --now postgresql
            ;;
        opensuse*|suse)
            sudo systemctl enable --now postgresql
            ;;
        fedora|rhel|centos)
            if [ ! -f /var/lib/pgsql/data/PG_VERSION ]; then
                sudo postgresql-setup --initdb 2>/dev/null || sudo -u postgres initdb -D /var/lib/pgsql/data
            fi
            sudo systemctl enable --now postgresql
            ;;
    esac

    for i in $(seq 1 30); do
        sudo -u postgres psql -c "SELECT 1" >/dev/null 2>&1 && break
        sleep 1
    done
}

create_db() {
    sudo -u postgres psql -v ON_ERROR_STOP=1 \
      -v user="$DB_USER" -v pass="$DB_PASS" -v db="$DB_NAME" <<'SQL'
SELECT format('CREATE ROLE %I LOGIN PASSWORD %L', :'user', :'pass')
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = :'user') \gexec
SELECT format('ALTER ROLE %I WITH PASSWORD %L', :'user', :'pass') \gexec
SELECT format('CREATE DATABASE %I OWNER %I', :'db', :'user')
WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = :'db') \gexec
SQL
}

download_binary() {
    sudo mkdir -p "$INSTALL_DIR"
    echo "Загрузка: $BIN_URL"
    sudo curl -fL -o "$BIN_PATH" "$BIN_URL"
    sudo chmod +x "$BIN_PATH"
}

setup_env() {
    DATABASE_URL="postgres://${DB_USER}:${DB_PASS}@localhost:5432/${DB_NAME}"
    ENV_FILE="${INSTALL_DIR}/.env"
    if [ ! -f "$ENV_FILE" ]; then
        sudo tee "$ENV_FILE" > /dev/null <<EOF
DATABASE_URL=${DATABASE_URL}
SECRET_KEY=$(openssl rand -base64 32)
EOF
        echo ".env создан"
    else
        echo ".env уже существует, обновите DATABASE_URL вручную"
    fi
}

setup_proxy() {
    if [ "$PROXY" = "caddy" ]; then
        install_caddy
        sudo tee /etc/caddy/Caddyfile > /dev/null <<EOF
${DOMAIN} {
    reverse_proxy localhost:8080
}
EOF
        sudo systemctl enable --now caddy 2>/dev/null || sudo caddy start
    elif [ "$PROXY" = "nginx" ]; then
        install_nginx
        sudo tee /etc/nginx/sites-available/nmsg > /dev/null <<EOF
server {
    listen 80;
    server_name ${DOMAIN};
    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host \$host;
        proxy_set_header X-Real-IP \$remote_addr;
        proxy_set_header X-Forwarded-For \$proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto \$scheme;
    }
}
EOF
        sudo ln -sf /etc/nginx/sites-available/nmsg /etc/nginx/sites-enabled/nmsg
        sudo nginx -t && sudo systemctl reload nginx
    fi
}

install_caddy() {
    case "$OS_ID" in
        void)
            sudo xbps-install -Sy caddy
            ;;
        ubuntu|debian)
            sudo apt install -y debian-keyring debian-archive-keyring apt-transport-https curl
            curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/gpg.key' | sudo gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
            curl -1sLf 'https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt' | sudo tee /etc/apt/sources.list.d/caddy.list
            sudo apt update && sudo apt install -y caddy
            ;;
        arch)
            sudo pacman -Sy --noconfirm caddy
            ;;
        opensuse*|suse)
            sudo zypper --non-interactive install caddy
            ;;
        fedora|rhel|centos)
            sudo dnf install -y 'dnf-command(copr)'
            sudo dnf copr enable -y @caddy/caddy
            sudo dnf install -y caddy
            ;;
    esac
}

install_nginx() {
    case "$OS_ID" in
        void)
            sudo xbps-install -Sy nginx
            ;;
        ubuntu|debian)
            sudo apt install -y nginx
            ;;
        arch)
            sudo pacman -Sy --noconfirm nginx
            ;;
        opensuse*|suse)
            sudo zypper --non-interactive install nginx
            ;;
        fedora|rhel|centos)
            sudo dnf install -y nginx
            ;;
    esac
}

setup_service() {
    if command -v systemctl >/dev/null 2>&1; then
        sudo tee /etc/systemd/system/nmsg-server.service > /dev/null <<EOF
[Unit]
Description=nmsg messenger server
After=network.target postgresql.service

[Service]
WorkingDirectory=${INSTALL_DIR}
ExecStart=${BIN_PATH}
Restart=always
RestartSec=5
EnvironmentFile=${INSTALL_DIR}/.env

[Install]
WantedBy=multi-user.target
EOF
        sudo systemctl daemon-reload
        sudo systemctl enable --now nmsg-server
    else
        sudo mkdir -p /etc/sv/nmsg-server
        sudo tee /etc/sv/nmsg-server/run > /dev/null <<EOF
#!/bin/sh
cd ${INSTALL_DIR}
set -a
. ${INSTALL_DIR}/.env
set +a
exec 2>&1
exec ${BIN_PATH}
EOF
        sudo chmod +x /etc/sv/nmsg-server/run
        sudo ln -sf /etc/sv/nmsg-server /var/service/
        sudo sv start nmsg-server 2>/dev/null || true
    fi
}

main() {
    detect_os
    echo "Обнаружен дистрибутив: $OS_ID"
    install_deps
    setup_postgres
    create_db
    download_binary
    setup_env
    setup_proxy
    setup_service

    echo
    echo "Установка завершена"
    echo "Бинарник: ${BIN_PATH}"
    echo "Конфиг:   ${INSTALL_DIR}/.env"
    echo "Прокси:   ${PROXY} → ${DOMAIN}"
    echo "База:     postgres://${DB_USER}:***@localhost:5432/${DB_NAME}"
    echo
    echo "Для смены прокси: PROXY=nginx ./install_server.sh"
}

main
