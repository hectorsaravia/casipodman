import { createRouter, createWebHashHistory, type RouteRecordRaw } from "vue-router";
import { Box, FileCode, Hammer, HardDrive, Layers, Play, Search } from "@lucide/vue";

// Las vistas principales; App.vue construye la barra lateral a partir de su `meta`.
export const mainRoutes = [
  { path: "/containers", name: "containers", component: () => import("./views/ContainersView.vue"), meta: { label: "Contenedores", icon: Box } },
  { path: "/images", name: "images", component: () => import("./views/ImagesView.vue"), meta: { label: "Imágenes", icon: Layers } },
  { path: "/volumes", name: "volumes", component: () => import("./views/VolumesView.vue"), meta: { label: "Volúmenes", icon: HardDrive } },
  { path: "/search", name: "search", component: () => import("./views/SearchView.vue"), meta: { label: "Buscar", icon: Search } },
  { path: "/run", name: "run", component: () => import("./views/RunView.vue"), meta: { label: "Ejecutar", icon: Play } },
  { path: "/files", name: "files", component: () => import("./views/FileViewerView.vue"), meta: { label: "Archivos", icon: FileCode } },
  { path: "/build", name: "build", component: () => import("./views/BuildView.vue"), meta: { label: "Construir", icon: Hammer } },
] satisfies RouteRecordRaw[];

// Historial con hash: no depende de que el servidor del WebView resuelva rutas.
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/containers" },
    ...mainRoutes,
    // Detalle de contenedor; `tab` es la pestaña activa (summary, stats, logs, yaml, inspect).
    { path: "/containers/:id/:tab?", name: "container", component: () => import("./views/ContainerDetailView.vue") },
    // Detalle de imagen; `tab`: summary, containerfile, inspect.
    { path: "/images/:id/:tab?", name: "image", component: () => import("./views/ImageDetailView.vue") },
  ],
});
