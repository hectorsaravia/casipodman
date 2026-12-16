<script setup lang="ts">
import { computed, ref } from "vue";
import { toast } from "vue-sonner";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { ChevronsDownUp, ChevronsUpDown, Copy, Search } from "@lucide/vue";
import { errorMessage, previewCommand } from "@/api/podman";
import type { PreviewKind } from "@/types/podman";
import type { CodeLanguage } from "@/lib/code-language";
import CodeViewer from "@/components/CodeViewer.vue";
import { Button } from "@/components/ui/button";

// Visor de código con barra de herramientas: buscar, plegar y copiar
// el contenido o el comando de podman que lo produce.
const props = defineProps<{
  value: string;
  language: CodeLanguage;
  /** Nombre de lo que se copia ("JSON", "YAML"…). */
  label: string;
  command?: { kind: PreviewKind; target: string };
  loading?: boolean;
  error?: string;
}>();

const viewer = ref<InstanceType<typeof CodeViewer> | null>(null);
const foldable = computed(() => props.language === "json" || props.language === "yaml");

async function copy(text: string, what: string) {
  try {
    await writeText(text);
    toast.success(`${what} copiado`);
  } catch (e) {
    toast.error("No se pudo copiar", { description: errorMessage(e) });
  }
}

async function copyCommand() {
  if (props.command) copy(await previewCommand(props.command.kind, props.command.target), "Comando");
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col gap-2">
    <div class="flex flex-wrap items-center gap-1">
      <Button variant="outline" size="sm" :disabled="!value" @click="viewer?.search()"><Search /> Buscar</Button>
      <template v-if="foldable">
        <Button variant="outline" size="sm" :disabled="!value" @click="viewer?.foldAll()"><ChevronsDownUp /> Plegar todo</Button>
        <Button variant="outline" size="sm" :disabled="!value" @click="viewer?.unfoldAll()"><ChevronsUpDown /> Desplegar todo</Button>
      </template>
      <slot name="actions" />
      <span class="flex-1" />
      <Button v-if="command" variant="ghost" size="sm" @click="copyCommand"><Copy /> Comando</Button>
      <Button variant="ghost" size="sm" :disabled="!value" @click="copy(value, label)"><Copy /> {{ label }}</Button>
    </div>
    <p v-if="error" class="text-sm text-destructive">{{ error }}</p>
    <div class="relative min-h-0 flex-1 overflow-hidden rounded-md border">
      <CodeViewer ref="viewer" :value="value" :language="language" />
      <div v-if="loading" class="absolute inset-0 grid place-items-center bg-background/60 text-sm text-muted-foreground">
        Cargando…
      </div>
    </div>
  </div>
</template>
