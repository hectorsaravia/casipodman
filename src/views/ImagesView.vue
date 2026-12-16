<script setup lang="ts">
import { Button } from "@/components/ui/button";
import { ref, onMounted } from "vue";
import { RouterLink } from "vue-router";
import { listImages, errorMessage } from "../api/podman";
import type { ImageSummary } from "../types/podman";

const images = ref<ImageSummary[]>([]);
const error = ref("");

const mb = (n: number) => `${(n / 1024 / 1024).toFixed(1)} MB`;

async function refresh() {
  try {
    images.value = await listImages();
    error.value = "";
  } catch (e) {
    error.value = errorMessage(e);
  }
}
onMounted(refresh);
</script>

<template>
  <div class="view">
    <div class="toolbar"><h2>Imágenes</h2><Button variant="outline" size="sm" @click="refresh">Actualizar</Button></div>
    <p v-if="error" class="err">{{ error }}</p>
    <table>
      <thead><tr><th>Etiquetas</th><th>ID</th><th>Tamaño</th><th>Creada</th></tr></thead>
      <tbody>
        <tr v-for="i in images" :key="i.Id">
          <td>
            <RouterLink :to="{ name: 'image', params: { id: i.Id } }" class="font-medium hover:underline">
              {{ i.RepoTags?.join(", ") || "<none>" }}
            </RouterLink>
          </td>
          <td>{{ i.Id.slice(0, 12) }}</td>
          <td>{{ mb(i.Size) }}</td>
          <td>{{ new Date(i.Created * 1000).toLocaleString() }}</td>
        </tr>
        <tr v-if="!images.length && !error"><td colspan="4" class="empty">No hay imágenes.</td></tr>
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
