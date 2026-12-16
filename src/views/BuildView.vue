<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { RouterLink, useRoute } from "vue-router";
import { toast } from "vue-sonner";
import { open } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { CircleCheck, CircleX, Copy, FolderOpen, Hammer, Loader2, Square, X } from "@lucide/vue";
import { errorMessage, previewCommand, readTextFile } from "@/api/podman";
import { useBuild } from "@/composables/useBuild";
import CodeViewer from "@/components/CodeViewer.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";

const route = useRoute();
const { state, start, cancel } = useBuild();
const running = computed(() => state.phase === "running");

// Nombre de imagen válido para --tag: minúsculas, dígitos y . _ - / : (sin mayúsculas).
const TAG_RE = /^[a-z0-9]+([._\-/:][a-z0-9]+)*(:[A-Za-z0-9_][A-Za-z0-9_.-]{0,127})?$/;
const tagError = computed(() =>
  state.tag.trim() && !TAG_RE.test(state.tag.trim()) ? "Usa minúsculas, números y . _ - / : (p. ej. localhost/mi-app:1.0)" : "",
);
const canBuild = computed(() => !running.value && state.containerfile.trim() && !tagError.value);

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
      state.context = dirName(file);
      state.tag = `localhost/${slug(fileName(state.context))}:latest`;
    } else if (typeof base === "string") {
      state.containerfile = template(base);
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

async function copyCommand() {
  try {
    const cmd = await previewCommand({ kind: "build", tag: state.tag.trim() || undefined, context: state.context.trim() || undefined });
    await writeText(cmd);
    toast.success("Comando copiado", { description: "Ejecútalo junto al Containerfile guardado en disco." });
  } catch (e) {
    toast.error("No se pudo copiar", { description: errorMessage(e) });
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
        <p class="truncate text-xs text-muted-foreground">podman build con el Containerfile de abajo</p>
      </div>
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
        ><div v-for="(l, i) in state.lines" :key="i" :class="lineClass(l)">{{ l }}</div></pre>
      </section>
    </div>
  </div>
</template>
