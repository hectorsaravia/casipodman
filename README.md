# Casipodman

Interfaz visual ligera para ver y gestionar contenedores, imágenes y volúmenes de **Podman** en **Windows y Linux**. Cada acción muestra el comando `podman` equivalente para copiarlo y repetirlo a mano.

Hecho con Rust, Tauri 2, Vue 3 y TypeScript.

## Descargas

Descarga la última versión en **[Releases](https://github.com/hectorsaravia/casipodman/releases/latest)**:

| Sistema | Archivo |
|---|---|
| Windows 10/11 | `Casipodman_X.Y.Z_x64-setup.exe` (recomendado) o `.msi` |
| Linux (cualquier distro) | `Casipodman_X.Y.Z_amd64.AppImage` |
| Ubuntu / Debian | `Casipodman_X.Y.Z_amd64.deb` |
| Fedora / RHEL | `Casipodman-X.Y.Z-1.x86_64.rpm` |

Requisitos:
- Podman instalado. En Windows, además, `podman machine start`.
- En Windows, el instalador aún no está firmado: si aparece SmartScreen, pulsa *Más información → Ejecutar de todas formas*.

## Desarrollo

Prerrequisitos:
- Rust ≥ 1.85
- Node + pnpm
- WebView2 en Windows, o `libwebkit2gtk-4.1-dev` en Linux
- Podman

```bash
pnpm install
```

```bash
pnpm tauri dev
```

Documentación:
- [Análisis y arquitectura](docs/ANALISIS.md)
- [Cómo publicar una versión](docs/RELEASES.md)

IDE recomendado: VS Code con las extensiones *Vue - Official*, *Tauri* y *rust-analyzer*.
