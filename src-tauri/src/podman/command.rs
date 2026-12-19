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

#[cfg(test)]
mod tests {
    use super::*;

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
