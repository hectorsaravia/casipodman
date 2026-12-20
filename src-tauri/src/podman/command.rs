use serde::{Deserialize, Serialize};

/// Un comando `podman` como vector de argumentos. Se ejecuta tal cual (sin shell)
/// y también se muestra al usuario para copiarlo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PodmanCommand {
    pub args: Vec<String>,
}

impl PodmanCommand {
    pub fn new<I, S>(args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self { args: args.into_iter().map(Into::into).collect() }
    }

    /// Representación copiable en la terminal habitual de la plataforma
    /// (bash/zsh en Linux, PowerShell en Windows): `podman stop abc`.
    pub fn to_display_string(&self) -> String {
        self.to_shell_string(Shell::native())
    }

    /// Representación copiable para una terminal concreta.
    pub fn to_shell_string(&self, shell: Shell) -> String {
        let mut out = String::from("podman");
        for a in &self.args {
            out.push(' ');
            out.push_str(&shell.quote(a));
        }
        out
    }
}

/// Terminal para la que se escapan los argumentos del comando copiado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// sh, bash, zsh.
    Posix,
    /// PowerShell (la terminal por defecto de Windows). También vale para cmd.exe
    /// salvo cuando hay que usar comillas simples (argumentos con `$`, `` ` `` o `"`).
    PowerShell,
}

impl Shell {
    pub fn native() -> Self {
        if cfg!(windows) { Shell::PowerShell } else { Shell::Posix }
    }

    /// Devuelve el argumento tal cual si es seguro, o entre comillas de forma que la
    /// terminal lo reciba literalmente (sin expandir `$VAR`, `` `cmd` ``, `~`, `*`…).
    pub fn quote(self, arg: &str) -> String {
        // `,` y `@` son especiales en PowerShell (arrays y splatting).
        let extra = match self {
            Shell::Posix => "-_./:=@,+%",
            Shell::PowerShell => "-_./:=+%\\",
        };
        if !arg.is_empty() && arg.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c)) {
            return arg.to_string();
        }
        match self {
            // Dentro de comillas simples nada es especial; la comilla simple se cierra,
            // se escapa y se vuelve a abrir.
            Shell::Posix => format!("'{}'", arg.replace('\'', r"'\''")),
            // Comillas dobles cuando no hay nada que PowerShell expanda (también funcionan
            // en cmd.exe); si no, comillas simples, donde solo `'` se duplica.
            // shortcut: Windows PowerShell 5.1 quita las `"` internas al llamar a un .exe; ningún
            // escapado vale para 5.1 y 7.3+ a la vez, así que el README pide PowerShell 7.3+.
            Shell::PowerShell if !arg.contains(['$', '`', '"']) => format!("\"{arg}\""),
            Shell::PowerShell => format!("'{}'", arg.replace('\'', "''")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContainerAction {
    Start,
    Stop,
    Restart,
    Rm,
}

impl ContainerAction {
    pub fn command(self, id: &str) -> PodmanCommand {
        match self {
            Self::Start => PodmanCommand::new(["start", id]),
            Self::Stop => PodmanCommand::new(["stop", id]),
            Self::Restart => PodmanCommand::new(["restart", id]),
            Self::Rm => PodmanCommand::new(["rm", id]),
        }
    }
}

/// `podman ps`; con `all` también los contenedores detenidos.
pub fn ps_command(all: bool) -> PodmanCommand {
    if all {
        PodmanCommand::new(["ps", "-a", "--format", "json"])
    } else {
        PodmanCommand::new(["ps", "--format", "json"])
    }
}

pub fn images_command() -> PodmanCommand {
    PodmanCommand::new(["images", "--format", "json"])
}

pub fn volume_ls_command() -> PodmanCommand {
    PodmanCommand::new(["volume", "ls", "--format", "json"])
}

pub fn logs_command(id: &str, follow: bool, tail: u32) -> PodmanCommand {
    let mut args = vec!["logs".to_string(), "--tail".into(), tail.to_string()];
    if follow {
        args.push("--follow".into());
    }
    args.push(id.into());
    PodmanCommand { args }
}

/// `--` evita que un término que empiece por `-` se interprete como flag.
pub fn search_command(term: &str) -> PodmanCommand {
    PodmanCommand::new(["search", "--format", "json", "--", term])
}

/// `podman container inspect` devuelve un array JSON con un elemento por id.
pub fn inspect_command(id: &str) -> PodmanCommand {
    PodmanCommand::new(["container", "inspect", "--format", "json", "--", id])
}

/// Plantilla de `podman stats`: una línea JSON por muestra con los contadores en crudo.
/// Se accede a `.ContainerStats.X` porque el envoltorio de podman define métodos con el
/// mismo nombre (p. ej. `MemUsage`) que devuelven texto formateado.
/// Ojo: no puede ser exactamente `{{json .}}`, que podman trata como modo JSON (arrays).
pub const STATS_TEMPLATE: &str = concat!(
    r#"{"cpu":{{.ContainerStats.CPU}},"#,
    r#""mem_usage":{{.ContainerStats.MemUsage}},"#,
    r#""mem_limit":{{.ContainerStats.MemLimit}},"#,
    r#""net":{{json .ContainerStats.Network}},"#,
    r#""block_in":{{.ContainerStats.BlockInput}},"#,
    r#""block_out":{{.ContainerStats.BlockOutput}},"#,
    r#""pids":{{.ContainerStats.PIDs}}}"#,
);

/// `podman stats` en continuo; `--no-reset` evita los códigos de limpiar pantalla.
pub fn stats_command(id: &str, interval_secs: u32) -> PodmanCommand {
    PodmanCommand::new([
        "stats".to_string(),
        "--no-reset".into(),
        "--interval".into(),
        interval_secs.to_string(),
        "--format".into(),
        STATS_TEMPLATE.into(),
        "--".into(),
        id.into(),
    ])
}

/// YAML de Kubernetes (Pod) equivalente al contenedor.
pub fn kube_generate_command(id: &str) -> PodmanCommand {
    PodmanCommand::new(["kube", "generate", "--", id])
}

pub fn image_inspect_command(id: &str) -> PodmanCommand {
    PodmanCommand::new(["image", "inspect", "--format", "json", "--", id])
}

/// `podman image rm`. Con `force` también elimina los contenedores que usan la imagen.
pub fn image_rm_command(id: &str, force: bool) -> PodmanCommand {
    let mut args: Vec<String> = vec!["image".into(), "rm".into()];
    if force {
        args.push("--force".into());
    }
    args.extend(["--".into(), id.into()]);
    PodmanCommand { args }
}

/// `podman image prune --force`: sin `all`, solo las imágenes colgantes (sin etiqueta y sin
/// contenedores); con `all`, todas las que no usa ningún contenedor. `--force` evita la
/// pregunta interactiva de podman (la confirmación la hace la app).
pub fn image_prune_command(all: bool) -> PodmanCommand {
    let mut args: Vec<String> = vec!["image".into(), "prune".into(), "--force".into()];
    if all {
        args.push("--all".into());
    }
    PodmanCommand { args }
}

/// IDs de las imágenes eliminadas según la salida de `podman image prune` (uno por línea).
pub fn parse_pruned_ids(out: &str) -> Vec<String> {
    out.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

pub fn image_history_command(id: &str) -> PodmanCommand {
    PodmanCommand::new(["image", "history", "--no-trunc", "--format", "json", "--", id])
}

/// Un `--build-arg NOMBRE=VALOR`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BuildArg {
    pub name: String,
    #[serde(default)]
    pub value: String,
}

/// Opciones de `podman build` que elige el usuario.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct BuildOptions {
    pub tag: Option<String>,
    pub build_args: Vec<BuildArg>,
    pub no_cache: bool,
    /// Etapa final de un Containerfile multietapa (`--target`).
    pub target: Option<String>,
    /// Plataforma de la imagen (`--platform`), p. ej. `linux/arm64`.
    pub platform: Option<String>,
}

/// Nombre válido para `ARG` en un Containerfile: letra o `_` seguida de letras, dígitos o `_`.
pub fn is_valid_build_arg_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Nombre de etapa (`FROM … AS nombre`): letras, dígitos, `_`, `-` y `.`, empezando por letra.
pub fn is_valid_build_target(target: &str) -> bool {
    let mut chars = target.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
}

/// Una sola plataforma `os/arquitectura[/variante]` en minúsculas (`linux/amd64`, `linux/arm/v7`).
pub fn is_valid_platform(platform: &str) -> bool {
    let parts: Vec<&str> = platform.split('/').collect();
    (2..=3).contains(&parts.len())
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
}

fn trimmed(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

impl BuildOptions {
    /// Comprueba `--target`, `--platform` y los nombres de los `--build-arg` (sin repetidos).
    pub fn validate(&self) -> Result<(), String> {
        if let Some(t) = trimmed(&self.target).filter(|t| !is_valid_build_target(t)) {
            return Err(format!("nombre de etapa no válido: «{t}»"));
        }
        if let Some(p) = trimmed(&self.platform).filter(|p| !is_valid_platform(p)) {
            return Err(format!("plataforma no válida: «{p}» (usa os/arquitectura, p. ej. linux/arm64)"));
        }
        let mut seen = std::collections::HashSet::new();
        for arg in &self.build_args {
            let name = arg.name.trim();
            if !is_valid_build_arg_name(name) {
                return Err(format!("nombre de argumento de construcción no válido: «{name}»"));
            }
            if !seen.insert(name) {
                return Err(format!("argumento de construcción repetido: {name}"));
            }
        }
        Ok(())
    }
}

/// `podman build` con un Containerfile y un contexto explícitos.
/// `iidfile` recibe el ID de la imagen al terminar.
pub fn image_build_command(file: &str, context: &str, opts: &BuildOptions, iidfile: Option<&str>) -> PodmanCommand {
    let mut args: Vec<String> = vec!["build".into(), "--file".into(), file.into()];
    if let Some(iid) = iidfile {
        args.extend(["--iidfile".into(), iid.into()]);
    }
    if let Some(tag) = trimmed(&opts.tag) {
        args.extend(["--tag".into(), tag.into()]);
    }
    if let Some(platform) = trimmed(&opts.platform) {
        args.extend(["--platform".into(), platform.into()]);
    }
    if let Some(target) = trimmed(&opts.target) {
        args.extend(["--target".into(), target.into()]);
    }
    if opts.no_cache {
        args.push("--no-cache".into());
    }
    for arg in &opts.build_args {
        args.extend(["--build-arg".into(), format!("{}={}", arg.name.trim(), arg.value)]);
    }
    args.extend(["--".into(), context.into()]);
    PodmanCommand { args }
}

/// Protocolo de un puerto publicado (`--publish …/udp`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortProtocol {
    #[default]
    Tcp,
    Udp,
    Sctp,
}

/// Un `--publish [ip:][puerto_host:]puerto_contenedor[/protocolo]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PublishPort {
    /// IP del host en la que escuchar (p. ej. `127.0.0.1`); vacía = todas.
    #[serde(default)]
    pub host_ip: Option<String>,
    /// Puerto del host; sin él, podman elige uno libre.
    #[serde(default)]
    pub host_port: Option<u16>,
    pub container_port: u16,
    #[serde(default)]
    pub protocol: PortProtocol,
}

/// Un `--env NOMBRE=VALOR`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EnvVar {
    pub name: String,
    #[serde(default)]
    pub value: String,
}

/// Un `--volume origen:destino[:ro]`; el origen es una ruta absoluta del host o un volumen con nombre.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct VolumeMount {
    pub source: String,
    pub target: String,
    #[serde(default)]
    pub read_only: bool,
}

impl VolumeMount {
    /// Origen tal como se pasa a podman: sin espacios alrededor y sin el prefijo `\\?\` de las
    /// rutas largas de Windows (`\\?\C:\…`), que podman quitaría igualmente.
    pub fn source_path(&self) -> &str {
        let s = self.source.trim();
        match s.strip_prefix(r"\\?\") {
            Some(rest) if is_windows_absolute(rest) => rest,
            _ => s,
        }
    }

    /// Destino dentro del contenedor, que siempre es Linux: `\` pasa a `/` y se añade la `/`
    /// inicial que falte, para aceptar `\data` o `data` escritos con costumbre de Windows.
    pub fn target_path(&self) -> String {
        let t = self.target.trim().replace('\\', "/");
        if t.is_empty() || t.starts_with('/') { t } else { format!("/{t}") }
    }
}

/// Opciones de `podman run` que elige el usuario. El contenedor siempre se lanza con
/// `--detach`: la app no se queda esperando a que termine y su salida se ve en los logs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RunOptions {
    pub image: String,
    pub name: Option<String>,
    pub ports: Vec<PublishPort>,
    pub env: Vec<EnvVar>,
    pub volumes: Vec<VolumeMount>,
}

/// Nombre de contenedor o de volumen como los acepta podman: `[a-zA-Z0-9][a-zA-Z0-9_.-]*`.
pub fn is_valid_container_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

/// Nombre de variable de entorno: no vacío, sin `=`, espacios ni caracteres de control.
pub fn is_valid_env_name(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(|c| c == '=' || c.is_whitespace() || c.is_control())
}

/// Ruta absoluta de Windows con letra de unidad (`C:\…` o `C:/…`).
fn is_windows_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Ruta de red o de WSL (`\\servidor\recurso`, `\\wsl.localhost\…`): podman en Windows no la
/// puede montar ("unsupported UNC path").
pub fn is_unc_path(path: &str) -> bool {
    path.starts_with(r"\\")
}

/// Origen de `--volume`: ruta absoluta del host (POSIX, o de Windows con letra de unidad:
/// `C:\…` o `C:/…`) sin más `:` que el de la unidad, o el nombre de un volumen. Las rutas
/// relativas se rechazan porque dependerían de la carpeta desde la que se lanzó la app.
pub fn is_valid_volume_source(source: &str) -> bool {
    if source.starts_with('/') {
        !source.contains(':')
    } else if is_windows_absolute(source) {
        !source[2..].contains(':')
    } else {
        is_valid_container_name(source)
    }
}

/// Destino de `--volume` (ya normalizado con `VolumeMount::target_path`): ruta absoluta dentro
/// del contenedor, sin `:` (una ruta de Windows como `C:\app` no vale: el contenedor es Linux).
pub fn is_valid_volume_target(target: &str) -> bool {
    target.starts_with('/') && !target.contains(':')
}

impl PublishPort {
    fn host_ip(&self) -> Option<&str> {
        trimmed(&self.host_ip)
    }

    /// Valor de `--publish`: `80`, `8080:80`, `127.0.0.1:8080:80`, `[::1]::53/udp`…
    pub fn to_arg(&self) -> String {
        let mut s = String::new();
        if let Some(ip) = self.host_ip() {
            if ip.contains(':') {
                s.push_str(&format!("[{ip}]:"));
            } else {
                s.push_str(&format!("{ip}:"));
            }
        }
        match self.host_port {
            Some(p) => s.push_str(&format!("{p}:")),
            None if !s.is_empty() => s.push(':'),
            None => {}
        }
        s.push_str(&self.container_port.to_string());
        match self.protocol {
            PortProtocol::Tcp => {}
            PortProtocol::Udp => s.push_str("/udp"),
            PortProtocol::Sctp => s.push_str("/sctp"),
        }
        s
    }
}

impl RunOptions {
    /// Comprueba la imagen, el nombre, los puertos, las variables y los volúmenes.
    pub fn validate(&self) -> Result<(), String> {
        let image = self.image.trim();
        if image.is_empty() {
            return Err("falta la imagen".into());
        }
        if image.chars().any(char::is_whitespace) {
            return Err(format!("nombre de imagen no válido: «{image}»"));
        }
        if let Some(n) = trimmed(&self.name).filter(|n| !is_valid_container_name(n)) {
            return Err(format!("nombre de contenedor no válido: «{n}» (letras, números, _ . -, empezando por letra o número)"));
        }

        let mut host_ports = std::collections::HashSet::new();
        for p in &self.ports {
            if p.container_port == 0 {
                return Err("el puerto del contenedor tiene que estar entre 1 y 65535".into());
            }
            if p.host_port == Some(0) {
                return Err("el puerto del host tiene que estar entre 1 y 65535 (o vacío para uno libre)".into());
            }
            if let Some(ip) = p.host_ip().filter(|ip| ip.parse::<std::net::IpAddr>().is_err()) {
                return Err(format!("IP del host no válida: «{ip}»"));
            }
            if let Some(hp) = p.host_port {
                if !host_ports.insert((p.host_ip().unwrap_or(""), hp, p.protocol)) {
                    return Err(format!("el puerto del host {hp} está repetido"));
                }
            }
        }

        let mut names = std::collections::HashSet::new();
        for e in &self.env {
            let name = e.name.trim();
            if !is_valid_env_name(name) {
                return Err(format!("nombre de variable no válido: «{name}»"));
            }
            if !names.insert(name) {
                return Err(format!("variable repetida: {name}"));
            }
        }

        let mut targets = std::collections::HashSet::new();
        for v in &self.volumes {
            let source = v.source_path();
            if is_unc_path(source) {
                return Err(format!(
                    "origen de volumen no válido: «{source}»: podman no puede montar rutas de red ni de WSL \
                     (usa una carpeta local, p. ej. C:\\datos, o un volumen)"
                ));
            }
            if !is_valid_volume_source(source) {
                return Err(format!(
                    "origen de volumen no válido: «{source}» (usa una ruta absoluta del host, p. ej. C:\\datos o \
                     /home/ana/datos, o el nombre de un volumen)"
                ));
            }
            let target = v.target_path();
            if target.is_empty() {
                return Err(format!("falta el destino del volumen «{source}» (ruta dentro del contenedor, p. ej. /data)"));
            }
            if !is_valid_volume_target(&target) {
                return Err(format!(
                    "destino de volumen no válido: «{}»: es una ruta dentro del contenedor (Linux), p. ej. /data",
                    v.target.trim()
                ));
            }
            if !targets.insert(target.clone()) {
                return Err(format!("destino de volumen repetido: {target}"));
            }
        }
        Ok(())
    }
}

/// `podman run --detach` con las opciones elegidas. `--` separa la imagen de las opciones.
pub fn run_command(opts: &RunOptions) -> PodmanCommand {
    let mut args: Vec<String> = vec!["run".into(), "--detach".into()];
    if let Some(name) = trimmed(&opts.name) {
        args.extend(["--name".into(), name.into()]);
    }
    for p in &opts.ports {
        args.extend(["--publish".into(), p.to_arg()]);
    }
    for e in &opts.env {
        args.extend(["--env".into(), format!("{}={}", e.name.trim(), e.value)]);
    }
    for v in &opts.volumes {
        let ro = if v.read_only { ":ro" } else { "" };
        args.extend(["--volume".into(), format!("{}:{}{ro}", v.source_path(), v.target_path())]);
    }
    args.extend(["--".into(), opts.image.trim().into()]);
    PodmanCommand { args }
}

/// ID del contenedor creado: la última línea no vacía de la salida de `podman run --detach`.
pub fn parse_run_id(out: &str) -> Option<String> {
    out.lines().map(str::trim).rfind(|l| !l.is_empty()).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(host_ip: Option<&str>, host_port: Option<u16>, container_port: u16, protocol: PortProtocol) -> PublishPort {
        PublishPort { host_ip: host_ip.map(Into::into), host_port, container_port, protocol }
    }

    #[test]
    fn run_minimal() {
        let opts = RunOptions { image: " alpine:latest ".into(), name: Some(" ".into()), ..Default::default() };
        assert_eq!(run_command(&opts).to_shell_string(Shell::Posix), "podman run --detach -- alpine:latest");
    }

    #[test]
    fn run_full() {
        let opts = RunOptions {
            image: "docker.io/library/nginx".into(),
            name: Some(" web ".into()),
            ports: vec![port(None, Some(8080), 80, PortProtocol::Tcp), port(Some("127.0.0.1"), None, 53, PortProtocol::Udp)],
            env: vec![
                EnvVar { name: " TZ ".into(), value: "Europe/Madrid".into() },
                EnvVar { name: "MSG".into(), value: "hola $USER".into() },
            ],
            volumes: vec![
                VolumeMount { source: "/home/ana/web".into(), target: "/usr/share/nginx/html".into(), read_only: true },
                VolumeMount { source: "datos".into(), target: "/data".into(), read_only: false },
            ],
        };
        let cmd = run_command(&opts);
        assert_eq!(
            cmd.args,
            [
                "run", "--detach", "--name", "web", "--publish", "8080:80", "--publish", "127.0.0.1::53/udp", "--env",
                "TZ=Europe/Madrid", "--env", "MSG=hola $USER", "--volume", "/home/ana/web:/usr/share/nginx/html:ro",
                "--volume", "datos:/data", "--", "docker.io/library/nginx"
            ]
        );
        assert_eq!(
            cmd.to_shell_string(Shell::Posix),
            "podman run --detach --name web --publish 8080:80 --publish 127.0.0.1::53/udp --env TZ=Europe/Madrid \
             --env 'MSG=hola $USER' --volume /home/ana/web:/usr/share/nginx/html:ro --volume datos:/data -- docker.io/library/nginx"
        );
        assert!(opts.validate().is_ok());
    }

    #[test]
    fn publish_formats() {
        assert_eq!(port(None, None, 80, PortProtocol::Tcp).to_arg(), "80");
        assert_eq!(port(Some(" "), Some(80), 80, PortProtocol::Sctp).to_arg(), "80:80/sctp");
        assert_eq!(port(Some("0.0.0.0"), Some(443), 8443, PortProtocol::Tcp).to_arg(), "0.0.0.0:443:8443");
        assert_eq!(port(Some("::1"), Some(8080), 80, PortProtocol::Tcp).to_arg(), "[::1]:8080:80");
        assert_eq!(port(Some("::1"), None, 53, PortProtocol::Udp).to_arg(), "[::1]::53/udp");
    }

    #[test]
    fn run_windows_volume() {
        let opts = RunOptions {
            image: "alpine".into(),
            volumes: vec![VolumeMount { source: r"C:\Users\ana\web".into(), target: "/web".into(), read_only: false }],
            ..Default::default()
        };
        assert!(opts.validate().is_ok());
        assert_eq!(run_command(&opts).to_shell_string(Shell::PowerShell), r"podman run --detach --volume C:\Users\ana\web:/web -- alpine");
    }

    #[test]
    fn run_volume_paths_normalized() {
        let mount = |s: &str, t: &str| VolumeMount { source: s.into(), target: t.into(), read_only: false };
        // Destino con costumbre de Windows: barras invertidas o sin `/` inicial.
        assert_eq!(mount("a", r"\usr\share\html").target_path(), "/usr/share/html");
        assert_eq!(mount("a", " data ").target_path(), "/data");
        assert_eq!(mount("a", "/data").target_path(), "/data");
        assert_eq!(mount("a", " ").target_path(), "");
        // Prefijo de rutas largas de Windows.
        assert_eq!(mount(r"\\?\C:\Users\ana", "/a").source_path(), r"C:\Users\ana");
        assert_eq!(mount(r" C:\Users\ana ", "/a").source_path(), r"C:\Users\ana");
        assert_eq!(mount(r"\\?\UNC\srv\x", "/a").source_path(), r"\\?\UNC\srv\x");

        let opts = RunOptions {
            image: "nginx".into(),
            volumes: vec![mount(r"\\?\D:\web", r"usr\share\nginx\html")],
            ..Default::default()
        };
        assert!(opts.validate().is_ok());
        assert_eq!(run_command(&opts).args[2..4], ["--volume", r"D:\web:/usr/share/nginx/html"]);
    }

    #[test]
    fn run_validation() {
        let base = || RunOptions { image: "alpine".into(), ..Default::default() };
        assert!(base().validate().is_ok());
        assert!(RunOptions::default().validate().is_err());
        assert!(RunOptions { image: "al pine".into(), ..Default::default() }.validate().is_err());

        let name = |n: &str| RunOptions { name: Some(n.into()), ..base() }.validate();
        assert!(name("web-1.a_b").is_ok() && name("1web").is_ok() && name("").is_ok());
        assert!(name("-web").is_err() && name("mi web").is_err() && name("web/1").is_err());

        let ports = |p: Vec<PublishPort>| RunOptions { ports: p, ..base() }.validate();
        assert!(ports(vec![port(None, None, 80, PortProtocol::Tcp), port(None, None, 80, PortProtocol::Tcp)]).is_ok());
        assert!(ports(vec![port(None, Some(80), 80, PortProtocol::Tcp), port(None, Some(80), 80, PortProtocol::Udp)]).is_ok());
        assert!(ports(vec![port(Some("127.0.0.1"), Some(80), 80, PortProtocol::Tcp), port(None, Some(80), 81, PortProtocol::Tcp)]).is_ok());
        assert!(ports(vec![port(None, Some(80), 80, PortProtocol::Tcp), port(None, Some(80), 81, PortProtocol::Tcp)]).is_err());
        assert!(ports(vec![port(None, None, 0, PortProtocol::Tcp)]).is_err());
        assert!(ports(vec![port(None, Some(0), 80, PortProtocol::Tcp)]).is_err());
        assert!(ports(vec![port(Some("localhost"), None, 80, PortProtocol::Tcp)]).is_err());

        let env = |names: &[&str]| {
            RunOptions { env: names.iter().map(|n| EnvVar { name: n.to_string(), value: "x".into() }).collect(), ..base() }.validate()
        };
        assert!(env(&["A", "a.b", "_X-1"]).is_ok());
        assert!(env(&[""]).is_err() && env(&["A=B"]).is_err() && env(&["A B"]).is_err() && env(&["A", " A "]).is_err());

        let vol = |s: &str, t: &str| {
            RunOptions { volumes: vec![VolumeMount { source: s.into(), target: t.into(), read_only: false }], ..base() }.validate()
        };
        assert!(vol("/srv/data", "/data").is_ok() && vol("datos", "/data").is_ok() && vol("D:/data", "/data").is_ok());
        assert!(vol(r"C:\Users\ana", "/data").is_ok() && vol("/c/Users/ana", "/data").is_ok());
        assert!(vol(r"\\?\C:\Users\ana", "/data").is_ok());
        assert!(vol("", "/data").is_err() && vol("./data", "/data").is_err() && vol("~/data", "/data").is_err());
        assert!(vol(r".\data", "/data").is_err() && vol(r"\Users\ana", "/data").is_err() && vol("C:", "/data").is_err());
        assert!(vol("/a:b", "/data").is_err() && vol(r"C:\a:b", "/data").is_err());
        let unc = vol(r"\\wsl.localhost\Ubuntu\home", "/data").unwrap_err();
        assert!(unc.contains("rutas de red"), "{unc}");
        assert!(vol(r"\\servidor\compartida", "/data").is_err());
        // El destino se normaliza: `data` y `\data` valen; `C:\app`, `:ro` o vacío, no.
        assert!(vol("/srv", "data").is_ok() && vol("/srv", r"\data").is_ok());
        assert!(vol("/srv", "/data:ro").is_err() && vol("/srv", "").is_err());
        let win_target = vol("/srv", r"C:\app").unwrap_err();
        assert!(win_target.contains("dentro del contenedor (Linux)"), "{win_target}");
        let twice = RunOptions {
            volumes: vec![
                VolumeMount { source: "a".into(), target: "/data".into(), read_only: false },
                VolumeMount { source: "b".into(), target: r" \data".into(), read_only: true },
            ],
            ..base()
        };
        assert!(twice.validate().is_err());
    }

    #[test]
    fn run_options_deserialize() {
        let o: RunOptions = serde_json::from_str(
            r#"{"image":"nginx","ports":[{"container_port":80,"protocol":"udp"}],"env":[{"name":"A"}],
                "volumes":[{"source":"v","target":"/v"}]}"#,
        )
        .unwrap();
        assert_eq!(o.ports, [port(None, None, 80, PortProtocol::Udp)]);
        assert_eq!(o.env, [EnvVar { name: "A".into(), value: "".into() }]);
        assert!(!o.volumes[0].read_only && o.name.is_none());
        assert_eq!(serde_json::from_str::<RunOptions>("{}").unwrap(), RunOptions::default());
    }

    #[test]
    fn run_id() {
        assert_eq!(parse_run_id("abc123\n").as_deref(), Some("abc123"));
        assert_eq!(parse_run_id("Trying to pull…\nabc123\n\n").as_deref(), Some("abc123"));
        assert_eq!(parse_run_id(" \n"), None);
    }

    #[test]
    fn build_args() {
        let tagged = BuildOptions { tag: Some("localhost/app:1".into()), ..Default::default() };
        assert_eq!(
            image_build_command("Containerfile", ".", &tagged, None).to_display_string(),
            "podman build --file Containerfile --tag localhost/app:1 -- ."
        );
        let empty_tag = BuildOptions { tag: Some(" ".into()), ..Default::default() };
        assert_eq!(image_build_command("C", "ctx", &empty_tag, Some("iid")).args, ["build", "--file", "C", "--iidfile", "iid", "--", "ctx"]);
    }

    #[test]
    fn build_args_and_no_cache() {
        let opts = BuildOptions {
            tag: Some("app".into()),
            no_cache: true,
            build_args: vec![
                BuildArg { name: " VERSION ".into(), value: "1.2".into() },
                BuildArg { name: "MSG".into(), value: "hola mundo".into() },
                BuildArg { name: "EMPTY".into(), value: "".into() },
            ],
            ..Default::default()
        };
        let cmd = image_build_command("C", "ctx", &opts, None);
        assert_eq!(
            cmd.args,
            [
                "build", "--file", "C", "--tag", "app", "--no-cache", "--build-arg", "VERSION=1.2", "--build-arg",
                "MSG=hola mundo", "--build-arg", "EMPTY=", "--", "ctx"
            ]
        );
        assert_eq!(
            cmd.to_shell_string(Shell::Posix),
            "podman build --file C --tag app --no-cache --build-arg VERSION=1.2 --build-arg 'MSG=hola mundo' --build-arg EMPTY= -- ctx"
        );
    }

    #[test]
    fn build_options_validation() {
        let with = |names: &[&str]| BuildOptions {
            build_args: names.iter().map(|n| BuildArg { name: n.to_string(), value: "x".into() }).collect(),
            ..Default::default()
        };
        assert!(with(&["A", "_b2", "HTTP_PROXY"]).validate().is_ok());
        assert!(with(&[""]).validate().is_err());
        assert!(with(&["2A"]).validate().is_err());
        assert!(with(&["A=B"]).validate().is_err());
        assert!(with(&["A B"]).validate().is_err());
        assert!(with(&["A", " A"]).validate().is_err());

        let target = |t: &str| BuildOptions { target: Some(t.into()), ..Default::default() }.validate();
        assert!(target("builder").is_ok() && target("build-1.2_x").is_ok() && target(" ").is_ok());
        assert!(target("1st").is_err() && target("a b").is_err() && target("-x").is_err());

        let platform = |p: &str| BuildOptions { platform: Some(p.into()), ..Default::default() }.validate();
        assert!(platform("linux/amd64").is_ok() && platform("linux/arm/v7").is_ok() && platform("linux/ppc64le").is_ok());
        assert!(platform("linux").is_err() && platform("Linux/AMD64").is_err() && platform("linux//arm").is_err());
        assert!(platform("linux/amd64,linux/arm64").is_err() && platform("linux/arm/v7/x").is_err());
    }

    #[test]
    fn build_target_and_platform() {
        let opts = BuildOptions {
            target: Some(" runtime ".into()),
            platform: Some("linux/arm64".into()),
            ..Default::default()
        };
        assert_eq!(
            image_build_command("C", "ctx", &opts, None).args,
            ["build", "--file", "C", "--platform", "linux/arm64", "--target", "runtime", "--", "ctx"]
        );
    }

    #[test]
    fn build_options_deserialize() {
        let o: BuildOptions = serde_json::from_str(r#"{"build_args":[{"name":"A"}],"no_cache":true}"#).unwrap();
        assert_eq!(o.build_args, [BuildArg { name: "A".into(), value: "".into() }]);
        assert!(o.no_cache && o.tag.is_none());
        assert_eq!(serde_json::from_str::<BuildOptions>("{}").unwrap(), BuildOptions::default());
    }

    #[test]
    fn image_rm_and_prune() {
        assert_eq!(image_rm_command("abc", false).to_shell_string(Shell::Posix), "podman image rm -- abc");
        assert_eq!(image_rm_command("-x", true).args, ["image", "rm", "--force", "--", "-x"]);
        assert_eq!(image_prune_command(false).to_shell_string(Shell::Posix), "podman image prune --force");
        assert_eq!(image_prune_command(true).to_shell_string(Shell::Posix), "podman image prune --force --all");
        assert_eq!(parse_pruned_ids("aaa\n\n bbb \n"), ["aaa", "bbb"]);
        assert!(parse_pruned_ids("").is_empty());
    }

    #[test]
    fn image_commands() {
        assert_eq!(kube_generate_command("web").to_display_string(), "podman kube generate -- web");
        assert_eq!(
            image_history_command("alpine:latest").to_display_string(),
            "podman image history --no-trunc --format json -- alpine:latest"
        );
    }

    #[test]
    fn stats_args() {
        let cmd = stats_command("abc", 2);
        assert_eq!(&cmd.args[..4], ["stats", "--no-reset", "--interval", "2"]);
        assert_eq!(cmd.args.last().map(String::as_str), Some("abc"));
        assert!(cmd.to_shell_string(Shell::Posix).starts_with("podman stats --no-reset --interval 2 --format '{\"cpu\""));
        assert!(cmd.to_shell_string(Shell::PowerShell).starts_with("podman stats --no-reset --interval 2 --format '{\"cpu\""));
    }

    #[test]
    fn inspect() {
        assert_eq!(inspect_command("abc").to_display_string(), "podman container inspect --format json -- abc");
    }

    #[test]
    fn display_simple() {
        assert_eq!(ContainerAction::Stop.command("abc123").to_display_string(), "podman stop abc123");
    }

    #[test]
    fn display_quotes_spaces() {
        let cmd = PodmanCommand::new(["rm", "my c"]);
        assert_eq!(cmd.to_shell_string(Shell::Posix), "podman rm 'my c'");
        assert_eq!(cmd.to_shell_string(Shell::PowerShell), "podman rm \"my c\"");
    }

    #[test]
    fn posix_quoting_is_literal() {
        let q = |a: &str| Shell::Posix.quote(a);
        assert_eq!(q("localhost/app:1.0"), "localhost/app:1.0");
        assert_eq!(q("A=b,c@d+e%f"), "A=b,c@d+e%f");
        assert_eq!(q(""), "''");
        assert_eq!(q("$HOME"), "'$HOME'");
        assert_eq!(q("`id`"), "'`id`'");
        assert_eq!(q("~/x"), "'~/x'");
        assert_eq!(q("*.txt"), "'*.txt'");
        assert_eq!(q("a\\b"), "'a\\b'");
        assert_eq!(q("say \"hi\""), "'say \"hi\"'");
        assert_eq!(q("it's"), r"'it'\''s'");
    }

    #[test]
    fn powershell_quoting_is_literal() {
        let q = |a: &str| Shell::PowerShell.quote(a);
        assert_eq!(q("localhost/app:1.0"), "localhost/app:1.0");
        assert_eq!(q(r"C:\Users\ana\app"), r"C:\Users\ana\app");
        assert_eq!(q(r"C:\Program Files\app"), r#""C:\Program Files\app""#);
        assert_eq!(q("a,b"), "\"a,b\"");
        assert_eq!(q("@x"), "\"@x\"");
        assert_eq!(q(""), "\"\"");
        assert_eq!(q("$env:PATH"), "'$env:PATH'");
        assert_eq!(q("`n"), "'`n'");
        assert_eq!(q("say \"hi\""), "'say \"hi\"'");
        assert_eq!(q("it's $x"), "'it''s $x'");
    }

    #[test]
    fn list_commands() {
        assert_eq!(ps_command(true).args, ["ps", "-a", "--format", "json"]);
        assert_eq!(ps_command(false).args, ["ps", "--format", "json"]);
        assert_eq!(images_command().to_shell_string(Shell::Posix), "podman images --format json");
        assert_eq!(volume_ls_command().to_shell_string(Shell::Posix), "podman volume ls --format json");
    }

    #[test]
    fn logs_follow() {
        assert_eq!(logs_command("x", true, 200).to_display_string(), "podman logs --tail 200 --follow x");
    }

    #[test]
    fn search() {
        assert_eq!(search_command("nginx").to_display_string(), "podman search --format json -- nginx");
    }
}
