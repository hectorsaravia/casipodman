<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { useEventListener } from "@vueuse/core";
import { RouterLink, useRoute } from "vue-router";
import { toast } from "vue-sonner";
import { open, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { CircleCheck, CircleX, Copy, Download, FolderOpen, Hammer, Loader2, Plus, Save, Square, X } from "@lucide/vue";
import { errorMessage, previewCommand, readTextFile, writeTextFile } from "@/api/podman";
import { useBuild } from "@/composables/useBuild";
import CodeViewer from "@/components/CodeViewer.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";

const route = useRoute();
const { state, options, start, cancel } = useBuild();
const running = computed(() => state.phase === "running");

// Nombre de imagen válido para --tag: minúsculas, dígitos y . _ - / : (sin mayúsculas).
const TAG_RE = /^[a-z0-9]+([._\-/:][a-z0-9]+)*(:[A-Za-z0-9_][A-Za-z0-9_.-]{0,127})?$/;
const tagError = computed(() =>
  state.tag.trim() && !TAG_RE.test(state.tag.trim()) ? "Usa minúsculas, números y . _ - / : (p. ej. localhost/mi-app:1.0)" : "",
);
// Nombre de ARG: letra o _ seguida de letras, dígitos o _ (lo mismo que valida el backend).
const ARG_RE = /^[A-Za-z_][A-Za-z0-9_]*$/;
/** Error de cada fila de --build-arg (vacío si es válida; las filas en blanco se ignoran). */
const argErrors = computed(() =>
  state.buildArgs.map((a, i) => {
    const name = a.name.trim();
    if (!name) return a.value ? "Falta el nombre" : "";
    if (!ARG_RE.test(name)) return "Usa letras, números y _ (sin empezar por número)";
    const first = state.buildArgs.findIndex((b) => b.name.trim() === name);
    return first !== i ? "Nombre repetido" : "";
  }),
);
const hasArgErrors = computed(() => argErrors.value.some(Boolean));

// --target: etapas declaradas con `FROM … AS nombre` (para sugerirlas y avisar si no existe).
const TARGET_RE = /^[A-Za-z][A-Za-z0-9_.-]*$/;
const stages = computed(() =>
  [...state.containerfile.matchAll(/^\s*FROM\s+(?:--\S+\s+)*\S+\s+AS\s+(\S+)/gim)].map((m) => m[1]),
);
const targetError = computed(() => {
  const t = state.target.trim();
  return t && !TARGET_RE.test(t) ? "Usa letras, números, _ - . (empezando por letra)" : "";
});
const targetWarning = computed(() => {
  const t = state.target.trim();
  return t && !targetError.value && !stages.value.some((s) => s.toLowerCase() === t.toLowerCase())
    ? `El Containerfile no tiene una etapa «${t}» (FROM … AS ${t})`
    : "";
});

// --platform: una sola plataforma os/arquitectura[/variante].
const PLATFORM_RE = /^[a-z0-9_]+\/[a-z0-9_]+(\/[a-z0-9_]+)?$/;
const PLATFORMS = ["linux/amd64", "linux/arm64", "linux/arm/v7", "linux/arm/v6", "linux/386", "linux/ppc64le", "linux/s390x", "linux/riscv64"];
const platformError = computed(() => {
  const p = state.platform.trim();
  return p && !PLATFORM_RE.test(p) ? "Usa os/arquitectura en minúsculas, p. ej. linux/arm64" : "";
});

const canBuild = computed(
  () => !running.value && state.containerfile.trim() && !tagError.value && !hasArgErrors.value && !targetError.value && !platformError.value,
);

function addArg() {
  state.buildArgs.push({ name: "", value: "" });
}

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;
const dirName = (p: string) => p.replace(/[\\/][^\\/]*$/, "");
/** Nombre corto y válido para la etiqueta sugerida. */
const slug = (s: string) =>
  s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "imagen";

function template(base: string) {
  return `FROM ${base}

# Añade aquí tus instrucciones, por ejemplo:
# RUN apk add --no-cache curl
# COPY . /app
# WORKDIR /app
# CMD ["sh"]
`;
}

// Rellena el formulario desde la URL (?base=imagen o ?file=ruta) solo si cambió el origen,
// para no pisar lo editado al salir y volver.
watch(
  () => [route.query.base, route.query.file],
  async ([base, file]) => {
    const source = typeof file === "string" ? `file:${file}` : typeof base === "string" ? `base:${base}` : "";
    if (!source || source === state.source || running.value) return;
    if (typeof file === "string") {
      try {
        state.containerfile = await readTextFile(file);
      } catch (e) {
        toast.error("No se pudo abrir el Containerfile", { description: errorMessage(e) });
        return;
      }
      state.filePath = file;
      state.savedContent = state.containerfile;
      state.context = dirName(file);
      state.tag = `localhost/${slug(fileName(state.context))}:latest`;
    } else if (typeof base === "string") {
      state.containerfile = template(base);
      state.filePath = "";
      state.savedContent = "";
      state.context = "";
      const name = base.split("/").pop()?.split(":")[0] ?? base;
      state.tag = `localhost/${slug(name)}-custom:latest`;
    }
    state.source = source;
  },
  { immediate: true },
);

async function pickContext() {
  const dir = await open({ directory: true, multiple: false, title: "Carpeta de contexto" });
  if (typeof dir === "string") state.context = dir;
}

/** Hay cambios en el editor que no están en el archivo de disco. */
const dirty = computed(() => (state.filePath ? state.containerfile !== state.savedContent : !!state.containerfile.trim()));

/** Guarda en `filePath`; con `ask` (o sin archivo todavía) pregunta dónde. */
async function save(ask = false) {
  let path = state.filePath;
  if (ask || !path) {
    const sep = state.context.includes("\\") ? "\\" : "/";
    const suggested = path || (state.context.trim() ? `${state.context.trim().replace(/[\\/]+$/, "")}${sep}Containerfile` : "Containerfile");
    const picked = await saveDialog({ title: "Guardar Containerfile", defaultPath: suggested });
    if (!picked) return;
    path = picked;
  }
  const contents = state.containerfile;
  try {
    await writeTextFile(path, contents);
    state.filePath = path;
    state.savedContent = contents;
    toast.success("Containerfile guardado", { description: path });
  } catch (e) {
    toast.error("No se pudo guardar", { description: errorMessage(e) });
  }
}

// Ctrl+S (⌘S en macOS) guarda; con Mayús, "Guardar como…".
useEventListener(window, "keydown", (e: KeyboardEvent) => {
  if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "s") {
    e.preventDefault();
    save(e.shiftKey);
  }
});

async function copyCommand() {
  try {
    const cmd = await previewCommand({
      kind: "build",
      file: state.filePath || undefined,
      context: state.context.trim() || undefined,
      options: options(),
    });
    await writeText(cmd);
    if (!state.filePath) {
      toast.success("Comando copiado", { description: "Guarda el Containerfile en disco para ejecutarlo en una terminal." });
    } else if (dirty.value) {
      toast.warning("Comando copiado con cambios sin guardar", {
        description: "El archivo en disco no tiene lo que ves en el editor: guárdalo antes de ejecutar el comando.",
      });
    } else {
      toast.success("Comando copiado", { description: "Usa el Containerfile guardado en disco." });
    }
  } catch (e) {
    toast.error("No se pudo copiar", { description: errorMessage(e) });
  }
}

// Log de la construcción: copiar al portapapeles o guardar en un archivo.
function logText() {
  const dropped = state.droppedLines ? [`[… se omitieron ${state.droppedLines} líneas anteriores]`] : [];
  return [...dropped, ...state.lines].join("\n") + "\n";
}

async function copyLog() {
  try {
    await writeText(logText());
    toast.success("Log copiado", { description: `${state.lines.length} líneas` });
  } catch (e) {
    toast.error("No se pudo copiar", { description: errorMessage(e) });
  }
}

async function saveLog() {
  const d = new Date(state.startedAt || Date.now());
  const pad = (n: number) => String(n).padStart(2, "0");
  const stamp = `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}-${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`;
  const name = state.tag.trim() ? slug(state.tag.trim().split("/").pop()!.split(":")[0]) : "imagen";
  const path = await saveDialog({
    title: "Guardar log de la construcción",
    defaultPath: `build-${name}-${stamp}.log`,
    filters: [{ name: "Log", extensions: ["log", "txt"] }],
  });
  if (!path) return;
  try {
    await writeTextFile(path, logText());
    toast.success("Log guardado", { description: path });
  } catch (e) {
    toast.error("No se pudo guardar el log", { description: errorMessage(e) });
  }
}

// Salida: desplazamiento automático mientras el usuario esté al final.
const output = ref<HTMLElement | null>(null);
let stick = true;
function onScroll() {
  const el = output.value;
  if (el) stick = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
}
watch(
  () => state.lines.length,
  () => nextTick(() => {
    if (stick && output.value) output.value.scrollTop = output.value.scrollHeight;
  }),
);

watch(
  () => state.phase,
  (p, old) => {
    if (old !== "running") return;
    if (p === "success") toast.success("Imagen construida", { description: state.tag || state.imageId.slice(7, 19) });
    else if (p === "error") toast.error("La construcción falló", { description: state.error });
  },
);

const lineClass = (l: string) =>
  l.startsWith("STEP ") || l.startsWith("$ ")
    ? "font-semibold text-foreground"
    : l.startsWith("Error") || l.startsWith("error")
      ? "text-destructive"
      : l.startsWith("-->") || l.startsWith("COMMIT") || l.startsWith("Successfully")
        ? "text-(--syntax-string)"
        : "text-muted-foreground";

// Reloj para el tiempo transcurrido mientras se construye.
const now = ref(Date.now());
let clock: number | undefined;
watch(
  running,
  (r) => {
    clearInterval(clock);
    if (r) clock = window.setInterval(() => (now.value = Date.now()), 1000);
  },
  { immediate: true },
);
onBeforeUnmount(() => clearInterval(clock));

const elapsed = computed(() => {
  if (!state.startedAt) return "";
  const s = Math.round(((state.finishedAt || now.value) - state.startedAt) / 1000);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
});
</script>

<template>
  <div class="flex h-full flex-col">
    <header class="flex items-center gap-3 border-b px-4 py-2">
      <div class="min-w-0 flex-1">
        <h2 class="my-0">Construir imagen</h2>
        <p class="truncate text-xs text-muted-foreground" :title="state.filePath || undefined">
          <template v-if="state.filePath">
            {{ state.filePath }}<span v-if="dirty" class="text-amber-600 dark:text-amber-400"> · cambios sin guardar</span>
          </template>
          <template v-else>Containerfile sin guardar en disco</template>
        </p>
      </div>
      <Button variant="ghost" size="sm" title="Guardar (Ctrl+S)" @click="save()"><Save /> Guardar</Button>
      <Button v-if="state.filePath" variant="ghost" size="sm" title="Guardar en otro archivo (Ctrl+Mayús+S)" @click="save(true)">Guardar como…</Button>
      <Button variant="ghost" size="sm" @click="copyCommand"><Copy /> Comando</Button>
      <Button v-if="running" variant="destructive" size="sm" @click="cancel"><Square /> Cancelar</Button>
      <Button v-else size="sm" :disabled="!canBuild" @click="start"><Hammer /> Construir</Button>
    </header>

    <div class="grid gap-3 border-b px-4 py-3 md:grid-cols-2">
      <label class="grid gap-1 text-sm">
        <span class="text-xs text-muted-foreground">Etiqueta (opcional)</span>
        <Input v-model="state.tag" class="h-8 font-mono text-xs" placeholder="localhost/mi-app:latest" :disabled="running" :aria-invalid="!!tagError" />
        <span v-if="tagError" class="text-xs text-destructive">{{ tagError }}</span>
      </label>
      <div class="grid gap-1 text-sm">
        <span class="text-xs text-muted-foreground">Carpeta de contexto (para COPY/ADD)</span>
        <div class="flex gap-1">
          <Input v-model="state.context" class="h-8 font-mono text-xs" placeholder="Ninguna: contexto vacío" :disabled="running" aria-label="Carpeta de contexto" />
          <Button variant="outline" size="icon" class="size-8" aria-label="Elegir carpeta" :disabled="running" @click="pickContext"><FolderOpen /></Button>
          <Button v-if="state.context" variant="ghost" size="icon" class="size-8" aria-label="Quitar carpeta" :disabled="running" @click="state.context = ''"><X /></Button>
        </div>
      </div>
      <label class="grid gap-1 text-sm">
        <span class="text-xs text-muted-foreground">Etapa final (--target, opcional)</span>
        <Input
          v-model="state.target"
          list="build-stages"
          class="h-8 font-mono text-xs"
          :placeholder="stages.length ? `Última etapa; hay: ${stages.join(', ')}` : 'Última etapa'"
          :disabled="running"
          :aria-invalid="!!targetError"
        />
        <datalist id="build-stages"><option v-for="s in stages" :key="s" :value="s" /></datalist>
        <span v-if="targetError" class="text-xs text-destructive">{{ targetError }}</span>
        <span v-else-if="targetWarning" class="text-xs text-amber-600 dark:text-amber-400">{{ targetWarning }}</span>
      </label>
      <label class="grid gap-1 text-sm">
        <span class="text-xs text-muted-foreground">Plataforma (--platform, opcional)</span>
        <Input
          v-model="state.platform"
          list="build-platforms"
          class="h-8 font-mono text-xs"
          placeholder="La del sistema; p. ej. linux/arm64"
          title="Otra arquitectura necesita emulación (qemu-user-static) en el sistema o en la podman machine"
          :disabled="running"
          :aria-invalid="!!platformError"
        />
        <datalist id="build-platforms"><option v-for="p in PLATFORMS" :key="p" :value="p" /></datalist>
        <span v-if="platformError" class="text-xs text-destructive">{{ platformError }}</span>
      </label>
      <div class="grid gap-1 text-sm md:col-span-2">
        <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
          <span class="text-xs text-muted-foreground">Argumentos de construcción (--build-arg)</span>
          <Button variant="ghost" size="xs" :disabled="running" @click="addArg"><Plus /> Añadir</Button>
          <span class="flex-1" />
          <label class="flex items-center gap-2 text-xs" title="Vuelve a ejecutar todos los pasos sin reutilizar capas en caché">
            <Checkbox :model-value="state.noCache" :disabled="running" @update:model-value="(v) => (state.noCache = v === true)" />
            Sin caché (--no-cache)
          </label>
        </div>
        <div v-for="(arg, i) in state.buildArgs" :key="i" class="grid gap-0.5">
          <div class="flex items-center gap-1">
            <Input
              v-model="arg.name"
              class="h-8 w-56 font-mono text-xs"
              placeholder="NOMBRE"
              :disabled="running"
              :aria-invalid="!!argErrors[i]"
              :aria-label="`Nombre del argumento ${i + 1}`"
            />
            <span class="px-1 font-mono text-muted-foreground">=</span>
            <Input
              v-model="arg.value"
              class="h-8 flex-1 font-mono text-xs"
              placeholder="valor (vacío = cadena vacía)"
              :disabled="running"
              :aria-label="`Valor del argumento ${i + 1}`"
            />
            <Button variant="ghost" size="icon" class="size-8" :aria-label="`Quitar argumento ${i + 1}`" :disabled="running" @click="state.buildArgs.splice(i, 1)"><X /></Button>
          </div>
          <span v-if="argErrors[i]" class="text-xs text-destructive">{{ argErrors[i] }}</span>
        </div>
      </div>
    </div>

    <div class="flex min-h-0 flex-1 flex-col gap-3 p-4">
      <div class="min-h-40 flex-1 overflow-hidden rounded-md border">
        <CodeViewer v-model:value="state.containerfile" language="containerfile" :readonly="running" />
      </div>

      <section v-if="state.phase !== 'idle'" class="flex h-64 shrink-0 flex-col overflow-hidden rounded-md border">
        <header class="flex items-center gap-2 border-b px-3 py-1.5 text-sm">
          <template v-if="state.phase === 'running'">
            <Loader2 class="size-4 animate-spin text-muted-foreground" /> Construyendo…
          </template>
          <template v-else-if="state.phase === 'success'">
            <CircleCheck class="size-4 text-green-600" /> Completada
          </template>
          <template v-else-if="state.phase === 'error'">
            <CircleX class="size-4 text-destructive" /> Falló
          </template>
          <template v-else><Square class="size-4 text-muted-foreground" /> Cancelada</template>
          <span class="text-xs text-muted-foreground tabular-nums">{{ elapsed }}</span>
          <span class="flex-1" />
          <template v-if="state.lines.length">
            <Button variant="ghost" size="icon" class="size-7" title="Copiar log" aria-label="Copiar log" @click="copyLog"><Copy /></Button>
            <Button variant="ghost" size="icon" class="size-7" title="Guardar log en un archivo" aria-label="Guardar log" @click="saveLog"><Download /></Button>
          </template>
          <Badge v-if="state.phase === 'success' && state.imageId" variant="secondary" class="font-mono">
            {{ state.imageId.replace(/^sha256:/, "").slice(0, 12) }}
          </Badge>
          <Button v-if="state.phase === 'success' && state.imageId" as-child size="sm" variant="outline">
            <RouterLink :to="{ name: 'image', params: { id: state.imageId.replace(/^sha256:/, '') } }">Ver imagen</RouterLink>
          </Button>
        </header>
        <p v-if="state.phase === 'error' && state.error" class="border-b bg-destructive/10 px-3 py-1.5 text-sm text-destructive">
          {{ state.error }}
        </p>
        <pre
          ref="output"
          class="min-h-0 flex-1 overflow-auto px-3 py-2 font-mono text-xs leading-5"
          @scroll="onScroll"
        ><div v-if="state.droppedLines" class="text-muted-foreground italic">[… se omitieron {{ state.droppedLines }} líneas anteriores]</div><div v-for="(l, i) in state.lines" :key="i" :class="lineClass(l)">{{ l }}</div></pre>
      </section>
    </div>
  </div>
</template>
