<script setup lang="ts">
import { ref } from "vue";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { Check, ChevronDown, Copy } from "@lucide/vue";
import { previewCommand } from "@/api/podman";
import type { PreviewKind } from "@/types/podman";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";

const props = defineProps<{
  label: string;
  kind: PreviewKind;
  target?: string;
  disabled?: boolean;
  danger?: boolean;
}>();
const emit = defineEmits<{ (e: "run"): void }>();

const command = ref("");
const copied = ref(false);

async function onOpen(open: boolean) {
  copied.value = false;
  if (open) command.value = await previewCommand(props.kind, props.target);
}

async function copy() {
  await writeText(command.value);
  copied.value = true;
}
</script>

<template>
  <span class="inline-flex">
    <Button
      size="sm"
      :variant="danger ? 'destructive' : 'outline'"
      class="rounded-r-none"
      :disabled="disabled"
      @click="emit('run')"
    >
      {{ label }}
    </Button>
    <Popover @update:open="onOpen">
      <PopoverTrigger as-child>
        <Button
          size="icon-sm"
          :variant="danger ? 'destructive' : 'outline'"
          class="rounded-l-none border-l-0"
          title="Ver comando equivalente"
          aria-label="Ver comando equivalente"
        >
          <ChevronDown />
        </Button>
      </PopoverTrigger>
      <PopoverContent align="end" class="flex w-auto max-w-[min(90vw,40rem)] flex-row items-center gap-2 p-2">
        <code class="font-mono text-xs break-all">{{ command }}</code>
        <Button size="icon-sm" variant="ghost" :aria-label="copied ? 'Copiado' : 'Copiar'" @click="copy">
          <Check v-if="copied" class="text-green-600" />
          <Copy v-else />
        </Button>
      </PopoverContent>
    </Popover>
  </span>
</template>
