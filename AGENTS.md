# AGENTS.md

Guía para agentes de código (Claude Code, Codex, Copilot, etc.) y personas que trabajen en **Casipodman**: una interfaz visual para Podman, multiplataforma (Windows y Linux), hecha con Rust, Tauri 2, Vue 3 y TypeScript.

> ## ⚠️ Regla obligatoria: mantener la documentación al día
>
> **Todo cambio debe revisar si `AGENTS.md` y `README.md` quedan desactualizados y, si es así, actualizarlos en el mismo commit o PR.** No es opcional ni una tarea para después.
>
> - **`README.md`** (para usuarios y quien llega al repo): actualízalo si cambian las funciones visibles, los requisitos, las descargas o instaladores, los pasos de instalación o desarrollo, o los enlaces a la documentación.
> - **`AGENTS.md`** (para quien modifica el código): actualízalo si cambian la estructura de carpetas, la arquitectura, los comandos Tauri, las rutas o vistas, los scripts, las dependencias principales, las convenciones, los pasos de verificación o el proceso de releases.
> - Si el cambio afecta a lo que describen `docs/ANALISIS.md` o `docs/RELEASES.md`, actualízalos también.
> - Si después de revisarlo no hace falta tocar ninguno, no los cambies; pero la revisión siempre se hace.
>
> Un PR que deja estos archivos desactualizados está incompleto.

## Stack

| Capa | Tecnología |
|---|---|
| Backend | Rust (edición 2024, cargo ≥ 1.85), Tauri 2, tokio, serde, thiserror |
| Frontend | Vue 3 (`<script setup>`), TypeScript, Vite, vue-router (historial con hash) |
| UI | shadcn-vue (estilo `reka-nova`, sobre reka-ui), Tailwind CSS v4, iconos `@lucide/vue`, toasts con vue-sonner |
| Código y gráficas | CodeMirror 6 (JSON, YAML, Containerfile), uPlot para las gráficas de stats |
| Plugins Tauri | opener, clipboard-manager, dialog |
| Gestor de paquetes | **pnpm** (no uses npm ni yarn para instalar; `tauri.conf.json` llama a `pnpm`) |

## Estructura

```
src/                         Frontend (Vue + TS)
  main.ts, App.vue           Arranque y layout con barra lateral (se arma desde router.ts)
  router.ts                  Rutas; `mainRoutes` define las entradas de la barra lateral
  api/podman.ts              Único punto de llamada a Tauri (invoke / listen / Channel)
  types/podman.ts            Tipos que reflejan los modelos serializados de Rust
  views/                     Una vista por ruta (Containers, ContainerDetail, Images, ImageDetail,
                             Volumes, Search, Run, FileViewer, Build)
  components/                Componentes propios (ActionButton, CodePanel, CodeViewer, CommandPreview, LogsPanel, StatsChart)
  components/ui/             Componentes generados por shadcn-vue (no editarlos a mano salvo necesidad)
  composables/               Estado reutilizable (useBuild, useContainerStats)
  lib/                       Utilidades (format, code-language, utils/cn)
src-tauri/                   Backend (Rust + Tauri)
  src/lib.rs                 Builder de Tauri, plugins y registro de comandos (generate_handler!)
  src/commands.rs            Comandos Tauri expuestos al frontend y tareas en segundo plano
  src/podman/mod.rs          `PodmanError`
  src/podman/cli.rs          `CliBackend`: ejecuta el binario `podman` (un método por operación)
  src/podman/command.rs      `PodmanCommand` y constructores de cada comando podman
  src/podman/models.rs       Modelos deserializados del JSON de podman (+ tests con muestras)
  src/podman/containerfile.rs Reconstrucción del Containerfile desde `podman image history`
  capabilities/default.json  Permisos de Tauri (mínimos)
  tauri.conf.json            Configuración, bundles y versión (lee ../package.json)
scripts/version.mjs          Sincroniza y verifica la versión (package.json → Cargo.toml/Cargo.lock)
docs/ANALISIS.md             Análisis, arquitectura y roadmap
docs/RELEASES.md             Cómo publicar una versión
.github/workflows/ci.yml     CI: `pnpm build` + `cargo test`
.github/workflows/release.yml Releases de Linux y Windows al empujar un tag vX.Y.Z
.github/release-body.md      Texto de descarga de cada release
.agents/skills/, skills-lock.json  Skills para agentes (Vue, Vite, Tauri v2, TS, accesibilidad…)
```

## Arquitectura

```
Vue (views/components) ──► src/api/podman.ts ──invoke / listen / Channel──► commands.rs
                                                                               │
                                                                         CliBackend
                                                                               │
                                          `podman … --format json` (proceso hijo, args en vector, sin shell)
```

- **Solo CLI**: la app habla con Podman únicamente ejecutando el binario `podman`; no hay backend REST (socket o pipe de libpod) ni un trait para cambiar de backend. Lo que aportaría la API REST se cubre con comandos (`podman events`, `podman exec`, `--connection`), que además se pueden copiar.
- **`PodmanCommand` es la única fuente de verdad**: la misma estructura se ejecuta y se muestra al usuario para copiarla (`to_display_string`). Cada acción nueva debe construir su comando en `podman/command.rs` y, si se muestra en la UI, exponerse en `preview_command` para que lo copiado sea exactamente lo que corre la app. `to_display_string` escapa cada argumento con `Shell::native()`: comillas simples POSIX en Linux; en Windows, PowerShell (comillas dobles si no hay `$`, `` ` `` ni `"`, que también sirven en cmd.exe; si no, simples). Windows PowerShell 5.1 pierde las `"` internas al llamar a `podman.exe` y no hay escapado que valga también para 7.3+, así que el README pide PowerShell 7.3+. En los tests usa `to_shell_string(Shell::Posix | Shell::PowerShell)` para que no dependan de la plataforma.
- **Nunca se usa shell**: ids, nombres y rutas van como argumentos separados.
- **Procesos hijos** se crean con `cli::build_command`, que en Windows añade `CREATE_NO_WINDOW` y en Linux limpia las variables que inyecta el AppImage (`LD_LIBRARY_PATH`, etc.). No crees `Command` de podman por otra vía.
- **Binario**: `podman` del PATH; en Windows se prueba antes `C:\Program Files\RedHat\Podman\podman.exe`.
- **Errores**: `PodmanError` (mensajes en español, se serializa como texto). Distingue podman ausente, podman sin responder (p. ej. `podman machine` detenida) y fallo del comando.
- **Streaming**:
  - Logs: tarea tokio por contenedor que emite eventos `logs://<id>` y `logs://<id>/end`; se cancela con `stop_logs`.
  - Stats y build: `tauri::ipc::Channel` (`start_stats`/`stop_stats`, `start_build`/`cancel_build`). La primera línea de la salida de build es `$ <comando>` (el que se ejecuta, con rutas temporales); `useBuild` guarda las últimas 5000 líneas y cuenta las descartadas (`droppedLines`) para el log copiado o guardado.
- **Opciones de build**: `BuildOptions` (`podman/command.rs`: etiqueta, `--platform`, `--target`, `--build-arg`, `--no-cache`) la comparten `start_build` y `preview_command`, así que el comando copiado lleva las mismas opciones; si el Containerfile está guardado, `preview_command` recibe su ruta (`file`) para usarla en `--file`. Una opción nueva de `podman build` se añade ahí (con test), en `BuildOptions` de `src/types/podman.ts` y en `options()` de `useBuild`. `start_build` valida `--target`, `--platform` (una sola, `os/arquitectura[/variante]`) y los nombres de `--build-arg` (`BuildOptions::validate`), y la vista repite la validación.
- **Opciones de run**: `RunOptions` (`podman/command.rs`: imagen, `--name`, `--publish`, `--env`, `--volume`) la comparten `run_container` y `preview_command`. El contenedor siempre se crea con `--detach` (la app no se queda esperando; su salida se ve en la pestaña Logs) y la imagen va tras `--`. `RunOptions::validate` comprueba el nombre, los puertos (1–65535, IP válida, sin puerto del host repetido), las variables y los volúmenes, y `RunView` repite la validación y la normalización. Volúmenes: el origen es una ruta absoluta del host (`/…`, `C:\…`, `C:/…` o `/c/…`; a `\\?\C:\…` se le quita el prefijo con `VolumeMount::source_path`) o un nombre de volumen; las rutas relativas y las de red o WSL (`\\servidor\…`, que podman en Windows no monta) se rechazan. El destino es una ruta del contenedor (Linux): `VolumeMount::target_path` cambia `\` por `/` y añade la `/` inicial, y una ruta con `:` (p. ej. `C:\app`) se rechaza. Una opción nueva de `podman run` se añade ahí (con test), en `RunOptions` de `src/types/podman.ts` y en `options` de `RunView.vue`.
- **Modelos tolerantes**: campos opcionales con `#[serde(default)]`, porque el JSON de podman cambia entre versiones. Inspect de contenedor e imagen se devuelve como `RawValue` para conservar el orden de las claves.
- **Arranque sin destello blanco**: la ventana `main` se crea oculta (`"visible": false` en `tauri.conf.json`) y `main.ts` la muestra cuando el router está listo (permiso `core:window:allow-show`); si no llega a hacerlo, el `setup` de `lib.rs` la muestra a los 3 s. `index.html` pinta el fondo del tema del sistema antes de que cargue el CSS (mismos valores que `--background`) y `color-scheme` sigue a la clase `.dark` para los controles nativos.
- **Fechas**: WebKit en Linux no acepta más de 3 decimales en fechas ISO; recórtalas antes de parsear en el frontend.

### Comandos Tauri actuales

`system_info`, `list_containers`, `container_action` (start/stop/restart/rm), `list_images`, `remove_image`, `prune_images`, `run_container`, `list_volumes`, `search_images`, `inspect_container`, `inspect_image`, `image_containerfile`, `kube_generate`, `preview_command`, `start_logs`, `stop_logs`, `start_stats`, `stop_stats`, `read_text_file`, `write_text_file`, `start_build`, `cancel_build`.

Para añadir uno:
1. Construye el `PodmanCommand` en `podman/command.rs` (con test de los argumentos).
2. Si consulta datos, añádelo como método de `CliBackend` (`podman/cli.rs`); modelos nuevos en `models.rs` con un test usando una muestra real de JSON.
3. Expón el `#[tauri::command]` en `commands.rs` y regístralo en `generate_handler!` de `lib.rs`.
4. Añade el wrapper en `src/api/podman.ts` y los tipos en `src/types/podman.ts`.
5. Si necesita un permiso nuevo de Tauri, añádelo en `capabilities/default.json` (mantenlo mínimo).
6. Actualiza la lista de arriba en este archivo.

### Rutas del frontend

| Ruta | Vista |
|---|---|
| `/containers` | Lista de contenedores con acciones y refresco cada 4 s |
| `/containers/:id/:tab?` | Detalle; pestañas `summary`, `stats`, `logs`, `yaml` (Kubernetes), `inspect` |
| `/images` | Lista de imágenes; (i) abre el detalle, papelera (`remove_image`, `--force` opcional) y **Limpiar** (`prune_images`, `--all` opcional) con confirmación y comando copiable (`CommandPreview`) |
| `/images/:id/:tab?` | Detalle; pestañas `summary`, `containerfile`, `inspect` |
| `/volumes` | Lista de volúmenes |
| `/search` | `podman search`; ejecutar o construir a partir de una imagen |
| `/run` | `podman run --detach` con imagen (`?image=`, desde Contenedores, Imágenes, detalle de imagen o Buscar), `--name`, `--publish` (sugeridos desde los `EXPOSE` de la imagen si está en local), `--env` y `--volume`; comando copiable (`CommandPreview`) y, al crearlo, abre la pestaña Logs del contenedor |
| `/files` | Abrir y ver archivos de texto (YAML, Containerfile/Dockerfile, JSON…) |
| `/build` | `podman build` con etiqueta, contexto, `--target`, `--platform`, `--build-arg` y `--no-cache`; guardar el Containerfile en disco (Ctrl+S / Ctrl+Mayús+S, `write_text_file`); salida en vivo que se puede copiar o guardar (estado en `useBuild`, sobrevive a cambiar de vista) |

Las rutas de `mainRoutes` generan la barra lateral a partir de su `meta` (`label`, `icon`).

## Comandos de desarrollo

```bash
pnpm install                                   # dependencias
pnpm tauri dev                                 # app en desarrollo (Vite en :1420 + Tauri)
pnpm build                                     # vue-tsc --noEmit + vite build (genera dist/)
cargo test --manifest-path src-tauri/Cargo.toml  # tests de Rust (requiere dist/: corre antes pnpm build)
pnpm tauri build                               # instaladores locales
```

En Linux hacen falta `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev` y `patchelf`.

## Verificación antes de entregar

Lo mismo que corre la CI (`.github/workflows/ci.yml`):

1. `pnpm build` sin errores de tipos.
2. `cargo test --manifest-path src-tauri/Cargo.toml` en verde.
3. Si hay Podman disponible, probar el cambio contra Podman real (`pnpm tauri dev`).
4. **Revisar y actualizar `AGENTS.md` y `README.md`** (ver la regla al inicio).

## Convenciones

- **Idioma**: interfaz, mensajes de error, comentarios, documentación y mensajes de commit en **español**.
- **Commits**: estilo Conventional Commits en español (`feat: …`, `fix: …`, `test: …`, `chore: …`), con un cuerpo que explique el porqué cuando no sea obvio.
- **Frontend**: Composition API con `<script setup lang="ts">`; alias `@/` → `src/`. Toda llamada a Tauri pasa por `src/api/podman.ts`. Componentes base con shadcn-vue (`pnpm exec shadcn-vue add <componente>`), colores desde las variables CSS de `src/style.css` (tema claro y oscuro).
- **Backend**: funciones puras y testeables para construir comandos y parsear salidas; los tests viven en el mismo archivo (`#[cfg(test)]`).
- **Transparencia**: toda acción de la UI que ejecute podman debe ofrecer copiar su comando equivalente (`ActionButton` en botones, `CommandPreview` dentro de diálogos).
- **Diálogos de confirmación**: `AlertDialogAction` cierra el diálogo *antes* de ejecutar su `@click`. Controla la apertura con un `ref` booleano propio (`v-model:open`) y no limpies el elemento seleccionado al cerrar, o el handler de confirmar lo verá vacío.
- **Multiplataforma**: cualquier cambio en procesos, rutas o entorno debe funcionar en Windows (con `podman machine`) y Linux (rootless). Usa `#[cfg(windows)]` / `#[cfg(target_os = "linux")]` cuando haga falta.
- **Seguridad**: sin shell, acciones validadas contra listas cerradas (enums), capabilities mínimas. La CSP sigue en `null` y está pendiente de endurecer.

## Versiones y releases

La versión vive solo en `package.json`; `npm version X.Y.Z` sincroniza `Cargo.toml`/`Cargo.lock` mediante `scripts/version.mjs` y crea el tag. No edites la versión a mano en otros archivos. Detalles en [docs/RELEASES.md](docs/RELEASES.md).
