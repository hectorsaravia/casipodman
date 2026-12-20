# Casipodman — Análisis inicial

## 1. Visión y alcance
Interfaz gráfica ligera y multiplataforma (Windows y Linux) para ver y gestionar contenedores de Podman. Stack: Rust + Tauri 2 + Vue 3 + TypeScript (Vite).

Principio de diseño distintivo: **transparencia**. Cada acción de la UI muestra y permite copiar el comando `podman` equivalente (flecha ▾ junto al botón), de modo que la app sirva también para aprender y para repetir acciones a mano.

## 2. Requisitos funcionales
**MVP**
- Listar contenedores (nombre, imagen, estado, puertos, creado), con filtro de detenidos y refresco automático.
- Acciones: start, stop, restart, eliminar. Cada una con flecha para copiar el comando.
- Logs de contenedor con seguimiento en vivo.
- Listar imágenes y volúmenes. Eliminar imágenes (con `--force` opcional) y limpiar las que no se usan (`podman image prune`, con `--all` opcional), siempre con confirmación.
- Detectar y explicar fallos: Podman no instalado, `podman machine` detenida.

**Posteriores** (repartidos en las fases del roadmap, §8):
- Hechos: stats de CPU, memoria, red y disco en vivo; crear contenedores desde un formulario (`podman run --detach`: imagen, nombre, puertos, variables de entorno y volúmenes).
- Pendientes: pods, redes, eventos en streaming, exec/terminal, más opciones de `podman run` (comando, reinicio, red, límites), pull de imágenes, soporte compose/Quadlet, conexiones remotas.

## 3. Requisitos no funcionales
- Multiplataforma: mismo código en Windows (podman machine sobre WSL/Hyper-V) y Linux (rootless nativo).
- Sin ventanas de consola parpadeando en Windows (`CREATE_NO_WINDOW`).
- Refresco barato (poll de 3–5 s); a futuro, eventos de Podman (`podman events`).
- Tolerancia a cambios de formato JSON entre versiones (campos opcionales con `serde(default)`).

## 4. Arquitectura
```
Vue (views/components)
   │ invoke / listen (Tauri IPC)
Comandos Tauri (commands.rs)
   │
CliBackend (podman/cli.rs)
   │
`podman ... --format json`  (proceso hijo, args como vector, sin shell)
```
- **Solo CLI**: Podman se usa únicamente a través de su binario. Se descartó un backend REST (socket o pipe de libpod): todo lo que hace la app tiene que poder copiarse como comando, y lo que aportaría la API (eventos, exec, conexiones remotas) existe también en la CLI (`podman events`, `podman exec`, `--connection`).
- **`PodmanCommand`** es la fuente única de verdad: la misma estructura se ejecuta y se muestra al usuario, así el comando copiado es exactamente el que corre la app. Los argumentos se escapan para la terminal de cada plataforma (comillas simples en bash/zsh; en PowerShell, dobles si no hay nada que expandir y simples si hay `$`, `` ` `` o `"`).
- Logs: tarea tokio por contenedor que lee stdout/stderr línea a línea y emite eventos `logs://<id>`; cancelable.

### Windows vs Linux
| Aspecto | Windows | Linux |
|---|---|---|
| Daemon | `podman machine` (VM WSL) | Sin daemon, rootless |
| Binario | PATH o `C:\Program Files\RedHat\Podman\podman.exe` | PATH |
| Consola | `CREATE_NO_WINDOW` | n/a |
| Fallo típico | Machine detenida → `podman machine start` | Falta `podman` / subuid |

## 5. Modelo de datos (resumen)
- `ContainerSummary`: id, names[], image, state, status, created, ports[].
- `ImageSummary`: id, repo_tags[], size, created.
- `VolumeSummary`: name, driver, mountpoint, created_at.

## 6. Seguridad
- Nunca se invoca shell; ids/nombres se pasan como argumentos separados (sin inyección).
- Validación de acciones contra una lista cerrada (start/stop/restart/rm). Las opciones de `podman run` se validan en el backend (nombre, puertos, variables, rutas de volúmenes) y la imagen va tras `--`.
- Capabilities de Tauri mínimas: `core:default`, `core:window:allow-show` (la ventana arranca oculta y la muestra el frontend), opener, escritura en el portapapeles y diálogos de abrir y guardar.
- CSP actualmente `null` (plantilla): endurecer antes de publicar.

## 7. Riesgos
| Riesgo | Mitigación |
|---|---|
| Formato JSON cambia entre versiones de Podman | Campos opcionales, tests con muestras |
| Machine detenida / Podman ausente | `system_info` al inicio + banner con comando copiable |
| Logs enormes | Límite `--tail` inicial y búfer acotado en la UI |
| Rootful vs rootless distinto contenido | Mostrar conexión activa (fase posterior) |

## 8. Roadmap
1. **Fase 0** (hecha): scaffold Tauri+Vue.
2. **Fase 1 (MVP)**: backend CLI, contenedores, acciones con copia de comando, logs, imágenes/volúmenes.
3. **Fase 2**: pods, redes, stats, pull/rm de imágenes, estados vacíos y toasts. Hecho: stats, rm y prune de imágenes, toasts.
4. **Fase 3**: eventos (`podman events`), crear contenedor, exec. Hecho: crear contenedor (`podman run --detach` con nombre, puertos, variables y volúmenes).
5. **Fase 4**: empaquetado y CI hechos: releases en GitHub con NSIS/MSI, AppImage/deb/rpm; ver [RELEASES.md](RELEASES.md). Pendiente: CSP, firma en Windows y auto-actualizador.

## 9. Prerrequisitos de desarrollo
- Rust (cargo ≥ 1.85, edición 2024), Node + **pnpm** (`corepack enable`; `tauri.conf.json` usa pnpm), WebView2 en Windows / webkit2gtk en Linux, Podman instalado (y `podman machine start` en Windows).
- Arranque: `pnpm install` y `pnpm tauri dev`.
