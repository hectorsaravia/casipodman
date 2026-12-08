<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from "vue";
import { listContainers, containerAction, errorMessage } from "../api/podman";
import type { ContainerAction, ContainerSummary } from "../types/podman";
import ActionButton from "../components/ActionButton.vue";
import LogsPanel from "../components/LogsPanel.vue";

const containers = ref<ContainerSummary[]>([]);
const showAll = ref(true);
const error = ref("");
const busy = ref("");
const logsFor = ref<{ id: string; name: string } | null>(null);
let timer: number | undefined;

const nameOf = (c: ContainerSummary) => c.Names?.[0] ?? c.Id.slice(0, 12);
const ports = (c: ContainerSummary) =>
  (c.Ports ?? []).map((p) => `${p.host_port}→${p.container_port}/${p.protocol}`).join(", ");
const created = (c: ContainerSummary) => new Date(c.Created * 1000).toLocaleString();

async function refresh() {
  try {
    containers.value = await listContainers(showAll.value);
    error.value = "";
  } catch (e) {
    error.value = errorMessage(e);
  }
}

async function run(c: ContainerSummary, action: ContainerAction) {
  if (action === "rm" && !confirm(`¿Eliminar el contenedor ${nameOf(c)}?`)) return;
  busy.value = c.Id;
  try {
    await containerAction(c.Id, action);
    if (action === "rm" && logsFor.value?.id === c.Id) logsFor.value = null;
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    busy.value = "";
    await refresh();
  }
}

onMounted(() => {
  refresh();
  timer = window.setInterval(refresh, 4000);
});
onBeforeUnmount(() => clearInterval(timer));
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <h2>Contenedores</h2>
      <label><input type="checkbox" v-model="showAll" @change="refresh" /> Mostrar detenidos</label>
    </div>
    <p v-if="error" class="err">{{ error }}</p>
    <div class="scroll">
      <table>
        <thead>
          <tr><th>Nombre</th><th>Imagen</th><th>Estado</th><th>Puertos</th><th>Creado</th><th>Acciones</th></tr>
        </thead>
        <tbody>
          <tr v-for="c in containers" :key="c.Id">
            <td>{{ nameOf(c) }}</td>
            <td>{{ c.Image }}</td>
            <td><span class="state" :class="c.State">{{ c.Status ?? c.State }}</span></td>
            <td>{{ ports(c) }}</td>
            <td>{{ created(c) }}</td>
            <td class="actions">
              <ActionButton v-if="c.State !== 'running'" label="Iniciar" :kind="{ kind: 'container', action: 'start' }" :target="c.Id" :disabled="busy === c.Id" @run="run(c, 'start')" />
              <ActionButton v-else label="Detener" :kind="{ kind: 'container', action: 'stop' }" :target="c.Id" :disabled="busy === c.Id" @run="run(c, 'stop')" />
              <ActionButton label="Reiniciar" :kind="{ kind: 'container', action: 'restart' }" :target="c.Id" :disabled="busy === c.Id" @run="run(c, 'restart')" />
              <ActionButton label="Eliminar" danger :kind="{ kind: 'container', action: 'rm' }" :target="c.Id" :disabled="busy === c.Id" @run="run(c, 'rm')" />
              <button class="plain" @click="logsFor = { id: c.Id, name: nameOf(c) }">Logs</button>
            </td>
          </tr>
          <tr v-if="!containers.length && !error"><td colspan="6" class="empty">No hay contenedores.</td></tr>
        </tbody>
      </table>
    </div>
    <LogsPanel v-if="logsFor" :key="logsFor.id" :id="logsFor.id" :name="logsFor.name" @close="logsFor = null" />
  </div>
</template>

<style scoped>
.view { display: flex; flex-direction: column; height: 100%; }
.toolbar { display: flex; align-items: center; gap: 16px; padding: 0 16px; }
.toolbar h2 { flex: 1; }
.scroll { flex: 1; overflow: auto; padding: 0 16px; }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { text-align: left; padding: 6px 8px; border-bottom: 1px solid #8883; }
.actions { display: flex; gap: 6px; flex-wrap: wrap; }
.state.running { color: #2a9d4b; }
.state.exited, .state.stopped { color: #888; }
.empty { text-align: center; color: #888; }
.err { color: #d33; padding: 0 16px; }
.plain { font: inherit; padding: 3px 9px; border: 1px solid #8884; background: #8881; color: inherit; border-radius: 5px; cursor: pointer; }
</style>
