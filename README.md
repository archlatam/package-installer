# Instalador de paquetes

Instalador gráfico por categorías para KDE Plasma, hecho en Rust + Qt 6 (QML), al estilo
del *package installer* de CachyOS pero con los repositorios oficiales de Arch
(`core`, `extra`, `multilib`).

Flujo: elegir categoría → marcar paquetes → **Instalar** → confirmar (con dependencias y
tamaño de descarga) → contraseña de administrador (la pide Plasma) → ventana de progreso
que termina con **Listo** y **Cerrar** en verde.

**Actualizar sistema** es la primera sección de la barra lateral: al abrir la app (y cada 30
minutos) busca actualizaciones y muestra cuántas hay pendientes en la barra lateral, en el pie
y en un aviso. Con **Actualizar sistema** ejecuta `pacman -Syu` (también pide contraseña y
muestra la ventana de progreso). Para una detección exacta instala `pacman-contrib`
(`checkupdates`, que usa una copia temporal de las bases de datos y no toca el sistema); sin
él usa `pacman -Qu`, que solo conoce la última sincronización.

Las categorías no llevan iconos a propósito (el campo `icon` del TOML se ignora).

Las secciones **Flatpak** y **AUR** aparecen en la barra lateral pero todavía no hacen nada.

## Dependencias (Arch / CachyOS)

    sudo pacman -S --needed base-devel rust qt6-base qt6-declarative qqc2-desktop-style breeze-icons polkit

## Probar sin instalar

    cargo build --release                  # compila la app Y el auxiliar pi-helper
    ./target/release/package-installer

Ojo: `cargo run -p package-installer` compila solo la app y no el auxiliar, por eso falla al
instalar. El auxiliar se busca junto al ejecutable. Al instalar, Plasma pide la contraseña.

## Instalar en el sistema

    ./install.sh              # compila e instala (usa sudo)
    ./install.sh uninstall    # lo quita

Instala `/usr/bin/package-installer`, el auxiliar `/usr/lib/package-installer/pi-helper`,
la política de polkit y el lanzador del menú.

## Personalizar las categorías

La lista incluida está en `crates/core/data/categories.toml`. Para usar la tuya, copia ese
archivo a `~/.config/package-installer/categories.toml` (reemplaza a la incluida). Cada paquete
se escribe `"nombre | descripción en español"`; lo que no exista en tus repos no se muestra.

## Cómo está hecho

    crates/core    lee las bases de datos de pacman, categorías, validación, plan (sin Qt)
    crates/helper  pi-helper: se ejecuta con pkexec, valida y llama a pacman -S
    crates/app     interfaz Qt/QML (cxx-qt)

- La interfaz **nunca** ejecuta órdenes como administrador. Solo lanza `pkexec pi-helper <paquetes>`.
- `pi-helper` solo acepta nombres de paquetes, los comprueba contra `core`/`extra`/`multilib`
  y ejecuta `pacman -S --needed --noconfirm` con entorno limpio. No admite opciones ni lee
  rutas del entorno.
- Los datos se leen directamente de `/var/lib/pacman/sync/*.db` (sin libalpm). Los repos de
  CachyOS se ignoran a propósito.
- Única opción extra de `pi-helper`: exactamente `--system-upgrade` (hace `pacman -Syu`).
- La confirmación usa `pacman -Sp` para mostrar dependencias reales y tamaño de descarga.

## Pruebas

    cargo test --workspace

## Límites de esta primera versión

- **No hace `pacman -Sy`.** Instalar con las bases de datos viejas puede fallar (404) o dejar
  el sistema a medias; la app avisa si tienen 7 días o más. Usa la sección «Actualizar sistema».
- Con `--noconfirm`, si un paquete ofrece varias alternativas (por ejemplo, los drivers Vulkan
  que pide `steam`, o los módulos de `virtualbox`) pacman elige la opción por defecto. Pendiente:
  preguntar al usuario.
- No hay botón de cancelar durante la instalación (interrumpir pacman puede dejar paquetes a
  medias) y la ventana de progreso no se puede cerrar hasta que termina.
- Solo instala y actualiza; todavía no desinstala. Antes de actualizar lee archlinux.org/news.
- Si `checkupdates` no está instalado, el conteo de actualizaciones es aproximado.
- Los nombres de la lista se escribieron a mano y no se pudieron validar contra los repos reales
  de Arch: si alguno no existe simplemente no aparece.
- Las variables `PI_*` (`PI_SYNC_DIR`, `PI_LOCAL_DIR`, `PI_HELPER`, `PI_PRIVILEGE_CMD`): solo
  son para pruebas y desarrollo.
