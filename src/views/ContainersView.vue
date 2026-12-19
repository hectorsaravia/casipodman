<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from "vue";
import { RouterLink, useRouter } from "vue-router";
import {
  useVueTable,
  getCoreRowModel,
  getSortedRowModel,
  getFilteredRowModel,
  type ColumnDef,
  type SortingState,
  type Updater,
} from "@tanstack/vue-table";
import { toast } from "vue-sonner";
import { ArrowDown, ArrowUp, ArrowUpDown, Copy, FileJson, Info, MoreHorizontal, Play, RotateCw, ScrollText, Trash2 } from "@lucide/vue";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { listContainers, containerAction, previewCommand, errorMessage } from "@/api/podman";
import type { ContainerAction, ContainerSummary } from "@/types/podman";
import ActionButton from "@/components/ActionButton.vue";
import LogsPanel from "@/components/LogsPanel.vue";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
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

const router = useRouter();
const containers = ref<ContainerSummary[]>([]);
const showAll = ref(true);
const error = ref("");
const busy = ref("");
const logsFor = ref<{ id: string; name: string } | null>(null);
// AlertDialogAction cierra el diálogo antes de que corra su @click: el estado de abierto va
// aparte para que `toDelete` siga disponible en confirmDelete.
const toDelete = ref<ContainerSummary | null>(null);
const deleteOpen = ref(false);
const sorting = ref<SortingState>([{ id: "name", desc: false }]);
const filter = ref("");
let timer: number | undefined;

const nameOf = (c: ContainerSummary) => c.Names?.[0] ?? c.Id.slice(0, 12);
const ports = (c: ContainerSummary) =>
  (c.Ports ?? []).map((p) => `${p.host_port}→${p.container_port}/${p.protocol}`).join(", ");
const created = (c: ContainerSummary) => new Date(c.Created * 1000).toLocaleString();
const stateVariant = (state: string) =>
  state === "running" ? "default" : state === "exited" || state === "stopped" ? "secondary" : "outline";

const actionLabels: Record<ContainerAction, string> = {
  start: "iniciado",
  stop: "detenido",
  restart: "reiniciado",
  rm: "eliminado",
};

const columns: ColumnDef<ContainerSummary>[] = [
  { id: "name", accessorFn: nameOf, header: "Nombre" },
  { id: "image", accessorKey: "Image", header: "Imagen" },
  { id: "state", accessorKey: "State", header: "Estado" },
  { id: "ports", accessorFn: ports, header: "Puertos", enableSorting: false },
  { id: "created", accessorKey: "Created", header: "Creado", enableGlobalFilter: false },
  { id: "actions", header: "", enableSorting: false, enableGlobalFilter: false },
];

const update = <T,>(target: { value: T }) => (u: Updater<T>) => {
  target.value = typeof u === "function" ? (u as (old: T) => T)(target.value) : u;
};

const table = useVueTable({
  get data() {
    return containers.value;
  },
  columns,
  getRowId: (c) => c.Id,
  getCoreRowModel: getCoreRowModel(),
  getSortedRowModel: getSortedRowModel(),
  getFilteredRowModel: getFilteredRowModel(),
  state: {
    get sorting() {
      return sorting.value;
    },
    get globalFilter() {
      return filter.value;
    },
  },
  onSortingChange: update(sorting),
  onGlobalFilterChange: update(filter),
});

// Refrescos en curso (el temporizador no lanza otro si podman va lento o está colgado)
// y número del último, para descartar respuestas que lleguen tarde y fuera de orden.
let inFlight = 0;
let latest = 0;

async function refresh() {
  const mine = ++latest;
  inFlight++;
  try {
    const list = await listContainers(showAll.value);
    if (mine === latest) {
      containers.value = list;
      error.value = "";
    }
  } catch (e) {
    if (mine === latest) error.value = errorMessage(e);
  } finally {
    inFlight--;
  }
}

async function run(c: ContainerSummary, action: ContainerAction) {
  busy.value = c.Id;
  try {
    await containerAction(c.Id, action);
    if (action === "rm" && logsFor.value?.id === c.Id) logsFor.value = null;
    toast.success(`Contenedor ${nameOf(c)} ${actionLabels[action]}`);
  } catch (e) {
    toast.error(`No se pudo completar la acción sobre ${nameOf(c)}`, { description: errorMessage(e) });
  } finally {
    busy.value = "";
    await refresh();
  }
}

async function copyCommand(c: ContainerAction | "logs", id: string) {
  const kind = c === "logs" ? ({ kind: "logs", follow: true } as const) : ({ kind: "container", action: c } as const);
  try {
    await writeText(await previewCommand(kind, id));
    toast.success("Comando copiado");
  } catch (e) {
    toast.error("No se pudo copiar el comando", { description: errorMessage(e) });
  }
}

function askDelete(c: ContainerSummary) {
  toDelete.value = c;
  deleteOpen.value = true;
}

function confirmDelete() {
  const c = toDelete.value;
  deleteOpen.value = false;
  if (c) run(c, "rm");
}

function setShowAll(v: boolean | "indeterminate") {
  showAll.value = v === true;
  refresh();
}

onMounted(() => {
  refresh();
  timer = window.setInterval(() => inFlight || refresh(), 4000);
});
onBeforeUnmount(() => clearInterval(timer));
</script>

<template>
  <div class="flex h-full flex-col">
    <div class="flex items-center gap-4 px-4">
      <h2 class="flex-1">Contenedores</h2>
      <Input v-model="filter" class="h-7 w-56" placeholder="Filtrar…" aria-label="Filtrar contenedores" />
      <label class="flex items-center gap-2 text-sm">
        <Checkbox :model-value="showAll" @update:model-value="setShowAll" />
        Mostrar detenidos
      </label>
      <Button as-child size="sm" title="Crear y arrancar un contenedor (podman run)">
        <RouterLink :to="{ name: 'run' }"><Play /> Ejecutar</RouterLink>
      </Button>
    </div>
    <p v-if="error" class="px-4 pb-2 text-sm text-destructive">{{ error }}</p>

    <div class="min-h-0 flex-1 overflow-auto px-4">
      <Table>
        <TableHeader>
          <TableRow v-for="hg in table.getHeaderGroups()" :key="hg.id">
            <TableHead v-for="header in hg.headers" :key="header.id">
              <Button
                v-if="header.column.getCanSort()"
                variant="ghost"
                size="sm"
                class="-ml-2"
                @click="header.column.toggleSorting(header.column.getIsSorted() === 'asc')"
              >
                {{ header.column.columnDef.header }}
                <ArrowUp v-if="header.column.getIsSorted() === 'asc'" />
                <ArrowDown v-else-if="header.column.getIsSorted() === 'desc'" />
                <ArrowUpDown v-else class="opacity-40" />
              </Button>
              <template v-else>{{ header.column.columnDef.header }}</template>
            </TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow v-for="row in table.getRowModel().rows" :key="row.id">
            <template v-for="cell in row.getVisibleCells()" :key="cell.id">
              <TableCell v-if="cell.column.id === 'name'" class="font-medium">
                <RouterLink :to="{ name: 'container', params: { id: row.original.Id } }" class="hover:underline">
                  {{ nameOf(row.original) }}
                </RouterLink>
              </TableCell>
              <TableCell v-else-if="cell.column.id === 'image'" class="max-w-72 truncate" :title="row.original.Image">
                {{ row.original.Image }}
              </TableCell>
              <TableCell v-else-if="cell.column.id === 'state'">
                <Badge
                  :variant="stateVariant(row.original.State)"
                  :class="row.original.State === 'running' ? 'bg-green-600 text-white dark:bg-green-700' : ''"
                  :title="row.original.Status ?? undefined"
                >
                  {{ row.original.Status ?? row.original.State }}
                </Badge>
              </TableCell>
              <TableCell v-else-if="cell.column.id === 'ports'" class="font-mono text-xs">{{ ports(row.original) }}</TableCell>
              <TableCell v-else-if="cell.column.id === 'created'" class="text-muted-foreground">{{ created(row.original) }}</TableCell>
              <TableCell v-else-if="cell.column.id === 'actions'" class="text-right">
                <div class="inline-flex items-center gap-1">
                  <ActionButton
                    v-if="row.original.State !== 'running'"
                    label="Iniciar"
                    :kind="{ kind: 'container', action: 'start' }"
                    :target="row.original.Id"
                    :disabled="busy === row.original.Id"
                    @run="run(row.original, 'start')"
                  />
                  <ActionButton
                    v-else
                    label="Detener"
                    :kind="{ kind: 'container', action: 'stop' }"
                    :target="row.original.Id"
                    :disabled="busy === row.original.Id"
                    @run="run(row.original, 'stop')"
                  />
                  <DropdownMenu>
                    <DropdownMenuTrigger as-child>
                      <Button variant="ghost" size="icon-sm" aria-label="Más acciones" :disabled="busy === row.original.Id">
                        <MoreHorizontal />
                      </Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end" class="min-w-44">
                      <DropdownMenuItem @select="router.push({ name: 'container', params: { id: row.original.Id } })">
                        <Info /> Ver detalles
                      </DropdownMenuItem>
                      <DropdownMenuItem @select="router.push({ name: 'container', params: { id: row.original.Id, tab: 'inspect' } })">
                        <FileJson /> Inspect
                      </DropdownMenuItem>
                      <DropdownMenuSeparator />
                      <DropdownMenuItem @select="logsFor = { id: row.original.Id, name: nameOf(row.original) }">
                        <ScrollText /> Ver logs
                      </DropdownMenuItem>
                      <DropdownMenuItem @select="run(row.original, 'restart')"><RotateCw /> Reiniciar</DropdownMenuItem>
                      <DropdownMenuSub>
                        <DropdownMenuSubTrigger><Copy /> Copiar comando</DropdownMenuSubTrigger>
                        <DropdownMenuSubContent>
                          <DropdownMenuItem @select="copyCommand('restart', row.original.Id)">Reiniciar</DropdownMenuItem>
                          <DropdownMenuItem @select="copyCommand('logs', row.original.Id)">Logs</DropdownMenuItem>
                          <DropdownMenuItem @select="copyCommand('rm', row.original.Id)">Eliminar</DropdownMenuItem>
                        </DropdownMenuSubContent>
                      </DropdownMenuSub>
                      <DropdownMenuSeparator />
                      <DropdownMenuItem variant="destructive" @select="askDelete(row.original)">
                        <Trash2 /> Eliminar
                      </DropdownMenuItem>
                    </DropdownMenuContent>
                  </DropdownMenu>
                </div>
              </TableCell>
            </template>
          </TableRow>
          <TableRow v-if="!table.getRowModel().rows.length && !error">
            <TableCell :colspan="columns.length" class="h-20 text-center text-muted-foreground">
              {{ filter ? "Ningún contenedor coincide con el filtro." : "No hay contenedores." }}
            </TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </div>

    <LogsPanel v-if="logsFor" :key="logsFor.id" :id="logsFor.id" :name="logsFor.name" @close="logsFor = null" />

    <AlertDialog v-model:open="deleteOpen">
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>¿Eliminar el contenedor {{ toDelete ? nameOf(toDelete) : "" }}?</AlertDialogTitle>
          <AlertDialogDescription>
            Se borrará el contenedor y su sistema de archivos. Los volúmenes con nombre se conservan. Esta acción no se puede deshacer.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancelar</AlertDialogCancel>
          <AlertDialogAction variant="destructive" @click="confirmDelete">Eliminar</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  </div>
</template>
