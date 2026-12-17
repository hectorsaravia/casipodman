<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { RouterLink, useRoute, useRouter } from "vue-router";
import { toast } from "vue-sonner";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { ArrowLeft, Copy, RefreshCw } from "@lucide/vue";
import { containerAction, errorMessage, inspectContainer, kubeGenerate, previewCommand } from "@/api/podman";
import type { ContainerAction, ContainerInspect } from "@/types/podman";
import ActionButton from "@/components/ActionButton.vue";
import LogsPanel from "@/components/LogsPanel.vue";
import CodePanel from "@/components/CodePanel.vue";
import StatsChart from "@/components/StatsChart.vue";
import { useContainerStats } from "@/composables/useContainerStats";
import { bytes, bytesPerSec, percent } from "@/lib/format";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";

const route = useRoute();
const router = useRouter();

const id = computed(() => String(route.params.id));
const tabs = ["summary", "stats", "logs", "yaml", "inspect"] as const;
type Tab = (typeof tabs)[number];
// La pestaña vive en la URL (`/containers/:id/:tab`) para poder enlazarla.
const tab = computed<Tab>({
  get: () => (tabs.includes(route.params.tab as Tab) ? (route.params.tab as Tab) : "summary"),
  set: (t) => router.replace({ name: "container", params: { id: id.value, tab: t } }),
});

const data = ref<ContainerInspect | null>(null);
const error = ref("");
const loading = ref(false);
const busy = ref(false);

const json = computed(() => (data.value ? JSON.stringify(data.value, null, 2) : ""));
const name = computed(() => data.value?.Name.replace(/^\//, "") || id.value.slice(0, 12));
const status = computed(() => data.value?.State?.Status ?? "desconocido");
const running = computed(() => data.value?.State?.Running === true);

const date = (s?: string) => {
  if (!s || s.startsWith("0001-")) return "—";
  // Podman da nanosegundos; WebKit (Linux) solo acepta hasta milisegundos.
  const d = new Date(s.replace(/(\.\d{3})\d+/, "$1"));
  return Number.isNaN(d.getTime()) ? s : d.toLocaleString();
};
const list = (v?: string[] | string | null) => (Array.isArray(v) ? v.join(" ") : v || "");

const ports = computed(() =>
  Object.entries(data.value?.NetworkSettings?.Ports ?? {}).flatMap(([port, binds]) =>
    binds?.length ? binds.map((b) => `${b.HostIp || "0.0.0.0"}:${b.HostPort} → ${port}`) : [`${port} (sin publicar)`],
  ),
);

const summary = computed(() => {
  const d = data.value;
  if (!d) return [];
  return [
    { label: "ID", value: d.Id, mono: true },
    { label: "Imagen", value: d.ImageName || d.Image || "", mono: true },
    { label: "Comando", value: [list(d.Config?.Entrypoint), list(d.Config?.Cmd)].filter(Boolean).join(" "), mono: true },
    { label: "Directorio de trabajo", value: d.Config?.WorkingDir || "—", mono: true },
    { label: "Creado", value: date(d.Created) },
    { label: "Iniciado", value: date(d.State?.StartedAt) },
    { label: "Finalizado", value: running.value ? "—" : `${date(d.State?.FinishedAt)} (código ${d.State?.ExitCode ?? "?"})` },
    { label: "Reinicio", value: d.HostConfig?.RestartPolicy?.Name || "no" },
  ];
});

async function load() {
  loading.value = true;
  try {
    data.value = await inspectContainer(id.value);
    error.value = "";
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    loading.value = false;
  }
}

async function run(action: ContainerAction) {
  busy.value = true;
  try {
    await containerAction(id.value, action);
    toast.success(`Contenedor ${name.value} ${action === "start" ? "iniciado" : "detenido"}`);
  } catch (e) {
    toast.error(`No se pudo completar la acción sobre ${name.value}`, { description: errorMessage(e) });
  } finally {
    busy.value = false;
    await load();
  }
}

async function copy(text: string, what: string) {
  try {
    await writeText(text);
    toast.success(`${what} copiado`);
  } catch (e) {
    toast.error(`No se pudo copiar`, { description: errorMessage(e) });
  }
}

const copyStatsCommand = async () => copy(await previewCommand({ kind: "stats" }, id.value), "Comando");

// YAML de Kubernetes: se genera la primera vez que se abre la pestaña.
// Podman no genera el YAML de un contenedor que forma parte de un pod
// ("use generate on the pod itself"), así que en ese caso se genera el del pod.
const pod = computed(() => data.value?.Pod || "");
const kubeTarget = computed(() => (data.value ? pod.value || id.value : ""));
const kube = reactive({ text: "", loading: false, error: "", for: "" });
watch(
  [tab, kubeTarget],
  async ([t, i]) => {
    if (t !== "yaml" || !i || kube.for === i || kube.loading) return;
    kube.loading = true;
    kube.error = "";
    try {
      kube.text = await kubeGenerate(i);
      kube.for = i;
    } catch (e) {
      kube.text = "";
      kube.error = errorMessage(e);
    } finally {
      kube.loading = false;
    }
  },
  { immediate: true },
);

// Stats: se empiezan a recoger al abrir la pestaña y siguen mientras la vista esté abierta,
// así el histórico no se pierde al cambiar de pestaña.
const stats = useContainerStats(id);
watch(
  [tab, running, id],
  ([t, r]) => {
    if (t === "stats" && r) stats.start();
    else if (!r) stats.stop();
  },
  { immediate: true },
);
const s = stats.latest;
const memPct = computed(() => (s.value && s.value.mem_limit ? (s.value.mem_usage / s.value.mem_limit) * 100 : 0));
const charts = computed(() => {
  const d = stats.series.value;
  return [
    { title: "CPU", format: percent, series: [{ label: "uso", values: d.cpu, color: "--series-1" }] },
    { title: "Memoria", format: bytes, series: [{ label: "uso", values: d.mem, color: "--series-1" }] },
    {
      title: "Red",
      format: bytesPerSec,
      series: [
        { label: "recibido", values: d.netIn, color: "--series-1" },
        { label: "enviado", values: d.netOut, color: "--series-2" },
      ],
    },
    {
      title: "Disco",
      format: bytesPerSec,
      series: [
        { label: "lectura", values: d.blockIn, color: "--series-1" },
        { label: "escritura", values: d.blockOut, color: "--series-2" },
      ],
    },
  ];
});

watch(id, load, { immediate: true });
</script>

<template>
  <div class="flex h-full flex-col">
    <header class="flex items-center gap-3 border-b px-4 py-2">
      <Button as-child variant="ghost" size="icon-sm" aria-label="Volver a contenedores">
        <RouterLink to="/containers"><ArrowLeft /></RouterLink>
      </Button>
      <div class="min-w-0 flex-1">
        <h2 class="my-0 truncate">{{ name }}</h2>
        <p class="truncate text-xs text-muted-foreground">{{ data?.ImageName || data?.Image }}</p>
      </div>
      <Badge
        v-if="data"
        :variant="running ? 'default' : 'secondary'"
        :class="running ? 'bg-green-600 text-white dark:bg-green-700' : ''"
      >
        {{ status }}
      </Badge>
      <template v-if="data">
        <ActionButton
          v-if="!running"
          label="Iniciar"
          :kind="{ kind: 'container', action: 'start' }"
          :target="id"
          :disabled="busy"
          @run="run('start')"
        />
        <ActionButton
          v-else
          label="Detener"
          :kind="{ kind: 'container', action: 'stop' }"
          :target="id"
          :disabled="busy"
          @run="run('stop')"
        />
      </template>
      <Button variant="ghost" size="icon-sm" aria-label="Actualizar" :disabled="loading" @click="load">
        <RefreshCw :class="{ 'animate-spin': loading }" />
      </Button>
    </header>

    <p v-if="error" class="px-4 py-2 text-sm text-destructive">{{ error }}</p>

    <Tabs v-if="data" v-model="tab" class="min-h-0 flex-1 gap-0">
      <TabsList class="mx-4 mt-3">
        <TabsTrigger value="summary">Resumen</TabsTrigger>
        <TabsTrigger value="stats">Stats</TabsTrigger>
        <TabsTrigger value="logs">Logs</TabsTrigger>
        <TabsTrigger value="yaml">YAML</TabsTrigger>
        <TabsTrigger value="inspect">Inspect</TabsTrigger>
      </TabsList>

      <TabsContent value="summary" class="min-h-0 overflow-auto p-4">
        <dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
          <template v-for="row in summary" :key="row.label">
            <dt class="text-muted-foreground">{{ row.label }}</dt>
            <dd class="break-all" :class="{ 'font-mono text-xs leading-5': row.mono }">{{ row.value }}</dd>
          </template>
          <dt class="text-muted-foreground">Puertos</dt>
          <dd class="font-mono text-xs leading-5">
            <div v-for="p in ports" :key="p">{{ p }}</div>
            <span v-if="!ports.length">—</span>
          </dd>
          <dt class="text-muted-foreground">Montajes</dt>
          <dd class="font-mono text-xs leading-5">
            <div v-for="m in data.Mounts ?? []" :key="m.Destination">
              {{ m.Name || m.Source }} → {{ m.Destination }}
              <span class="text-muted-foreground">({{ m.Type }}{{ m.RW === false ? ", solo lectura" : "" }})</span>
            </div>
            <span v-if="!data.Mounts?.length">—</span>
          </dd>
        </dl>
      </TabsContent>

      <TabsContent value="stats" class="min-h-0 overflow-auto p-4 pt-3">
        <div v-if="!running" class="rounded-lg border border-dashed p-8 text-center text-sm text-muted-foreground">
          El contenedor no está en ejecución. Inícialo para ver su consumo.
        </div>
        <template v-else>
          <p v-if="stats.error.value" class="mb-3 text-sm text-destructive">{{ stats.error.value }}</p>
          <div class="mb-3 flex items-center gap-2 text-xs text-muted-foreground">
            <span class="relative flex size-2">
              <span v-if="stats.active.value" class="absolute inline-flex size-full animate-ping rounded-full bg-green-500 opacity-60" />
              <span class="relative inline-flex size-2 rounded-full" :class="stats.active.value ? 'bg-green-500' : 'bg-muted-foreground'" />
            </span>
            {{ stats.active.value ? (s ? "En vivo, cada 2 s · últimos 5 min" : "Esperando la primera muestra…") : "Detenido" }}
            <span class="flex-1" />
            <Button variant="ghost" size="sm" @click="copyStatsCommand"><Copy /> Comando</Button>
          </div>

          <!-- Valores actuales -->
          <div class="mb-4 grid grid-cols-2 gap-3 lg:grid-cols-4">
            <div class="rounded-lg border p-3">
              <div class="text-xs text-muted-foreground">CPU</div>
              <div class="text-2xl font-semibold tabular-nums">{{ s ? percent(s.cpu) : "—" }}</div>
            </div>
            <div class="rounded-lg border p-3">
              <div class="text-xs text-muted-foreground">Memoria</div>
              <div class="text-2xl font-semibold tabular-nums">{{ s ? bytes(s.mem_usage) : "—" }}</div>
              <div v-if="s" class="mt-2">
                <div class="h-1.5 overflow-hidden rounded-full bg-muted">
                  <div class="h-full rounded-full bg-(--series-1)" :style="{ width: `${Math.min(memPct, 100)}%` }" />
                </div>
                <div class="mt-1 text-xs text-muted-foreground tabular-nums">
                  {{ percent(memPct) }} de {{ bytes(s.mem_limit) }}
                </div>
              </div>
            </div>
            <div class="rounded-lg border p-3">
              <div class="text-xs text-muted-foreground">Red (total)</div>
              <div class="mt-1 text-sm tabular-nums">↓ {{ s ? bytes(s.net_in) : "—" }}</div>
              <div class="text-sm tabular-nums">↑ {{ s ? bytes(s.net_out) : "—" }}</div>
            </div>
            <div class="rounded-lg border p-3">
              <div class="text-xs text-muted-foreground">Procesos</div>
              <div class="text-2xl font-semibold tabular-nums">{{ s ? s.pids : "—" }}</div>
              <div v-if="s" class="text-xs text-muted-foreground tabular-nums">
                Disco: {{ bytes(s.block_in) }} leídos · {{ bytes(s.block_out) }} escritos
              </div>
            </div>
          </div>

          <div class="grid gap-3 xl:grid-cols-2">
            <StatsChart
              v-for="c in charts"
              :key="c.title"
              :title="c.title"
              :t="stats.series.value.t"
              :series="c.series"
              :format="c.format"
            />
          </div>
        </template>
      </TabsContent>

      <TabsContent value="logs" class="min-h-0 pt-3">
        <LogsPanel :id="id" :name="name" embedded />
      </TabsContent>

      <TabsContent value="yaml" class="min-h-0 p-4 pt-3">
        <CodePanel
          :value="kube.text"
          language="yaml"
          label="YAML"
          :command="{ kind: { kind: 'kube' }, target: kubeTarget }"
          :loading="kube.loading"
          :error="kube.error"
        >
          <template #actions>
            <span v-if="pod" class="ml-2 text-xs text-muted-foreground">
              El contenedor pertenece al pod <span class="font-mono">{{ pod.slice(0, 12) }}</span>: se muestra el YAML del pod completo
            </span>
            <span v-else class="ml-2 text-xs text-muted-foreground">Pod de Kubernetes equivalente (podman kube generate)</span>
          </template>
        </CodePanel>
      </TabsContent>

      <TabsContent value="inspect" class="min-h-0 p-4 pt-3">
        <CodePanel :value="json" language="json" label="JSON" :command="{ kind: { kind: 'inspect' }, target: id }" />
      </TabsContent>
    </Tabs>
  </div>
</template>
