<script setup lang="ts">
import { ref, onMounted } from "vue";
import { systemInfo, errorMessage } from "./api/podman";
import ContainersView from "./views/ContainersView.vue";
import ImagesView from "./views/ImagesView.vue";
import VolumesView from "./views/VolumesView.vue";
import SearchView from "./views/SearchView.vue";
import ActionButton from "./components/ActionButton.vue";

const tabs = [
  { id: "containers", label: "Contenedores", view: ContainersView },
  { id: "images", label: "Imágenes", view: ImagesView },
  { id: "volumes", label: "Volúmenes", view: VolumesView },
  { id: "search", label: "Buscar", view: SearchView },
] as const;

const current = ref<(typeof tabs)[number]["id"]>("containers");
const version = ref("");
const problem = ref("");

async function check() {
  try {
    version.value = (await systemInfo()).version;
    problem.value = "";
  } catch (e) {
    problem.value = errorMessage(e);
  }
}
onMounted(check);
</script>

<template>
  <div class="layout">
    <nav>
      <h1>Casipodman</h1>
      <button v-for="t in tabs" :key="t.id" :class="{ active: current === t.id }" @click="current = t.id">
        {{ t.label }}
      </button>
      <small v-if="version">Podman {{ version }}</small>
    </nav>
    <main>
      <div v-if="problem" class="banner">
        <span>{{ problem }}</span>
        <ActionButton label="Reintentar" :kind="{ kind: 'start_machine' }" @run="check" />
      </div>
      <template v-for="t in tabs" :key="t.id">
        <component :is="t.view" v-if="current === t.id" />
      </template>
    </main>
  </div>
</template>

<style>
:root { color-scheme: light dark; font-family: system-ui, sans-serif; font-size: 14px; }
html, body, #app { height: 100%; margin: 0; }
</style>

<style scoped>
.layout { display: flex; height: 100vh; }
nav { width: 180px; padding: 12px; display: flex; flex-direction: column; gap: 4px; border-right: 1px solid #8884; }
nav h1 { font-size: 18px; margin: 0 0 12px; }
nav button { font: inherit; text-align: left; padding: 7px 10px; border: 0; border-radius: 6px; background: transparent; color: inherit; cursor: pointer; }
nav button.active { background: #8883; font-weight: 600; }
nav small { margin-top: auto; color: #888; }
main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
main > :deep(.view) { flex: 1; min-height: 0; }
.banner { display: flex; gap: 12px; align-items: center; padding: 8px 16px; background: #d332; border-bottom: 1px solid #d33; }
.banner span { flex: 1; }
</style>
