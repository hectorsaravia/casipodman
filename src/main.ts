import { createApp } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.vue";
import { router } from "./router";
import "./style.css";

// El tema de shadcn usa la clase `.dark`: la sincronizamos con el modo del sistema.
const dark = window.matchMedia("(prefers-color-scheme: dark)");
const applyTheme = () => document.documentElement.classList.toggle("dark", dark.matches);
applyTheme();
dark.addEventListener("change", applyTheme);

createApp(App).use(router).mount("#app");

// La ventana arranca oculta (`visible: false` en tauri.conf.json) para no enseñar el fondo blanco
// del WebView antes de que cargue el tema: se muestra cuando la primera vista está montada.
// Si algo falla antes, `lib.rs` la muestra igualmente pasados unos segundos.
router.isReady().finally(() => {
  try {
    getCurrentWindow().show().catch(() => {});
  } catch {
    // Fuera de Tauri (p. ej. `vite` en un navegador) no hay ventana que mostrar.
  }
});
