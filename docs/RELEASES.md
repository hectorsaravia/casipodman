# Publicar una versión

Las releases se generan solas en GitHub Actions (`.github/workflows/release.yml`) al empujar un tag `vX.Y.Z`. Se compila Linux y Windows (x64) y los instaladores quedan en una **release en borrador** que revisas y publicas a mano.

## Versión: una sola fuente
La versión vive en `package.json`:
- `src-tauri/tauri.conf.json` la lee de ahí (`"version": "../package.json"`).
- `src-tauri/Cargo.toml` y `Cargo.lock` se sincronizan con `scripts/version.mjs`, que se ejecuta solo con `npm version`.

## Pasos
1. Con el árbol limpio en `main` (o en la rama que quieras publicar):
   ```bash
   npm version 0.2.0
   ```
   También vale `npm version patch`, `npm version minor`, o `npm version 0.2.0-rc.1` para una pre-release. Esto actualiza `package.json`, `Cargo.toml` y `Cargo.lock`, hace el commit `0.2.0` y crea el tag `v0.2.0`.
2. Sube el commit y el tag:
   ```bash
   git push --follow-tags
   ```
3. En **Actions → release** espera a que terminen `Crear release en borrador` y los dos `Compilar` (~10–15 min la primera vez; luego menos, gracias a la caché).
4. En **Releases** abre el borrador `Casipodman v0.2.0` y revisa:
   - que estén los instaladores;
   - el texto de descarga, que sale de `.github/release-body.md`;
   - las notas generadas a partir de los commits.
5. Pulsa **Publish release**. El enlace `…/releases/latest` apuntará a ella.

## Qué se genera
| Plataforma | Archivo |
|---|---|
| Windows | `Casipodman_X.Y.Z_x64-setup.exe` (NSIS, por usuario, sin admin) |
| Windows | `Casipodman_X.Y.Z_x64_en-US.msi` (no se genera en pre-releases tipo `-rc.1`: WiX no lo admite) |
| Linux | `Casipodman_X.Y.Z_amd64.AppImage` |
| Linux | `Casipodman_X.Y.Z_amd64.deb` |
| Linux | `Casipodman-X.Y.Z-1.x86_64.rpm` |

Las versiones con guion (`0.2.0-rc.1`) se marcan como *pre-release* y no reemplazan a `latest`.

## Si algo falla
- **El job de verificación falla** (*el tag no coincide*): creaste el tag sin `npm version`. Borra el tag (`git push --delete origin vX.Y.Z` y `git tag -d vX.Y.Z`) y repite el paso 1.
- **Falla un build** por un fallo transitorio: usa *Re-run failed jobs*. Se reutiliza el mismo borrador y los archivos se reemplazan.
- **Falla un build** por un bug: borra el borrador en *Releases*, borra el tag, corrige en un commit nuevo y vuelve a etiquetar (puede ser la misma versión, ya que el borrador nunca se publicó).
- **Relanzar a mano**: *Actions → release → Run workflow*, eligiendo el **tag** (no una rama) en *Use workflow from*.

## Pendiente
- **Firma de código en Windows**: sin ella aparece SmartScreen. Opciones: SignPath Foundation (gratuita para proyectos open source) o Azure Artifact Signing.
- **Auto-actualizador**:
  - añadir `tauri-plugin-updater` y `bundle.createUpdaterArtifacts: true`;
  - generar las claves con `pnpm tauri signer generate`;
  - guardar `TAURI_SIGNING_PRIVATE_KEY` y `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` como secrets;
  - apuntar el endpoint a `https://github.com/hectorsaravia/casipodman/releases/latest/download/latest.json`;
  - poner `uploadUpdaterJson: true` en el workflow.
