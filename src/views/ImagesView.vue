<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { RouterLink } from "vue-router";
import { toast } from "vue-sonner";
import { Eraser, Info, Play, RotateCw, Trash2, TriangleAlert } from "@lucide/vue";
import { errorMessage, listImages, pruneImages, removeImage } from "@/api/podman";
import type { ImageSummary, PreviewKind } from "@/types/podman";
import { bytes } from "@/lib/format";
import CommandPreview from "@/components/CommandPreview.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";

const images = ref<ImageSummary[]>([]);
const error = ref("");
const loading = ref(false);
/** ID de la imagen que se está eliminando, o "prune" durante la limpieza. */
const busy = ref("");

const tagsOf = (i: ImageSummary) => i.RepoTags?.filter((t) => t && t !== "<none>:<none>") ?? [];
const shortId = (id: string) => id.replace(/^sha256:/, "").slice(0, 12);
const nameOf = (i: ImageSummary) => tagsOf(i)[0] ?? shortId(i.Id);
const created = (i: ImageSummary) => new Date(i.Created * 1000).toLocaleString();
const usage = (n: number) => (n === 1 ? "1 contenedor" : `${n} contenedores`);

async function refresh() {
  loading.value = true;
  try {
    images.value = await listImages();
    error.value = "";
  } catch (e) {
    error.value = errorMessage(e);
  } finally {
    loading.value = false;
  }
}
onMounted(refresh);

// --- Eliminar una imagen ---
// El diálogo usa su propio `deleteOpen`: AlertDialogAction cierra el diálogo antes de que corra
// su @click, así que `toDelete` no puede limpiarse al cerrar o confirmDelete lo vería vacío.
const toDelete = ref<ImageSummary | null>(null);
const deleteOpen = ref(false);
const force = ref(false);
const rmKind = computed<PreviewKind>(() => ({ kind: "image_rm", force: force.value }));

function askDelete(i: ImageSummary) {
  force.value = false;
  toDelete.value = i;
  deleteOpen.value = true;
}

async function confirmDelete() {
  const img = toDelete.value;
  const withForce = force.value;
  deleteOpen.value = false;
  if (!img) return;
  busy.value = img.Id;
  try {
    await removeImage(img.Id, withForce);
    toast.success(`Imagen ${nameOf(img)} eliminada`);
  } catch (e) {
    const msg = errorMessage(e);
    const inUse = /in use|used by/i.test(msg) && !withForce;
    toast.error(`No se pudo eliminar ${nameOf(img)}`, {
      description: inUse ? `La usa algún contenedor: elimínalo antes o marca "Forzar". (${msg})` : msg,
    });
  } finally {
    busy.value = "";
    await refresh();
  }
}

// --- Limpiar imágenes (podman image prune) ---
const pruneOpen = ref(false);
const pruneAll = ref(false);
const pruneKind = computed<PreviewKind>(() => ({ kind: "image_prune", all: pruneAll.value }));
/** Estimación a partir de la lista: podman decide al final (capas intermedias, imágenes hijas…). */
const pruneCandidates = computed(() =>
  images.value.filter((i) => !i.Containers && (pruneAll.value || !tagsOf(i).length)),
);
const pruneSize = computed(() => pruneCandidates.value.reduce((n, i) => n + i.Size, 0));

function askPrune() {
  pruneAll.value = false;
  pruneOpen.value = true;
}

async function confirmPrune() {
  const all = pruneAll.value;
  pruneOpen.value = false;
  busy.value = "prune";
  try {
    const removed = await pruneImages(all);
    if (removed.length) {
      toast.success(removed.length === 1 ? "Se eliminó 1 imagen" : `Se eliminaron ${removed.length} imágenes`);
    } else {
      toast.info("No había imágenes que limpiar");
    }
  } catch (e) {
    toast.error("No se pudieron limpiar las imágenes", { description: errorMessage(e) });
  } finally {
    busy.value = "";
    await refresh();
  }
}
</script>

<template>
  <div class="flex h-full flex-col">
    <div class="flex items-center gap-2 px-4">
      <h2 class="flex-1">Imágenes</h2>
      <Button variant="outline" size="sm" :disabled="busy === 'prune'" title="Eliminar imágenes sin usar (podman image prune)" @click="askPrune">
        <Eraser /> Limpiar
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Actualizar" title="Actualizar" :disabled="loading" @click="refresh">
        <RotateCw :class="loading ? 'animate-spin' : ''" />
      </Button>
    </div>
    <p v-if="error" class="px-4 pb-2 text-sm text-destructive">{{ error }}</p>

    <div class="min-h-0 flex-1 overflow-auto px-4">
      <Table>
        <TableHeader>
          <TableRow>
            <TableHead>Etiquetas</TableHead>
            <TableHead>ID</TableHead>
            <TableHead>Tamaño</TableHead>
            <TableHead>Uso</TableHead>
            <TableHead>Creada</TableHead>
            <TableHead class="w-px" />
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="i in images" :key="i.Id" :class="busy === i.Id ? 'opacity-50' : ''">
            <TableCell class="font-medium">
              <template v-if="tagsOf(i).length">
                <div v-for="t in tagsOf(i)" :key="t" class="max-w-96 truncate" :title="t">{{ t }}</div>
              </template>
              <span v-else class="text-muted-foreground italic">&lt;sin etiqueta&gt;</span>
            </TableCell>
            <TableCell class="font-mono text-xs">{{ shortId(i.Id) }}</TableCell>
            <TableCell class="tabular-nums">{{ bytes(i.Size) }}</TableCell>
            <TableCell>
              <Badge v-if="i.Containers" variant="secondary">{{ usage(i.Containers) }}</Badge>
              <span v-else class="text-muted-foreground">—</span>
            </TableCell>
            <TableCell class="text-muted-foreground">{{ created(i) }}</TableCell>
            <TableCell class="text-right">
              <div class="inline-flex items-center gap-1">
                <Button as-child variant="ghost" size="icon-sm" :title="`Ejecutar un contenedor de ${nameOf(i)}`">
                  <RouterLink :to="{ name: 'run', query: { image: tagsOf(i)[0] ?? i.Id } }" :aria-label="`Ejecutar un contenedor de ${nameOf(i)}`">
                    <Play />
                  </RouterLink>
                </Button>
                <Button as-child variant="ghost" size="icon-sm" :title="`Ver resumen de ${nameOf(i)}`">
                  <RouterLink :to="{ name: 'image', params: { id: i.Id } }" :aria-label="`Ver resumen de ${nameOf(i)}`">
                    <Info />
                  </RouterLink>
                </Button>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  class="text-destructive hover:bg-destructive/10 hover:text-destructive"
                  :title="`Eliminar ${nameOf(i)}`"
                  :aria-label="`Eliminar ${nameOf(i)}`"
                  :disabled="!!busy"
                  @click="askDelete(i)"
                >
                  <Trash2 />
                </Button>
              </div>
            </TableCell>
          </TableRow>
          <TableRow v-if="!images.length && !error">
            <TableCell :colspan="6" class="h-20 text-center text-muted-foreground">No hay imágenes.</TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </div>

    <!-- Eliminar una imagen -->
    <AlertDialog v-model:open="deleteOpen">
      <AlertDialogContent v-if="toDelete">
        <AlertDialogHeader>
          <AlertDialogTitle>¿Eliminar la imagen {{ nameOf(toDelete) }}?</AlertDialogTitle>
          <AlertDialogDescription>
            <template v-if="tagsOf(toDelete).length > 1">
              Se quitarán todas sus etiquetas: {{ tagsOf(toDelete).join(", ") }}.
            </template>
            Esta acción no se puede deshacer; podrás volver a descargarla o construirla.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <p v-if="toDelete.Containers" class="flex gap-2 rounded-md bg-amber-500/10 p-2 text-sm text-amber-700 dark:text-amber-400">
          <TriangleAlert class="mt-0.5 size-4 shrink-0" />
          La usa{{ toDelete.Containers === 1 ? "" : "n" }} {{ usage(toDelete.Containers) }}. Podman no la eliminará salvo que fuerces el borrado.
        </p>
        <label class="flex items-start gap-2 text-sm">
          <Checkbox class="mt-0.5" :model-value="force" @update:model-value="(v) => (force = v === true)" />
          <span>
            Forzar (<code class="text-xs">--force</code>)
            <span class="block text-xs text-muted-foreground">Elimina también los contenedores que la usan.</span>
          </span>
        </label>
        <CommandPreview :kind="rmKind" :target="toDelete.Id" />
        <AlertDialogFooter>
          <AlertDialogCancel>Cancelar</AlertDialogCancel>
          <AlertDialogAction variant="destructive" @click="confirmDelete">
            {{ force ? "Eliminar imagen y contenedores" : "Eliminar" }}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>

    <!-- Limpiar imágenes -->
    <AlertDialog v-model:open="pruneOpen">
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>¿Limpiar imágenes sin usar?</AlertDialogTitle>
          <AlertDialogDescription>
            <template v-if="pruneAll">Se eliminarán todas las imágenes que no usa ningún contenedor, tengan etiqueta o no.</template>
            <template v-else>Se eliminarán las imágenes colgantes: sin etiqueta y sin contenedores que las usen.</template>
            Esta acción no se puede deshacer.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <label class="flex items-start gap-2 text-sm">
          <Checkbox class="mt-0.5" :model-value="pruneAll" @update:model-value="(v) => (pruneAll = v === true)" />
          <span>
            Incluir imágenes con etiqueta (<code class="text-xs">--all</code>)
            <span class="block text-xs text-muted-foreground">Tendrás que volver a descargarlas o construirlas para usarlas.</span>
          </span>
        </label>
        <p class="text-sm text-muted-foreground">
          <template v-if="pruneCandidates.length">
            Según la lista actual, {{ pruneCandidates.length === 1 ? "1 imagen" : `unas ${pruneCandidates.length} imágenes` }} ({{ bytes(pruneSize) }}):
            <span class="text-foreground">{{ pruneCandidates.slice(0, 5).map(nameOf).join(", ") }}<template v-if="pruneCandidates.length > 5">…</template></span>
          </template>
          <template v-else>Según la lista actual, no hay imágenes que limpiar.</template>
        </p>
        <CommandPreview :kind="pruneKind" />
        <AlertDialogFooter>
          <AlertDialogCancel>Cancelar</AlertDialogCancel>
          <AlertDialogAction variant="destructive" @click="confirmPrune">Limpiar</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  </div>
</template>
