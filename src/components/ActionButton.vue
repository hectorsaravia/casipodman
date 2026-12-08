<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount } from "vue";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { previewCommand } from "../api/podman";
import type { PreviewKind } from "../types/podman";

const props = defineProps<{
  label: string;
  kind: PreviewKind;
  target?: string;
  disabled?: boolean;
  danger?: boolean;
}>();
const emit = defineEmits<{ (e: "run"): void }>();

const open = ref(false);
const command = ref("");
const copied = ref(false);
const root = ref<HTMLElement | null>(null);

async function toggle() {
  open.value = !open.value;
  copied.value = false;
  if (open.value) command.value = await previewCommand(props.kind, props.target);
}

async function copy() {
  await writeText(command.value);
  copied.value = true;
}

function onDocClick(e: MouseEvent) {
  if (root.value && !root.value.contains(e.target as Node)) open.value = false;
}
onMounted(() => document.addEventListener("click", onDocClick));
onBeforeUnmount(() => document.removeEventListener("click", onDocClick));
</script>

<template>
  <span ref="root" class="action">
    <button class="main" :class="{ danger }" :disabled="disabled" @click="emit('run')">{{ label }}</button>
    <button class="arrow" :class="{ danger }" title="Ver comando equivalente" @click.stop="toggle">▾</button>
    <div v-if="open" class="pop" @click.stop>
      <code>{{ command }}</code>
      <button class="copy" @click="copy">{{ copied ? "¡Copiado!" : "Copiar" }}</button>
    </div>
  </span>
</template>

<style scoped>
.action { position: relative; display: inline-flex; }
button { font: inherit; padding: 3px 9px; border: 1px solid #8884; background: #8881; color: inherit; cursor: pointer; }
.main { border-radius: 5px 0 0 5px; }
.arrow { border-radius: 0 5px 5px 0; border-left: 0; padding: 3px 6px; }
.danger { color: #d33; }
button:disabled { opacity: 0.5; cursor: default; }
.pop {
  position: absolute; top: 100%; right: 0; z-index: 20; margin-top: 4px;
  display: flex; gap: 8px; align-items: center; white-space: nowrap;
  padding: 8px 10px; border: 1px solid #8886; border-radius: 6px; background: Canvas; color: CanvasText;
  box-shadow: 0 4px 14px #0003;
}
code { font-family: ui-monospace, Consolas, monospace; font-size: 12px; }
.copy { border-radius: 5px; }
</style>
