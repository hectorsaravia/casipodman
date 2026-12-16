import { createRouter, createWebHashHistory, type RouteRecordRaw } from "vue-router";
import { Box, HardDrive, Layers, Search } from "@lucide/vue";

// Las vistas principales; App.vue construye la barra lateral a partir de su `meta`.
export const mainRoutes = [
  { path: "/containers", name: "containers", component: () => import("./views/ContainersView.vue"), meta: { label: "Contenedores", icon: Box } },
  { path: "/images", name: "images", component: () => import("./views/ImagesView.vue"), meta: { label: "Imágenes", icon: Layers } },
  { path: "/volumes", name: "volumes", component: () => import("./views/VolumesView.vue"), meta: { label: "Volúmenes", icon: HardDrive } },
  { path: "/search", name: "search", component: () => import("./views/SearchView.vue"), meta: { label: "Buscar", icon: Search } },
] satisfies RouteRecordRaw[];

// Historial con hash: no depende de que el servidor del WebView resuelva rutas.
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/containers" },
    ...mainRoutes,
    // Detalle de contenedor; `tab` es la pestaña activa (summary, logs, inspect).
    { path: "/containers/:id/:tab?", name: "container", component: () => import("./views/ContainerDetailView.vue") },
  ],
});
