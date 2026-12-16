#!/usr/bin/env node
// Mantiene una sola fuente de versión: package.json.
//
//   node scripts/version.mjs sync         Copia la versión de package.json a
//                                         src-tauri/Cargo.toml y src-tauri/Cargo.lock.
//   node scripts/version.mjs check <tag>  Falla si el tag (vX.Y.Z), package.json y
//                                         Cargo.toml no coinciden. Lo usa el workflow
//                                         de release antes de compilar.
//
// tauri.conf.json no se toca: su "version" apunta a ../package.json.

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const paths = {
  pkg: join(root, "package.json"),
  cargoToml: join(root, "src-tauri", "Cargo.toml"),
  cargoLock: join(root, "src-tauri", "Cargo.lock"),
};
const CRATE = "casipodman";

// La primera línea `version = "..."` de Cargo.toml está en [package].
const TOML_VERSION = /^(version\s*=\s*")([^"]+)(")/m;
// Acepta \r\n por si el checkout en Windows usa CRLF.
const LOCK_VERSION = new RegExp(`(\\[\\[package\\]\\]\\r?\\nname = "${CRATE}"\\r?\\nversion = ")([^"]+)(")`);

function fail(msg) {
  console.error(`version: ${msg}`);
  process.exit(1);
}

function pkgVersion() {
  const v = JSON.parse(readFileSync(paths.pkg, "utf8")).version;
  if (!v) fail("package.json no tiene campo version");
  return v;
}

function replaceVersion(file, regex, version) {
  const text = readFileSync(file, "utf8");
  const match = text.match(regex);
  if (!match) fail(`no encuentro la versión en ${file}`);
  if (match[2] === version) return false;
  writeFileSync(file, text.replace(regex, `$1${version}$3`));
  return true;
}

function sync() {
  const version = pkgVersion();
  for (const [file, regex] of [
    [paths.cargoToml, TOML_VERSION],
    [paths.cargoLock, LOCK_VERSION],
  ]) {
    const changed = replaceVersion(file, regex, version);
    console.log(`${changed ? "actualizado" : "sin cambios"}: ${file} -> ${version}`);
  }
}

function check(tag) {
  if (!tag) fail("uso: node scripts/version.mjs check <tag>");
  const version = pkgVersion();
  const cargo = readFileSync(paths.cargoToml, "utf8").match(TOML_VERSION)?.[2];
  const errors = [];
  if (tag !== `v${version}`) errors.push(`el tag ${tag} no es v${version} (package.json)`);
  if (cargo !== version) errors.push(`Cargo.toml tiene ${cargo}, package.json tiene ${version}`);
  if (errors.length) fail(errors.join("; ") + ". Usa `npm version <x.y.z>` para subir la versión.");
  console.log(`ok: ${tag} = package.json = Cargo.toml`);
}

const [cmd, arg] = process.argv.slice(2);
if (cmd === "sync") sync();
else if (cmd === "check") check(arg);
else fail("uso: node scripts/version.mjs sync | check <tag>");
