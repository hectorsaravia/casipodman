<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { RouterLink, useRoute, useRouter } from "vue-router";
import { ArrowLeft, Play, RefreshCw } from "@lucide/vue";
import { errorMessage, imageContainerfile, inspectImage } from "@/api/podman";
import CodePanel from "@/components/CodePanel.vue";
import { bytes } from "@/lib/format";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";

/** Subconjunto de `podman image inspect` que se muestra en el resumen. */
interface ImageInspect {
  Id: string;
  RepoTags?: string[] | null;
  Created?: string;
  Size?: number;
  Architecture?: string;
  Os?: string;
  Author?: string;
  Config?: {
    Cmd?: string[] | null;
    Entrypoint?: string[] | null;
    WorkingDir?: string;
    User?: string;
    Env?: string[] | null;
    ExposedPorts?: Record<string, unknown> | null;
    Labels?: Record<string, string> | null;
  };
}

const route = useRoute();
const router = useRouter();
const id = computed(() => String(route.params.id));

const tabs = ["summary", "containerfile", "inspect"] as const;
type Tab = (typeof tabs)[number];
const tab = computed<Tab>({
  get: () => (tabs.includes(route.params.tab as Tab) ? (route.params.tab as Tab) : "summary"),
  set: (t) => router.replace({ name: "image", params: { id: id.value, tab: t } }),
});

const data = ref<ImageInspect | null>(null);
const error = ref("");
const loading = ref(false);
const json = computed(() => (data.value ? JSON.stringify(data.value, null, 2) : ""));
const title = computed(() => data.value?.RepoTags?.[0] ?? id.value.replace(/^sha256:/, "").slice(0, 12));

const date = (s?: string) => {
  if (!s) return "—";
  const d = new Date(s.replace(/(\.\d{3})\d+/, "$1"));
  return Number.isNaN(d.getTime()) ? s : d.toLocaleString();
};
const list = (v?: string[] | null) => (v?.length ? v.join(" ") : "");

const summary = computed(() => {
  const d = data.value;
  if (!d) return [];
  const c = d.Config ?? {};
  return [
    { label: "ID", value: d.Id, mono: true },
    { label: "Etiquetas", value: d.RepoTags?.join(", ") || "<none>", mono: true },
    { label: "Creada", value: date(d.Created) },
    { label: "Tamaño", value: d.Size != null ? bytes(d.Size) : "—" },
    { label: "Plataforma", value: [d.Os, d.Architecture].filter(Boolean).join("/") || "—" },
    { label: "Comando", value: [list(c.Entrypoint), list(c.Cmd)].filter(Boolean).join(" ") || "—", mono: true },
    { label: "Directorio de trabajo", value: c.WorkingDir || "—", mono: true },
    { label: "Usuario", value: c.User || "—", mono: true },
    { label: "Puertos expuestos", value: Object.keys(c.ExposedPorts ?? {}).join(", ") || "—", mono: true },
  ];
});
const env = computed(() => data.value?.Config?.Env ?? []);
const labels = computed(() => Object.entries(data.value?.Config?.Labels ?? {}));

async function load() {
  loading.value = true;
  try {
    data.value = (await inspectImage(id.value)) as unknown as ImageInspect;
    error.value = "";
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    loading.value = false;
  }
}

// Containerfile reconstruido: se pide al abrir su pestaña.
const cf = reactive({ text: "", loading: false, error: "", for: "" });
watch(
  [tab, id],
  async ([t, i]) => {
    if (t !== "containerfile" || cf.for === i || cf.loading) return;
    cf.loading = true;
    cf.error = "";
    try {
      cf.text = await imageContainerfile(i);
      cf.for = i;
    } catch (e) {
      cf.text = "";
      cf.error = errorMessage(e);
    } finally {
      cf.loading = false;
    }
  },
  { immediate: true },
);

watch(id, load, { immediate: true });
</script>

<template>
  <div class="flex h-full flex-col">
    <header class="flex items-center gap-3 border-b px-4 py-2">
      <Button as-child variant="ghost" size="icon-sm" aria-label="Volver a imágenes">
        <RouterLink to="/images"><ArrowLeft /></RouterLink>
      </Button>
      <div class="min-w-0 flex-1">
        <h2 class="my-0 truncate">{{ title }}</h2>
        <p class="truncate font-mono text-xs text-muted-foreground">{{ id.replace(/^sha256:/, "").slice(0, 12) }}</p>
      </div>
      <Badge v-if="data?.Size != null" variant="secondary">{{ bytes(data.Size) }}</Badge>
      <Button as-child variant="outline" size="sm" title="Crear y arrancar un contenedor de esta imagen">
        <RouterLink :to="{ name: 'run', query: { image: data?.RepoTags?.[0] ?? id } }"><Play /> Ejecutar</RouterLink>
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Actualizar" :disabled="loading" @click="load">
        <RefreshCw :class="{ 'animate-spin': loading }" />
      </Button>
    </header>

    <p v-if="error" class="px-4 py-2 text-sm text-destructive">{{ error }}</p>

    <Tabs v-if="data" v-model="tab" class="min-h-0 flex-1 gap-0">
      <TabsList class="mx-4 mt-3">
        <TabsTrigger value="summary">Resumen</TabsTrigger>
        <TabsTrigger value="containerfile">Containerfile</TabsTrigger>
        <TabsTrigger value="inspect">Inspect</TabsTrigger>
      </TabsList>

      <TabsContent value="summary" class="min-h-0 overflow-auto p-4">
        <dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
          <template v-for="row in summary" :key="row.label">
            <dt class="text-muted-foreground">{{ row.label }}</dt>
            <dd class="break-all" :class="{ 'font-mono text-xs leading-5': row.mono }">{{ row.value }}</dd>
          </template>
          <dt class="text-muted-foreground">Variables</dt>
          <dd class="font-mono text-xs leading-5 break-all">
            <div v-for="e in env" :key="e">{{ e }}</div>
            <span v-if="!env.length">—</span>
          </dd>
          <dt class="text-muted-foreground">Etiquetas OCI</dt>
          <dd class="font-mono text-xs leading-5 break-all">
            <div v-for="[k, v] in labels" :key="k">{{ k }}=<span class="text-muted-foreground">{{ v }}</span></div>
            <span v-if="!labels.length">—</span>
          </dd>
        </dl>
      </TabsContent>

      <TabsContent value="containerfile" class="min-h-0 p-4 pt-3">
        <CodePanel
          :value="cf.text"
          language="containerfile"
          label="Containerfile"
          :command="{ kind: { kind: 'image_history' }, target: id }"
          :loading="cf.loading"
          :error="cf.error"
        >
          <template #actions>
            <span class="ml-2 text-xs text-muted-foreground">Reconstruido desde el historial de capas; aproximado</span>
          </template>
        </CodePanel>
      </TabsContent>

      <TabsContent value="inspect" class="min-h-0 p-4 pt-3">
        <CodePanel :value="json" language="json" label="JSON" :command="{ kind: { kind: 'image_inspect' }, target: id }" />
      </TabsContent>
    </Tabs>
  </div>
</template>
