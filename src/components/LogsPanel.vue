<script setup lang="ts">
import { Button } from "@/components/ui/button";
import { ref, nextTick, onMounted, onBeforeUnmount } from "vue";
import { startLogs, stopLogs, onLogLine, onLogEnd } from "../api/podman";
import ActionButton from "./ActionButton.vue";
import type { UnlistenFn } from "@tauri-apps/api/event";

// `embedded`: dentro de una pestaña, ocupa toda la altura y no tiene botón de cerrar.
const props = defineProps<{ id: string; name: string; embedded?: boolean }>();
const emit = defineEmits<{ (e: "close"): void }>();

const MAX_LINES = 5000;
const lines = ref<string[]>([]);
const follow = ref(true);
const box = ref<HTMLElement | null>(null);
const error = ref("");
const unlisten: UnlistenFn[] = [];

async function begin() {
  lines.value = [];
  error.value = "";
  try {
    await startLogs(props.id, follow.value);
  } catch (e) {
    error.value = String(e);
  }
}

onMounted(async () => {
  unlisten.push(
    await onLogLine(props.id, (l) => {
      lines.value.push(l);
      if (lines.value.length > MAX_LINES) lines.value.splice(0, lines.value.length - MAX_LINES);
      nextTick(() => {
        if (box.value) box.value.scrollTop = box.value.scrollHeight;
      });
    }),
    await onLogEnd(props.id, () => {}),
  );
  await begin();
});

onBeforeUnmount(() => {
  unlisten.forEach((u) => u());
  stopLogs(props.id);
});
</script>

<template>
  <section class="logs" :class="{ embedded }">
    <header>
      <strong>Logs: {{ name }}</strong>
      <label><input type="checkbox" v-model="follow" @change="begin" /> Seguir</label>
      <ActionButton label="Reiniciar" :kind="{ kind: 'logs', follow }" :target="id" @run="begin" />
      <Button v-if="!embedded" variant="ghost" size="sm" @click="emit('close')">Cerrar</Button>
    </header>
    <p v-if="error" class="err">{{ error }}</p>
    <pre ref="box">{{ lines.join("\n") }}</pre>
  </section>
</template>

<style scoped>
.logs { border-top: 1px solid #8884; display: flex; flex-direction: column; height: 280px; }
.logs.embedded { height: 100%; border-top: 0; }
header { display: flex; gap: 12px; align-items: center; padding: 6px 12px; }
header strong { flex: 1; }
pre { flex: 1; margin: 0; padding: 8px 12px; overflow: auto; background: #0002; font-size: 12px; font-family: ui-monospace, Consolas, monospace; }
.err { color: #d33; padding: 0 12px; }
</style>
