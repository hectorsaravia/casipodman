<script setup lang="ts">
import { ref, onMounted } from "vue";
import { RouterLink, RouterView, useRoute } from "vue-router";
import { Loader2, TriangleAlert } from "@lucide/vue";
import { systemInfo, errorMessage } from "@/api/podman";
import { mainRoutes } from "@/router";
import { useBuild } from "@/composables/useBuild";
import ActionButton from "@/components/ActionButton.vue";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Toaster } from "@/components/ui/sonner";
import "vue-sonner/style.css";

const route = useRoute();
const build = useBuild().status;
// Activo también en subrutas (p. ej. /containers/:id).
const isActive = (path: string) => route.path === path || route.path.startsWith(`${path}/`);

const version = ref("");
const problem = ref("");

async function check() {
  try {
    version.value = (await systemInfo()).version;
    problem.value = "";
  } catch (e) {
    problem.value = errorMessage(e);
  }
}
onMounted(check);
</script>

<template>
  <TooltipProvider :delay-duration="300">
    <div class="flex h-screen">
      <nav class="flex w-48 shrink-0 flex-col gap-1 border-r bg-sidebar p-3 text-sidebar-foreground">
        <h1 class="mb-3 px-2 text-lg font-semibold">Casipodman</h1>
        <RouterLink
          v-for="r in mainRoutes"
          :key="r.name"
          :to="r.path"
          class="flex items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-sidebar-accent hover:text-sidebar-accent-foreground"
          :class="{ 'bg-sidebar-accent font-medium text-sidebar-accent-foreground': isActive(r.path) }"
        >
          <component :is="r.meta.icon" class="size-4" />
          {{ r.meta.label }}
          <Loader2
            v-if="r.name === 'build' && build.phase === 'running'"
            class="ml-auto size-3.5 animate-spin text-muted-foreground"
            aria-label="Construcción en curso"
          />
        </RouterLink>
        <small v-if="version" class="mt-auto px-2 text-xs text-muted-foreground">Podman {{ version }}</small>
      </nav>
      <main class="flex min-w-0 flex-1 flex-col">
        <div v-if="problem" class="flex items-center gap-3 border-b border-destructive/40 bg-destructive/10 px-4 py-2 text-sm">
          <TriangleAlert class="size-4 shrink-0 text-destructive" />
          <span class="flex-1">{{ problem }}</span>
          <ActionButton label="Reintentar" :kind="{ kind: 'start_machine' }" @run="check" />
        </div>
        <RouterView class="min-h-0 flex-1" />
      </main>
    </div>
    <Toaster rich-colors theme="system" position="bottom-right" />
  </TooltipProvider>
</template>
