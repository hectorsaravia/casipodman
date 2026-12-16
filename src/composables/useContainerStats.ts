import { onBeforeUnmount, ref, shallowRef, type Ref } from "vue";
import { errorMessage, startStats, stopStats } from "@/api/podman";
import type { StatsEvent, StatsSample } from "@/types/podman";

/** Muestras que se conservan: 150 × 2 s = 5 minutos. */
const MAX_POINTS = 150;

/** Series en columnas, como las consume uPlot (x en segundos). Las tasas son bytes/s. */
export interface StatsSeries {
  t: number[];
  cpu: number[];
  mem: number[];
  netIn: (number | null)[];
  netOut: (number | null)[];
  blockIn: (number | null)[];
  blockOut: (number | null)[];
}

const empty = (): StatsSeries => ({ t: [], cpu: [], mem: [], netIn: [], netOut: [], blockIn: [], blockOut: [] });

/** Tasa entre dos contadores acumulados; null si no hay anterior o el contador se reinició. */
function rate(prev: StatsSample | null, cur: StatsSample, key: "net_in" | "net_out" | "block_in" | "block_out") {
  if (!prev) return null;
  const dt = (cur.ts - prev.ts) / 1000;
  const dv = cur[key] - prev[key];
  return dt > 0 && dv >= 0 ? dv / dt : null;
}

/**
 * Recoge `podman stats` de un contenedor mientras el componente esté montado.
 * `start()` es idempotente: llamarlo con el flujo activo no hace nada.
 */
export function useContainerStats(id: Ref<string>) {
  const latest = ref<StatsSample | null>(null);
  const series = shallowRef<StatsSeries>(empty());
  const error = ref("");
  const active = ref(false);
  let prev: StatsSample | null = null;
  let current = "";
  // Cada arranque tiene su número; los eventos de un flujo anterior se ignoran.
  let generation = 0;

  function push(s: StatsSample) {
    const d = series.value;
    const next: StatsSeries = {
      t: [...d.t, s.ts / 1000],
      cpu: [...d.cpu, s.cpu],
      mem: [...d.mem, s.mem_usage],
      netIn: [...d.netIn, rate(prev, s, "net_in")],
      netOut: [...d.netOut, rate(prev, s, "net_out")],
      blockIn: [...d.blockIn, rate(prev, s, "block_in")],
      blockOut: [...d.blockOut, rate(prev, s, "block_out")],
    };
    const excess = next.t.length - MAX_POINTS;
    if (excess > 0) {
      for (const k of Object.keys(next) as (keyof StatsSeries)[]) next[k].splice(0, excess);
    }
    series.value = next;
    latest.value = s;
    prev = s;
  }

  function onEvent(e: StatsEvent) {
    if (e.kind === "sample") {
      const { kind: _kind, ...sample } = e;
      push(sample);
    } else if (e.kind === "error") {
      error.value = e.message;
    } else {
      active.value = false;
    }
  }

  async function start() {
    if (active.value && current === id.value) return;
    await stop();
    current = id.value;
    prev = null;
    series.value = empty();
    latest.value = null;
    error.value = "";
    active.value = true;
    const gen = ++generation;
    try {
      await startStats(current, (e) => gen === generation && onEvent(e));
    } catch (e) {
      error.value = errorMessage(e);
      active.value = false;
    }
  }

  async function stop() {
    if (!current) return;
    const old = current;
    current = "";
    generation++;
    active.value = false;
    await stopStats(old).catch(() => {});
  }

  onBeforeUnmount(stop);

  return { latest, series, error, active, start, stop };
}
