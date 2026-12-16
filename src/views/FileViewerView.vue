<script setup lang="ts">
import { ref } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { FileCode, FolderOpen, Hammer, RefreshCw, X } from "@lucide/vue";
import { RouterLink } from "vue-router";
import { errorMessage, readTextFile } from "@/api/podman";
import { languageFor, type CodeLanguage } from "@/lib/code-language";
import CodePanel from "@/components/CodePanel.vue";
import { Button } from "@/components/ui/button";

const RECENT_KEY = "casipodman.recentFiles";
const MAX_RECENT = 8;

const languages: { id: CodeLanguage; label: string }[] = [
  { id: "yaml", label: "YAML" },
  { id: "containerfile", label: "Containerfile" },
  { id: "json", label: "JSON" },
  { id: "text", label: "Texto" },
];

const path = ref("");
const text = ref("");
const language = ref<CodeLanguage>("text");
const error = ref("");
const loading = ref(false);
const recent = ref<string[]>(loadRecent());

function loadRecent(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((p) => typeof p === "string") : [];
  } catch {
    return [];
  }
}

function remember(p: string) {
  recent.value = [p, ...recent.value.filter((r) => r !== p)].slice(0, MAX_RECENT);
  localStorage.setItem(RECENT_KEY, JSON.stringify(recent.value));
}

function forget(p: string) {
  recent.value = recent.value.filter((r) => r !== p);
  localStorage.setItem(RECENT_KEY, JSON.stringify(recent.value));
}

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;

async function load(p: string) {
  loading.value = true;
  error.value = "";
  try {
    text.value = await readTextFile(p);
    path.value = p;
    language.value = languageFor(p);
    remember(p);
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    loading.value = false;
  }
}

function close() {
  path.value = "";
  text.value = "";
  error.value = "";
}

async function pick() {
  const selected = await open({
    multiple: false,
    directory: false,
    title: "Abrir archivo",
    // Containerfile y Dockerfile no tienen extensión: el primer filtro muestra todo.
    filters: [
      { name: "Todos los archivos", extensions: ["*"] },
      { name: "YAML", extensions: ["yaml", "yml"] },
      { name: "Containerfile / Dockerfile", extensions: ["containerfile", "dockerfile"] },
    ],
  });
  if (typeof selected === "string") await load(selected);
}
</script>

<template>
  <div class="flex h-full flex-col">
    <header class="flex items-center gap-3 border-b px-4 py-2">
      <div class="min-w-0 flex-1">
        <h2 class="my-0 truncate">{{ path ? fileName(path) : "Archivos" }}</h2>
        <p class="truncate text-xs text-muted-foreground">
          {{ path || "Visor de YAML, Containerfile y Dockerfile locales" }}
        </p>
      </div>
      <Button v-if="path" variant="ghost" size="icon-sm" aria-label="Recargar" :disabled="loading" @click="load(path)">
        <RefreshCw :class="{ 'animate-spin': loading }" />
      </Button>
      <Button size="sm" @click="pick"><FolderOpen /> Abrir archivo</Button>
      <Button v-if="path" variant="ghost" size="icon-sm" aria-label="Cerrar archivo" @click="close"><X /></Button>
    </header>

    <p v-if="error" class="px-4 pt-3 text-sm text-destructive">{{ error }}</p>

    <div v-if="path" class="min-h-0 flex-1 p-4 pt-3">
      <CodePanel :value="text" :language="language" label="Contenido" :loading="loading">
        <template #actions>
          <div class="ml-2 inline-flex rounded-md border p-0.5" role="radiogroup" aria-label="Lenguaje">
            <Button
              v-for="l in languages"
              :key="l.id"
              size="xs"
              :variant="language === l.id ? 'secondary' : 'ghost'"
              role="radio"
              :aria-checked="language === l.id"
              @click="language = l.id"
            >
              {{ l.label }}
            </Button>
          </div>
          <Button v-if="language === 'containerfile'" as-child size="sm" class="ml-2">
            <RouterLink :to="{ name: 'build', query: { file: path } }" title="Construir con la carpeta del archivo como contexto">
              <Hammer /> Construir
            </RouterLink>
          </Button>
        </template>
      </CodePanel>
    </div>

    <div v-else class="flex-1 overflow-auto p-4">
      <div class="rounded-lg border border-dashed p-8 text-center">
        <FileCode class="mx-auto mb-2 size-8 text-muted-foreground" />
        <p class="text-sm text-muted-foreground">Abre un archivo .yaml, Containerfile o Dockerfile para verlo con resaltado.</p>
        <Button class="mt-4" size="sm" @click="pick"><FolderOpen /> Abrir archivo</Button>
      </div>

      <section v-if="recent.length" class="mt-6">
        <h3 class="mb-2 text-sm font-medium">Recientes</h3>
        <ul class="divide-y rounded-lg border">
          <li v-for="r in recent" :key="r" class="flex items-center gap-2 px-3 py-2">
            <button class="min-w-0 flex-1 text-left" @click="load(r)">
              <div class="truncate text-sm font-medium">{{ fileName(r) }}</div>
              <div class="truncate text-xs text-muted-foreground">{{ r }}</div>
            </button>
            <Button variant="ghost" size="icon-xs" :aria-label="`Quitar ${fileName(r)} de recientes`" @click="forget(r)">
              <X />
            </Button>
          </li>
        </ul>
      </section>
    </div>
  </div>
</template>
