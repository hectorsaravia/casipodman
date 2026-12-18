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

    /// Representación copiable en una terminal (`podman stop abc`).
    pub fn to_display_string(&self) -> String {
        let mut out = String::from("podman");
        for a in &self.args {
            out.push(' ');
            out.push_str(&quote(a));
        }
        out
    }
}

fn quote(arg: &str) -> String {
    let safe = !arg.is_empty()
        && arg.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:=@,".contains(c));
    if safe {
        arg.to_string()
    } else {
        format!("\"{}\"", arg.replace('"', "\\\""))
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
}

/// Nombre válido para `ARG` en un Containerfile: letra o `_` seguida de letras, dígitos o `_`.
pub fn is_valid_build_arg_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl BuildOptions {
    /// Comprueba los nombres de los `--build-arg` (sin repetidos).
    pub fn validate(&self) -> Result<(), String> {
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
    if let Some(tag) = opts.tag.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        args.extend(["--tag".into(), tag.into()]);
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
            cmd.to_display_string(),
            "podman build --file C --tag app --no-cache --build-arg VERSION=1.2 --build-arg \"MSG=hola mundo\" --build-arg EMPTY= -- ctx"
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
    }

    #[test]
    fn build_options_deserialize() {
        let o: BuildOptions = serde_json::from_str(r#"{"build_args":[{"name":"A"}],"no_cache":true}"#).unwrap();
        assert_eq!(o.build_args, [BuildArg { name: "A".into(), value: "".into() }]);
        assert!(o.no_cache && o.tag.is_none());
        assert_eq!(serde_json::from_str::<BuildOptions>("{}").unwrap(), BuildOptions::default());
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
        assert!(cmd.to_display_string().starts_with("podman stats --no-reset --interval 2 --format \"{"));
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
        assert_eq!(PodmanCommand::new(["rm", "my c"]).to_display_string(), "podman rm \"my c\"");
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
