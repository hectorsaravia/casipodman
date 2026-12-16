<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";

export interface ChartSeries {
  label: string;
  values: (number | null)[];
  /** Variable CSS con el color (p. ej. `--series-1`). */
  color: string;
}

const props = defineProps<{
  title: string;
  t: number[];
  series: ChartSeries[];
  format: (v: number) => string;
  /** Mínimo del eje Y fijo (p. ej. 0 para CPU). */
  yMax?: number;
}>();

const host = ref<HTMLElement | null>(null);
const hoverIdx = ref<number | null>(null);
let chart: uPlot | null = null;
let resize: ResizeObserver | null = null;
const dark = window.matchMedia("(prefers-color-scheme: dark)");
const timeFmt = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit" });

// Lectura sobre la gráfica: el punto bajo el cursor o, si no, el último.
const readout = computed(() => {
  const i = hoverIdx.value ?? props.t.length - 1;
  return props.series.map((s) => {
    const v = i >= 0 ? s.values[i] : null;
    return { label: s.label, color: s.color, value: v == null ? "—" : props.format(v) };
  });
});
const readoutTime = computed(() => {
  const i = hoverIdx.value;
  return i == null || props.t[i] == null ? "" : timeFmt.format(new Date(props.t[i] * 1000));
});

const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

function data(): uPlot.AlignedData {
  return [props.t, ...props.series.map((s) => s.values)];
}

function create() {
  chart?.destroy();
  if (!host.value) return;
  const axis = { stroke: css("--muted-foreground"), grid: { stroke: css("--border"), width: 1 }, ticks: { show: false } };
  chart = new uPlot(
    {
      width: host.value.clientWidth || 300,
      height: 150,
      legend: { show: false },
      cursor: { y: false, points: { size: 8 } },
      scales: { x: { time: true }, y: { range: (_u, _min, max) => [0, Math.max(props.yMax ?? 0, max || 1) * 1.1] } },
      axes: [
        // Hora local (HH:MM:SS) en lugar del formato por defecto de uPlot.
        { ...axis, space: 80, values: (_u, vals) => vals.map((v) => timeFmt.format(new Date(v * 1000))) },
        { ...axis, size: 64, values: (_u, vals) => vals.map((v) => props.format(v)) },
      ],
      series: [
        {},
        ...props.series.map((s) => ({ label: s.label, stroke: css(s.color), width: 2, points: { show: false }, spanGaps: false })),
      ],
      hooks: { setCursor: [(u: uPlot) => (hoverIdx.value = u.cursor.idx ?? null)] },
    },
    data(),
    host.value,
  );
}

onMounted(() => {
  create();
  resize = new ResizeObserver(() => host.value && chart?.setSize({ width: host.value.clientWidth, height: 150 }));
  if (host.value) resize.observe(host.value);
  // Los colores del canvas son valores fijos: al cambiar el tema se vuelve a crear.
  dark.addEventListener("change", onTheme);
});
function onTheme() {
  requestAnimationFrame(create);
}
onBeforeUnmount(() => {
  resize?.disconnect();
  dark.removeEventListener("change", onTheme);
  chart?.destroy();
});

watch(
  () => [props.t, props.series.map((s) => s.values)],
  () => chart?.setData(data()),
);
</script>

<template>
  <section class="min-w-0 rounded-lg border p-3" @mouseleave="hoverIdx = null">
    <header class="mb-1 flex flex-wrap items-baseline gap-x-4 gap-y-1 text-sm">
      <h3 class="font-medium">{{ title }}</h3>
      <span v-for="r in readout" :key="r.label" class="flex items-center gap-1.5 text-xs text-muted-foreground">
        <span class="inline-block h-0.5 w-3 rounded-full" :style="{ background: `var(${r.color})` }" />
        {{ r.label }}
        <span class="font-mono text-foreground tabular-nums">{{ r.value }}</span>
      </span>
      <span class="ml-auto text-xs text-muted-foreground tabular-nums">{{ readoutTime }}</span>
    </header>
    <div ref="host" class="w-full overflow-hidden" />
  </section>
</template>
