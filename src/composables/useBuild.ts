import { reactive, readonly } from "vue";
import { cancelBuild, errorMessage, startBuild } from "@/api/podman";
import type { BuildArg, BuildOptions } from "@/types/podman";

export type BuildPhase = "idle" | "running" | "success" | "error" | "cancelled";

/** Líneas de salida que se conservan. */
const MAX_LINES = 5000;

// Estado único a nivel de módulo: sobrevive a salir y volver a la vista Construir,
// y la barra lateral puede mostrar que hay una construcción en curso.
const state = reactive({
  /** Formulario. */
  containerfile: "",
  tag: "",
  context: "",
  /** Filas de `--build-arg`; las que no tienen nombre se ignoran. */
  buildArgs: [] as BuildArg[],
  noCache: false,
  /** `--target` y `--platform` (vacíos = sin la opción). */
  target: "",
  platform: "",
  /** Ruta del Containerfile en disco (abierto o guardado); vacía si solo está en el editor. */
  filePath: "",
  /** Contenido tal como está en `filePath`, para saber si hay cambios sin guardar. */
  savedContent: "",
  /** Origen del formulario (`base:…` o `file:…`), para no pisar ediciones al volver. */
  source: "",
  /** Ejecución. */
  phase: "idle" as BuildPhase,
  lines: [] as string[],
  /** Líneas antiguas descartadas al superar `MAX_LINES`. */
  droppedLines: 0,
  imageId: "",
  error: "",
  startedAt: 0,
  finishedAt: 0,
});

let generation = 0;

/** Opciones tal como las recibe el backend (para construir y para copiar el comando). */
function options(): BuildOptions {
  return {
    tag: state.tag.trim() || undefined,
    build_args: state.buildArgs
      .filter((a) => a.name.trim())
      .map((a) => ({ name: a.name.trim(), value: a.value })),
    no_cache: state.noCache,
    target: state.target.trim() || undefined,
    platform: state.platform.trim() || undefined,
  };
}

async function start() {
  if (state.phase === "running") return;
  const gen = ++generation;
  Object.assign(state, { phase: "running", lines: [], droppedLines: 0, imageId: "", error: "", startedAt: Date.now(), finishedAt: 0 });
  try {
    await startBuild(
      { containerfile: state.containerfile, context: state.context.trim() || undefined, options: options() },
      (e) => {
        if (gen !== generation) return;
        if (e.kind === "line") {
          state.lines.push(e.text);
          if (state.lines.length > MAX_LINES) {
            state.droppedLines += state.lines.length - MAX_LINES;
            state.lines.splice(0, state.lines.length - MAX_LINES);
          }
        } else {
          state.phase = e.success ? "success" : "error";
          state.imageId = e.image_id ?? "";
          state.error = e.error ?? "";
          state.finishedAt = Date.now();
        }
      },
    );
  } catch (e) {
    state.phase = "error";
    state.error = errorMessage(e);
    state.finishedAt = Date.now();
  }
}

async function cancel() {
  if (state.phase !== "running") return;
  generation++; // ignora lo que aún llegue del proceso cancelado
  await cancelBuild().catch(() => {});
  state.phase = "cancelled";
  state.finishedAt = Date.now();
}

export function useBuild() {
  return { state, status: readonly(state), options, start, cancel };
}
