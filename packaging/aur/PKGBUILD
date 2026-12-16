# Maintainer: José Dragic <corelinuxx@gmail.com>
#
# El código fuente se publica en https://github.com/archlatam/package-installer (tag v$pkgver).

pkgname=package-installer
pkgver=0.1.0
pkgrel=1
pkgdesc='Instalador gráfico de paquetes por categorías y actualizador del sistema para KDE Plasma (Rust + Qt 6)'
arch=('x86_64')
url='https://github.com/archlatam/package-installer'
license=('GPL-3.0-or-later')
depends=('qt6-base' 'qt6-declarative' 'qqc2-desktop-style' 'breeze-icons' 'polkit' 'pacman')
makedepends=('cargo' 'qt6-tools')
optdepends=('pacman-contrib: detección exacta de actualizaciones (checkupdates)')
options=('!lto')
source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('d776a5bcf75dc9ad0eae8e93d9f0053ea5215e12cea6a7713ea4455e0b02a60c')

prepare() {
  cd "$pkgname-$pkgver"
  export RUSTUP_TOOLCHAIN=stable
  cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
  cd "$pkgname-$pkgver"
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR=target
  export QMAKE=/usr/bin/qmake6
  # No dejar la ruta de compilación dentro del binario
  export RUSTFLAGS="$RUSTFLAGS --remap-path-prefix=$PWD=/build"
  cargo build --frozen --release --workspace
}

check() {
  cd "$pkgname-$pkgver"
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR=target
  export QMAKE=/usr/bin/qmake6
  cargo test --frozen --release -p pi-core
}

package() {
  cd "$pkgname-$pkgver"
  install -Dm755 target/release/package-installer "$pkgdir/usr/bin/package-installer"
  # La ruta debe coincidir con la de la política de polkit (exec.path).
  install -Dm755 target/release/pi-helper "$pkgdir/usr/lib/package-installer/pi-helper"
  install -Dm644 data/org.packageinstaller.policy "$pkgdir/usr/share/polkit-1/actions/org.packageinstaller.policy"
  install -Dm644 data/package-installer.desktop "$pkgdir/usr/share/applications/package-installer.desktop"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
}
