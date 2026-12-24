# McClean

McClean es una herramienta rápida y moderna para mantener tu Mac o PC con Windows limpia, construida de forma nativa en **Rust** con **GPUI**. Su objetivo es ser la alternativa open source y ultrarrápida para gestionar tu almacenamiento, limpiar dependencias de desarrollo y recuperar espacio perdido por culpa de archivos duplicados.


## Características
- **Análisis de Carpeta ("Lente de Espacio")**: Visualiza interactivamente en qué se gasta tu almacenamiento, agrupado por color según el tipo de archivo.
- **Buscador de Duplicados Criptográfico**: Realiza hashing (SHA-256) ultra rápido en Rust para asegurar clones 100% idénticos sin falsos positivos.
- **Gestor de Dependencias de Desarrollo**: Encuentra y limpia fácilmente proyectos pesados como `node_modules` y cachés de código.
- **Limpiador de Paquetes y Sistema**: Gestiona paquetes de Homebrew (macOS) o Winget (Windows) y limpia cachés innecesarios de forma segura.

## Descarga e Instalación

Para descargar la última versión compilada:
1. Ve a la pestaña de [**Releases**](../../releases) aquí en GitHub.
2. Descarga el archivo para tu sistema:
   - **macOS**: `McClean-macos.zip`. Descomprímelo y arrastra `McClean` a tu carpeta de **Aplicaciones**.
   - **Windows**: `McClean-windows-x64.zip`. Descomprímelo y ejecuta `McClean.exe`. Incluye también la versión de terminal, `mcclean-tui.exe`.

### ⚠️ Aviso de "Desarrollador no Identificado" (Gatekeeper)
Dado que McClean es un proyecto Open Source actualmente no firmado comercialmente con Apple, tu Mac mostrará una advertencia al intentar abrirlo por primera vez. Para abrirlo sin problemas:
1. Ve a tu carpeta de Aplicaciones o Launchpad.
2. Haz **Clic derecho** (o Control + Clic) sobre la aplicación de McClean.
3. Selecciona **"Abrir"** en el menú contextual.
4. macOS te mostrará la misma advertencia, pero ahora te dará un botón adicional que dice **"Abrir"**.
5. ¡Solo necesitas hacer esto la primera vez! Las siguientes veces abrirá como cualquier otra aplicación.

## Desarrollo Local

Si deseas correr McClean en tu propia computadora y ver o modificar el código:

### Pre-requisitos
- Rust (`rustup` / `cargo`)
- **macOS**: Xcode Command Line Tools
- **Windows**: Visual Studio Build Tools con C++ y el SDK de Windows

### Configuración
```bash
# 1. Clona el repositorio
git clone https://github.com/tu-usuario/mcclean.git
cd mcclean

# 2. Inicia la app de escritorio
cargo run -p mcclean-gui

# O la versión de terminal
cargo run -p mcclean-tui
```

### Empaquetado
- **macOS**: `scripts/bundle_macos.sh` (también instala la app en `/Applications`)
- **Windows**: `scripts/bundle_windows.ps1`

## Licencia
Licenciado bajo MIT. ¡Eres libre de bifurcar (fork) el proyecto, contribuir y mejorarlo!
