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

#[cfg(test)]
mod tests {
    use super::*;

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
