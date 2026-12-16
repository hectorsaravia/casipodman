const UNITS = ["B", "KB", "MB", "GB", "TB"];

/** Bytes en unidades decimales (como `podman stats`): 1.2 MB. */
export function bytes(v: number): string {
  let i = 0;
  let n = Math.abs(v);
  while (n >= 1000 && i < UNITS.length - 1) {
    n /= 1000;
    i++;
  }
  const digits = i === 0 || n >= 100 ? 0 : 1;
  return `${(Math.sign(v) * n).toFixed(digits)} ${UNITS[i]}`;
}

export const bytesPerSec = (v: number) => `${bytes(v)}/s`;

export const percent = (v: number) => `${v < 10 ? v.toFixed(1) : v.toFixed(0)} %`;
