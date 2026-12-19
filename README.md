# Casipodman

Interfaz visual ligera para ver y gestionar contenedores, imágenes y volúmenes de **Podman** en **Windows y Linux**. Cada acción muestra el comando `podman` equivalente para copiarlo y repetirlo a mano.

Hecho con Rust, Tauri 2, Vue 3 y TypeScript.

## Funciones

- **Contenedores**: lista con filtro, mostrar u ocultar detenidos y refresco automático; acciones *start*, *stop*, *restart* y eliminar.
- **Detalle de contenedor**, con pestañas:
  - *Resumen*.
  - *Stats*: CPU, memoria, red y disco en vivo, con gráficas.
  - *Logs*: con seguimiento en vivo.
  - *YAML*: Kubernetes generado con `podman kube generate` (si el contenedor está en un pod, se genera el del pod).
  - *Inspect*: el JSON completo, con búsqueda y plegado.
- **Imágenes**: lista con tamaño y cuántos contenedores usan cada una; botón (i) para el detalle (resumen, Containerfile reconstruido a partir del historial e *inspect*), papelera para eliminarla (con opción de forzar) y **Limpiar** para `podman image prune` (con opción `--all`), ambos con confirmación.
- **Ejecutar** contenedores (`podman run --detach`) desde un formulario: imagen, nombre, puertos (con los que expone la imagen ya sugeridos), variables de entorno y volúmenes (carpetas del host, también de Windows como `C:\datos`, o volúmenes con nombre, opcionalmente de solo lectura; la ruta dentro del contenedor se puede escribir con `\` y se convierte a `/`). Se abre desde Contenedores, Imágenes, el detalle de una imagen o Buscar; si la imagen no está descargada, podman la descarga. Al crearlo se abren sus logs.
- **Volúmenes**: lista.
- **Buscar** imágenes en los registros (`podman search`) y ejecutar un contenedor o construir una imagen nueva a partir de cualquiera de ellas.
- **Archivos**: abrir y ver archivos YAML, Containerfile/Dockerfile o JSON del disco, y construir desde ellos.
- **Construir** imágenes con `podman build`: etiqueta, carpeta de contexto, etapa final (`--target`, con las etapas del Containerfile como sugerencia), plataforma (`--platform`), argumentos `--build-arg` y opción `--no-cache`, con salida en vivo y opción de cancelar. El log se puede copiar o guardar en un archivo, y empieza con el comando exacto que se ejecutó. El Containerfile se puede guardar en disco (Ctrl+S) y el comando copiado apunta a ese archivo.
- **Copiar el comando**: cada acción ofrece copiar el comando `podman` exacto que ejecuta la app, con los argumentos escapados para pegarlo tal cual en bash/zsh (Linux) o PowerShell (Windows): `$VAR`, comillas o espacios no se interpretan. En Windows usa PowerShell 7.3 o posterior: Windows PowerShell 5.1 quita las comillas dobles de dentro de los argumentos al pasarlos a `podman.exe`, así que los comandos que las llevan (p. ej. el de stats o un `--build-arg` con `"`) llegan cambiados.
- Avisa si Podman no está instalado o si `podman machine` está detenida (Windows).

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

Comprobaciones (las mismas que la CI):

```bash
pnpm build
```

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Documentación:
- [Guía para contribuir y para agentes de código](AGENTS.md): estructura, arquitectura y convenciones
- [Análisis y arquitectura](docs/ANALISIS.md)
- [Cómo publicar una versión](docs/RELEASES.md)

IDE recomendado: VS Code con las extensiones *Vue - Official*, *Tauri* y *rust-analyzer*.

## Contribuir

Todo cambio debe revisar si este `README.md` y [`AGENTS.md`](AGENTS.md) quedan desactualizados y, si es así, **actualizarlos en el mismo commit o PR**. El `README.md` describe qué hace la app y cómo usarla o compilarla; `AGENTS.md`, cómo está construida y cómo trabajar en el código. Más detalles en [AGENTS.md](AGENTS.md).
