## Descarga

| Sistema | Archivo | Cómo instalar |
|---|---|---|
| **Windows 10/11** (recomendado) | `Casipodman_{{VERSION}}_x64-setup.exe` | Doble clic. Se instala para tu usuario, sin permisos de administrador. |
| Windows (empresas, GPO) | `Casipodman_{{VERSION}}_x64_en-US.msi` | Doble clic o `msiexec /i`. |
| **Linux, cualquier distro** | `Casipodman_{{VERSION}}_amd64.AppImage` | `chmod +x Casipodman_*.AppImage` y ejecutarlo. |
| Ubuntu / Debian | `Casipodman_{{VERSION}}_amd64.deb` | `sudo apt install ./Casipodman_{{VERSION}}_amd64.deb` |
| Fedora / RHEL / openSUSE | `Casipodman-{{VERSION}}-1.x86_64.rpm` | `sudo dnf install ./Casipodman-{{VERSION}}-1.x86_64.rpm` |

### Requisitos
- **Podman** instalado y en el `PATH`.
  - Windows: [Podman para Windows](https://podman.io/docs/installation#windows) y la máquina iniciada con `podman machine start`.
  - Linux: el paquete `podman` de tu distribución.
- Linux: binarios compilados sobre glibc 2.35 (Ubuntu 22.04, Debian 12, Fedora 36 o más recientes).

### Aviso de Windows SmartScreen
El instalador todavía no está firmado digitalmente, así que Windows puede mostrar *"Windows protegió tu PC"*. Pulsa **Más información → Ejecutar de todas formas**.
