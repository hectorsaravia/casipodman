<script setup lang="ts">
import { ref, watchEffect } from "vue";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Check, Copy } from "@lucide/vue";
import { errorMessage, previewCommand } from "@/api/podman";
import type { PreviewKind } from "@/types/podman";
import { Button } from "@/components/ui/button";

/** Comando `podman` equivalente a una acción, con botón para copiarlo (p. ej. dentro de un diálogo). */
const props = defineProps<{ kind: PreviewKind; target?: string }>();

const command = ref("");
const copied = ref(false);

watchEffect(async () => {
  const { kind, target } = props;
  copied.value = false;
  try {
    command.value = await previewCommand(kind, target);
  } catch (e) {
    command.value = errorMessage(e);
  }
});

async function copy() {
  await writeText(command.value);
  copied.value = true;
}
</script>

<template>
  <div class="flex items-center gap-2 rounded-md border bg-muted/50 py-1 pr-1 pl-3">
    <code class="min-w-0 flex-1 font-mono text-xs break-all">{{ command }}</code>
    <Button size="icon-sm" variant="ghost" :aria-label="copied ? 'Copiado' : 'Copiar comando'" :title="copied ? 'Copiado' : 'Copiar comando'" @click="copy">
      <Check v-if="copied" class="text-green-600" />
      <Copy v-else />
    </Button>
  </div>
</template>
