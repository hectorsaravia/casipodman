<script setup lang="ts">
import { Button } from "@/components/ui/button";
import { ref, onMounted } from "vue";
import { listVolumes, errorMessage } from "../api/podman";
import type { VolumeSummary } from "../types/podman";

const volumes = ref<VolumeSummary[]>([]);
const error = ref("");

async function refresh() {
  try {
    volumes.value = await listVolumes();
    error.value = "";
  } catch (e) {
    error.value = errorMessage(e);
  }
}
onMounted(refresh);
</script>

<template>
  <div class="view">
    <div class="toolbar"><h2>Volúmenes</h2><Button variant="outline" size="sm" @click="refresh">Actualizar</Button></div>
    <p v-if="error" class="err">{{ error }}</p>
    <table>
      <thead><tr><th>Nombre</th><th>Driver</th><th>Ruta</th><th>Creado</th></tr></thead>
      <tbody>
        <tr v-for="v in volumes" :key="v.Name">
          <td>{{ v.Name }}</td><td>{{ v.Driver }}</td><td>{{ v.Mountpoint }}</td><td>{{ v.CreatedAt }}</td>
        </tr>
        <tr v-if="!volumes.length && !error"><td colspan="4" class="empty">No hay volúmenes.</td></tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.view { padding: 0 16px; overflow: auto; height: 100%; }
.toolbar { display: flex; justify-content: space-between; align-items: center; }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { text-align: left; padding: 6px 8px; border-bottom: 1px solid #8883; }
.empty { text-align: center; color: #888; }
.err { color: #d33; }
</style>
