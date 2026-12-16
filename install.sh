#!/bin/sh
# Instala (o desinstala con "./install.sh uninstall") el instalador de paquetes en el sistema.
set -eu
cd "$(dirname "$0")"

if [ "${1:-}" = "uninstall" ]; then
    sudo rm -fv /usr/bin/package-installer \
        /usr/share/polkit-1/actions/org.packageinstaller.policy \
        /usr/share/applications/package-installer.desktop
    sudo rm -rfv /usr/lib/package-installer
    exit 0
fi

cargo build --release
sudo install -Dm755 target/release/package-installer /usr/bin/package-installer
sudo install -Dm755 target/release/pi-helper /usr/lib/package-installer/pi-helper
sudo install -Dm644 data/org.packageinstaller.policy /usr/share/polkit-1/actions/org.packageinstaller.policy
sudo install -Dm644 data/package-installer.desktop /usr/share/applications/package-installer.desktop
echo "Listo. Búscalo en el menú como «Instalador de paquetes» o ejecuta: package-installer"
