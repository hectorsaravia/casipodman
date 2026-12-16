import { createApp } from "vue";
import App from "./App.vue";
import { router } from "./router";
import "./style.css";

// El tema de shadcn usa la clase `.dark`: la sincronizamos con el modo del sistema.
const dark = window.matchMedia("(prefers-color-scheme: dark)");
const applyTheme = () => document.documentElement.classList.toggle("dark", dark.matches);
applyTheme();
dark.addEventListener("change", applyTheme);

createApp(App).use(router).mount("#app");
