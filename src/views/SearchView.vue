<script setup lang="ts">
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import { RouterLink } from "vue-router";
import { Hammer, Play } from "@lucide/vue";
import { ref } from "vue";
import { searchImages, errorMessage } from "../api/podman";
import type { SearchResult } from "../types/podman";
import ActionButton from "../components/ActionButton.vue";

const term = ref("");
const results = ref<SearchResult[]>([]);
const error = ref("");
const loading = ref(false);
const searched = ref(false);

async function search() {
  const t = term.value.trim();
  if (!t || loading.value) return;
  loading.value = true;
  try {
    results.value = await searchImages(t);
    error.value = "";
  } catch (e) {
    results.value = [];
    error.value = errorMessage(e);
  } finally {
    loading.value = false;
    searched.value = true;
  }
}
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <h2>Buscar imágenes</h2>
      <div class="search">
        <Input v-model="term" class="h-7 w-56" placeholder="p. ej. nginx" aria-label="Término de búsqueda" @keyup.enter="search" />
        <ActionButton
          :label="loading ? 'Buscando…' : 'Buscar'"
          :kind="{ kind: 'search' }"
          :target="term.trim()"
          :disabled="!term.trim() || loading"
          @run="search"
        />
      </div>
    </div>
    <p v-if="error" class="err">{{ error }}</p>
    <table>
      <thead><tr><th>Nombre</th><th>Descripción</th><th>Estrellas</th><th>Oficial</th><th></th></tr></thead>
      <tbody>
        <tr v-for="r in results" :key="r.Name">
          <td>{{ r.Name }}</td>
          <td>{{ r.Description }}</td>
          <td>{{ r.Stars }}</td>
          <td>{{ r.Official ? "Sí" : "" }}</td>
          <td class="text-right whitespace-nowrap">
            <Button as-child variant="outline" size="xs" class="mr-1" title="Ejecutar un contenedor de esta imagen (la descarga si hace falta)">
              <RouterLink :to="{ name: 'run', query: { image: r.Name } }"><Play /> Ejecutar</RouterLink>
            </Button>
            <Button as-child variant="outline" size="xs" title="Construir una imagen a partir de esta">
              <RouterLink :to="{ name: 'build', query: { base: r.Name } }"><Hammer /> Construir</RouterLink>
            </Button>
          </td>
        </tr>
        <tr v-if="searched && !results.length && !error && !loading">
          <td colspan="5" class="empty">Sin resultados.</td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.view { padding: 0 16px; overflow: auto; height: 100%; }
.toolbar { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
.search { display: flex; gap: 8px; align-items: center; }
table { width: 100%; border-collapse: collapse; font-size: 13px; }
th, td { text-align: left; padding: 6px 8px; border-bottom: 1px solid #8883; }
.empty { text-align: center; color: #888; }
.err { color: #d33; }
</style>
