/** Lenguajes del visor de código. "containerfile" cubre también Dockerfile. */
export type CodeLanguage = "json" | "yaml" | "containerfile" | "text";

/** Lenguaje según el nombre (o ruta) del archivo. */
export function languageFor(path: string): CodeLanguage {
  const name = path.split(/[\\/]/).pop()?.toLowerCase() ?? "";
  if (/\.ya?ml$/.test(name)) return "yaml";
  if (name.endsWith(".json")) return "json";
  // Containerfile, Dockerfile, Containerfile.dev, app.dockerfile…
  if (/^(containerfile|dockerfile)(\..+)?$/.test(name) || /\.(containerfile|dockerfile)$/.test(name)) {
    return "containerfile";
  }
  return "text";
}
