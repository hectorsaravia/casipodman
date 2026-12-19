<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { toast } from "vue-sonner";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, Loader2, Play, Plus, X } from "@lucide/vue";
import { errorMessage, inspectImage, runContainer } from "@/api/podman";
import type { PreviewKind, PublishPort, RunOptions } from "@/types/podman";
import CommandPreview from "@/components/CommandPreview.vue";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";

const route = useRoute();
const router = useRouter();

type Protocol = PublishPort["protocol"];
interface PortRow { hostIp: string; hostPort: string; containerPort: string; protocol: Protocol }
interface EnvRow { name: string; value: string }
interface VolumeRow { source: string; target: string; readOnly: boolean }

const form = reactive({
  image: "",
  name: "",
  ports: [] as PortRow[],
  env: [] as EnvRow[],
  volumes: [] as VolumeRow[],
});
const running = ref(false);
/** Puertos que declara la imagen (`EXPOSE`), si está descargada. */
const exposed = ref<string[]>([]);

// --- Validación (la misma que hace el backend en `RunOptions::validate`) ---
const NAME_RE = /^[a-zA-Z0-9][a-zA-Z0-9_.-]*$/;
const PORT_RE = /^\d{1,5}$/;
const IPV4_RE = /^(25[0-5]|2[0-4]\d|1?\d?\d)(\.(25[0-5]|2[0-4]\d|1?\d?\d)){3}$/;
const IPV6_RE = /^[0-9a-fA-F:.]*:[0-9a-fA-F:.]*$/;

const imageError = computed(() => (/\s/.test(form.image.trim()) ? "El nombre de la imagen no puede tener espacios" : ""));
const nameError = computed(() => {
  const n = form.name.trim();
  return n && !NAME_RE.test(n) ? "Usa letras, números y _ . - (empezando por letra o número)" : "";
});

const isPort = (s: string) => PORT_RE.test(s) && +s >= 1 && +s <= 65535;
const portErrors = computed(() =>
  form.ports.map((p, i) => {
    const [ip, host, cont] = [p.hostIp.trim(), p.hostPort.trim(), p.containerPort.trim()];
    if (!cont) return ip || host ? "Falta el puerto del contenedor" : "";
    if (!isPort(cont)) return "El puerto del contenedor va de 1 a 65535";
    if (host && !isPort(host)) return "El puerto del host va de 1 a 65535 (o vacío para uno libre)";
    if (ip && !IPV4_RE.test(ip) && !IPV6_RE.test(ip)) return "IP no válida (p. ej. 127.0.0.1)";
    const key = (q: PortRow) => `${q.hostIp.trim()}|${+q.hostPort.trim()}|${q.protocol}`;
    const first = form.ports.findIndex((q) => q.hostPort.trim() && q.containerPort.trim() && key(q) === key(p));
    return host && first !== i ? `El puerto del host ${host} está repetido` : "";
  }),
);

const envErrors = computed(() =>
  form.env.map((e, i) => {
    const name = e.name.trim();
    if (!name) return e.value ? "Falta el nombre" : "";
    if (/[=\s]/.test(name)) return "El nombre no puede tener = ni espacios";
    return form.env.findIndex((f) => f.name.trim() === name) !== i ? "Variable repetida" : "";
  }),
);

// Rutas de volumen: lo mismo que `VolumeMount::source_path`/`target_path` y `RunOptions::validate`.
const WIN_ABS_RE = /^[A-Za-z]:[\\/]/;
/** Origen sin espacios ni el prefijo `\\?\` de las rutas largas de Windows. */
function sourcePath(s: string) {
  const t = s.trim();
  return t.startsWith("\\\\?\\") && WIN_ABS_RE.test(t.slice(4)) ? t.slice(4) : t;
}
/** Destino dentro del contenedor (Linux): `\` → `/` y `/` inicial si falta. */
function targetPath(t: string) {
  const p = t.trim().replace(/\\/g, "/");
  return !p || p.startsWith("/") ? p : `/${p}`;
}
/** Ruta absoluta del host (POSIX, o de Windows con letra de unidad) o nombre de volumen. */
function sourceOk(s: string) {
  if (s.startsWith("/")) return !s.includes(":");
  if (WIN_ABS_RE.test(s)) return !s.slice(2).includes(":");
  return NAME_RE.test(s);
}
const volumeErrors = computed(() =>
  form.volumes.map((v, i) => {
    const [source, target] = [sourcePath(v.source), targetPath(v.target)];
    if (!source && !target) return "";
    if (source.startsWith("\\\\")) return "Origen: podman no puede montar rutas de red ni de WSL; usa una carpeta local (C:\\…) o un volumen";
    if (!sourceOk(source)) return "Origen: una ruta absoluta del host (p. ej. C:\\datos o /home/ana/datos) o el nombre de un volumen";
    if (!target) return "Falta el destino: una ruta dentro del contenedor (p. ej. /data)";
    if (target.includes(":")) return "Destino: es una ruta dentro del contenedor, que es Linux (p. ej. /data), no del host";
    return form.volumes.findIndex((w) => targetPath(w.target) === target) !== i ? "Destino repetido" : "";
  }),
);
/** Aviso cuando el destino escrito se normaliza (p. ej. `\data` → `/data`). */
const targetHints = computed(() =>
  form.volumes.map((v) => {
    const typed = v.target.trim();
    const path = targetPath(typed);
    return typed && path !== typed ? `Se montará en ${path} (ruta del contenedor, con /)` : "";
  }),
);

const canRun = computed(
  () =>
    !running.value &&
    !!form.image.trim() &&
    !imageError.value &&
    !nameError.value &&
    ![...portErrors.value, ...envErrors.value, ...volumeErrors.value].some(Boolean),
);

/** Opciones tal como las recibe el backend; las filas vacías se ignoran. */
const options = computed<RunOptions>(() => ({
  image: form.image.trim(),
  name: form.name.trim() || undefined,
  // Solo filas con números válidos: con errores no se puede ejecutar y el comando no se rompe.
  ports: form.ports
    .filter((p) => isPort(p.containerPort.trim()))
    .map((p) => ({
      host_ip: p.hostIp.trim() || undefined,
      host_port: isPort(p.hostPort.trim()) ? Number(p.hostPort) : undefined,
      container_port: Number(p.containerPort),
      protocol: p.protocol,
    })),
  env: form.env.filter((e) => e.name.trim()).map((e) => ({ name: e.name.trim(), value: e.value })),
  volumes: form.volumes
    .filter((v) => v.source.trim() || v.target.trim())
    .map((v) => ({ source: v.source.trim(), target: v.target.trim(), read_only: v.readOnly })),
}));
const runKind = computed<PreviewKind>(() => ({ kind: "run", options: options.value }));

function addPort(containerPort = "", protocol: Protocol = "tcp") {
  form.ports.push({ hostIp: "", hostPort: "", containerPort, protocol });
}
const addEnv = () => form.env.push({ name: "", value: "" });
const addVolume = () => form.volumes.push({ source: "", target: "", readOnly: false });

async function pickSource(v: VolumeRow) {
  const dir = await open({ directory: true, multiple: false, title: "Carpeta del host" });
  if (typeof dir === "string") v.source = dir;
}

// Puertos `EXPOSE` de la imagen, si ya está descargada (si no, podman la descargará al ejecutar).
let lookup = 0;
async function loadExposed(image: string, prefill: boolean) {
  const n = ++lookup;
  exposed.value = [];
  if (!image) return;
  try {
    const data = (await inspectImage(image)) as { Config?: { ExposedPorts?: Record<string, unknown> | null } };
    if (n !== lookup) return;
    exposed.value = Object.keys(data.Config?.ExposedPorts ?? {});
    if (prefill && !form.ports.length) {
      for (const p of exposed.value) {
        const [port, proto] = p.split("/");
        addPort(port, proto === "udp" || proto === "sctp" ? proto : "tcp");
      }
    }
  } catch {
    // La imagen no está en local: no hay nada que sugerir.
  }
}

// Rellena la imagen desde la URL (?image=…), p. ej. al venir de Imágenes o Buscar.
watch(
  () => route.query.image,
  (image) => {
    if (typeof image !== "string" || !image || image === form.image) return;
    Object.assign(form, { image, name: "", ports: [], env: [], volumes: [] });
    loadExposed(image, true);
  },
  { immediate: true },
);

/** Sugerencias de puertos al terminar de escribir la imagen a mano (sin rellenar filas). */
function onImageBlur() {
  if (form.image.trim()) loadExposed(form.image.trim(), false);
}

async function run() {
  if (!canRun.value) return;
  running.value = true;
  const label = form.name.trim() || form.image.trim();
  try {
    const id = await runContainer(options.value);
    toast.success(`Contenedor ${label} en marcha`, { description: id.slice(0, 12) });
    await router.push({ name: "container", params: { id, tab: "logs" } });
  } catch (e) {
    toast.error(`No se pudo ejecutar ${label}`, { description: errorMessage(e) });
  } finally {
    running.value = false;
  }
}

const selectClass =
  "h-8 rounded-lg border border-input bg-transparent px-2 font-mono text-xs outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50 dark:bg-input/30";
</script>

<template>
  <div class="flex h-full flex-col">
    <header class="flex items-center gap-3 border-b px-4 py-2">
      <div class="min-w-0 flex-1">
        <h2 class="my-0">Ejecutar contenedor</h2>
        <p class="truncate text-xs text-muted-foreground">
          Crea y arranca un contenedor en segundo plano (<code>podman run --detach</code>). Si la imagen no está descargada, podman la descarga antes.
        </p>
      </div>
      <Button size="sm" :disabled="!canRun" @click="run">
        <Loader2 v-if="running" class="animate-spin" />
        <Play v-else />
        {{ running ? "Ejecutando…" : "Ejecutar" }}
      </Button>
    </header>

    <form class="grid min-h-0 flex-1 content-start gap-4 overflow-auto px-4 py-3" @submit.prevent="run">
      <div class="grid gap-3 md:grid-cols-2">
        <label class="grid gap-1 text-sm">
          <span class="text-xs text-muted-foreground">Imagen</span>
          <Input
            v-model="form.image"
            class="h-8 font-mono text-xs"
            placeholder="docker.io/library/nginx:latest"
            :disabled="running"
            :aria-invalid="!!imageError"
            @blur="onImageBlur"
          />
          <span v-if="imageError" class="text-xs text-destructive">{{ imageError }}</span>
          <span v-else-if="exposed.length" class="text-xs text-muted-foreground">Puertos que expone la imagen: {{ exposed.join(", ") }}</span>
        </label>
        <label class="grid gap-1 text-sm">
          <span class="text-xs text-muted-foreground">Nombre (--name, opcional)</span>
          <Input v-model="form.name" class="h-8 font-mono text-xs" placeholder="Aleatorio" :disabled="running" :aria-invalid="!!nameError" />
          <span v-if="nameError" class="text-xs text-destructive">{{ nameError }}</span>
        </label>
      </div>

      <!-- Puertos -->
      <section class="grid gap-1 text-sm">
        <div class="flex items-center gap-2">
          <span class="text-xs text-muted-foreground">Puertos (--publish)</span>
          <Button type="button" variant="ghost" size="xs" :disabled="running" @click="addPort()"><Plus /> Añadir</Button>
        </div>
        <div v-for="(p, i) in form.ports" :key="i" class="grid gap-0.5">
          <div class="flex items-center gap-1">
            <Input
              v-model="p.hostIp"
              class="h-8 w-36 font-mono text-xs"
              placeholder="IP (todas)"
              title="IP del host en la que escuchar; vacía = todas. Usa 127.0.0.1 para que solo se acceda desde este equipo."
              :disabled="running"
              :aria-label="`IP del host del puerto ${i + 1}`"
            />
            <Input
              v-model="p.hostPort"
              inputmode="numeric"
              class="h-8 w-32 font-mono text-xs"
              placeholder="host (libre)"
              :disabled="running"
              :aria-invalid="!!portErrors[i]"
              :aria-label="`Puerto del host ${i + 1}`"
            />
            <span class="px-1 font-mono text-muted-foreground">→</span>
            <Input
              v-model="p.containerPort"
              inputmode="numeric"
              class="h-8 w-28 font-mono text-xs"
              placeholder="contenedor"
              :disabled="running"
              :aria-invalid="!!portErrors[i]"
              :aria-label="`Puerto del contenedor ${i + 1}`"
            />
            <select v-model="p.protocol" :class="selectClass" :disabled="running" :aria-label="`Protocolo del puerto ${i + 1}`">
              <option value="tcp">tcp</option>
              <option value="udp">udp</option>
              <option value="sctp">sctp</option>
            </select>
            <Button type="button" variant="ghost" size="icon" class="size-8" :aria-label="`Quitar puerto ${i + 1}`" :disabled="running" @click="form.ports.splice(i, 1)"><X /></Button>
          </div>
          <span v-if="portErrors[i]" class="text-xs text-destructive">{{ portErrors[i] }}</span>
        </div>
      </section>

      <!-- Variables de entorno -->
      <section class="grid gap-1 text-sm">
        <div class="flex items-center gap-2">
          <span class="text-xs text-muted-foreground">Variables de entorno (--env)</span>
          <Button type="button" variant="ghost" size="xs" :disabled="running" @click="addEnv"><Plus /> Añadir</Button>
        </div>
        <div v-for="(e, i) in form.env" :key="i" class="grid gap-0.5">
          <div class="flex items-center gap-1">
            <Input
              v-model="e.name"
              class="h-8 w-56 font-mono text-xs"
              placeholder="NOMBRE"
              :disabled="running"
              :aria-invalid="!!envErrors[i]"
              :aria-label="`Nombre de la variable ${i + 1}`"
            />
            <span class="px-1 font-mono text-muted-foreground">=</span>
            <Input
              v-model="e.value"
              class="h-8 flex-1 font-mono text-xs"
              placeholder="valor (vacío = cadena vacía)"
              :disabled="running"
              :aria-label="`Valor de la variable ${i + 1}`"
            />
            <Button type="button" variant="ghost" size="icon" class="size-8" :aria-label="`Quitar variable ${i + 1}`" :disabled="running" @click="form.env.splice(i, 1)"><X /></Button>
          </div>
          <span v-if="envErrors[i]" class="text-xs text-destructive">{{ envErrors[i] }}</span>
        </div>
      </section>

      <!-- Volúmenes -->
      <section class="grid gap-1 text-sm">
        <div class="flex items-center gap-2">
          <span class="text-xs text-muted-foreground">Volúmenes (--volume)</span>
          <Button type="button" variant="ghost" size="xs" :disabled="running" @click="addVolume"><Plus /> Añadir</Button>
        </div>
        <div v-for="(v, i) in form.volumes" :key="i" class="grid gap-0.5">
          <div class="flex items-center gap-1">
            <Input
              v-model="v.source"
              class="h-8 flex-1 font-mono text-xs"
              placeholder="Carpeta del host (C:\… o /…) o volumen"
              :disabled="running"
              :aria-invalid="!!volumeErrors[i]"
              :aria-label="`Origen del volumen ${i + 1}`"
            />
            <Button type="button" variant="outline" size="icon" class="size-8" :aria-label="`Elegir carpeta del volumen ${i + 1}`" :disabled="running" @click="pickSource(v)"><FolderOpen /></Button>
            <span class="px-1 font-mono text-muted-foreground">→</span>
            <Input
              v-model="v.target"
              class="h-8 flex-1 font-mono text-xs"
              placeholder="/ruta/en/el/contenedor"
              :disabled="running"
              :aria-invalid="!!volumeErrors[i]"
              :aria-label="`Destino del volumen ${i + 1}`"
            />
            <label class="flex items-center gap-1.5 px-1 text-xs" title="Montar en solo lectura (:ro)">
              <Checkbox :model-value="v.readOnly" :disabled="running" @update:model-value="(val) => (v.readOnly = val === true)" />
              Solo lectura
            </label>
            <Button type="button" variant="ghost" size="icon" class="size-8" :aria-label="`Quitar volumen ${i + 1}`" :disabled="running" @click="form.volumes.splice(i, 1)"><X /></Button>
          </div>
          <span v-if="volumeErrors[i]" class="text-xs text-destructive">{{ volumeErrors[i] }}</span>
          <span v-else-if="targetHints[i]" class="text-xs text-muted-foreground">{{ targetHints[i] }}</span>
        </div>
      </section>

      <section class="grid gap-1 text-sm">
        <span class="text-xs text-muted-foreground">Comando equivalente</span>
        <CommandPreview :kind="runKind" />
      </section>
    </form>
  </div>
</template>
