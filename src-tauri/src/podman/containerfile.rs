//! Reconstruye un Containerfile aproximado a partir de `podman image history`.
//!
//! El historial guarda la instrucción que creó cada capa, pero no el contexto de
//! construcción: los `COPY`/`ADD` muestran el origen tal cual, sin los archivos.

use serde::{Deserialize, Serialize};

/// Una capa de `podman image history --format json` (más nueva primero).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistoryEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub created: String,
    #[serde(default, rename = "CreatedBy")]
    pub created_by: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub comment: String,
}

/// Convierte el `CreatedBy` de una capa en una instrucción de Containerfile.
pub fn instruction(created_by: &str) -> String {
    let s = created_by.trim();
    // BuildKit añade este sufijo a las instrucciones.
    let s = s.strip_suffix("# buildkit").map(str::trim_end).unwrap_or(s);
    // Builds clásicos (docker build / buildah): "/bin/sh -c #(nop) CMD [...]".
    if let Some(rest) = s.split_once("#(nop)").map(|(_, r)| r) {
        return rest.trim().to_string();
    }
    // "|2 ARG1=a ARG2=b /bin/sh -c ..." → RUN con los ARG de esa capa.
    let s = match s.strip_prefix('|') {
        Some(rest) => rest.split_once(' ').map(|(_, r)| r).unwrap_or(rest),
        None => s,
    };
    let shell = s.find("/bin/sh -c ").map(|i| (i, &s[i + "/bin/sh -c ".len()..]));
    match shell {
        // "RUN /bin/sh -c cmd" (BuildKit) o "/bin/sh -c cmd" (clásico).
        Some((i, cmd)) if i == 0 || s[..i].trim() == "RUN" || is_arg_prefix(&s[..i]) => {
            format!("RUN {}", cmd.trim())
        }
        _ => s.to_string(),
    }
}

/// `ARG=valor ...` delante de un RUN en el historial clásico.
fn is_arg_prefix(p: &str) -> bool {
    let p = p.trim();
    !p.is_empty() && p.split_whitespace().all(|w| w.contains('='))
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut n = bytes as f64;
    let mut i = 0;
    while n >= 1000.0 && i < UNITS.len() - 1 {
        n /= 1000.0;
        i += 1;
    }
    if i == 0 { format!("{bytes} B") } else { format!("{n:.1} {}", UNITS[i]) }
}

/// Un ID completo (`sha256:` + 64 hex) se muestra con 12 caracteres, como `podman images`.
fn short_ref(image: &str) -> &str {
    let id = image.strip_prefix("sha256:").unwrap_or(image);
    if id.len() == 64 && id.chars().all(|c| c.is_ascii_hexdigit()) { &id[..12] } else { image }
}

/// Containerfile de la capa más antigua a la más nueva, con el tamaño de cada capa.
pub fn reconstruct(image: &str, history: &[HistoryEntry]) -> String {
    let image = short_ref(image);
    let mut out = format!(
        "# Containerfile reconstruido a partir del historial de {image}.\n\
         # Es aproximado: COPY/ADD no incluyen los archivos originales y\n\
         # las capas de la imagen base aparecen como instrucciones propias.\n"
    );
    for layer in history.iter().rev() {
        let ins = instruction(&layer.created_by);
        if ins.is_empty() {
            continue;
        }
        out.push('\n');
        if layer.size > 0 {
            out.push_str(&format!("# capa de {}\n", size(layer.size)));
        }
        out.push_str(&ins);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buildkit_instructions() {
        assert_eq!(instruction(r#"CMD ["/bin/sh"]"#), r#"CMD ["/bin/sh"]"#);
        assert_eq!(instruction("ADD alpine-minirootfs.tar.gz / # buildkit"), "ADD alpine-minirootfs.tar.gz /");
        assert_eq!(instruction("RUN /bin/sh -c apk add curl # buildkit"), "RUN apk add curl");
    }

    #[test]
    fn classic_instructions() {
        assert_eq!(instruction(r#"/bin/sh -c #(nop)  CMD ["nginx" "-g"]"#), r#"CMD ["nginx" "-g"]"#);
        assert_eq!(instruction("/bin/sh -c #(nop) ENV FOO=bar"), "ENV FOO=bar");
        assert_eq!(instruction("/bin/sh -c apt-get update"), "RUN apt-get update");
        assert_eq!(instruction("|1 VERSION=2 /bin/sh -c make install"), "RUN make install");
    }

    #[test]
    fn keeps_unknown_text() {
        assert_eq!(instruction("COPY file:abc in /etc/"), "COPY file:abc in /etc/");
        assert_eq!(instruction("echo /bin/sh -c x"), "echo /bin/sh -c x");
        assert_eq!(instruction(""), "");
    }

    #[test]
    fn shortens_full_ids() {
        let id = "846446f1570e732233d3026bfa80b922f2b2dee4a2bc9f0bf57825171ef9bd49";
        assert_eq!(short_ref(id), "846446f1570e");
        assert_eq!(short_ref(&format!("sha256:{id}")), "846446f1570e");
        assert_eq!(short_ref("alpine:latest"), "alpine:latest");
    }

    #[test]
    fn reconstructs_oldest_first() {
        // Salida real de `podman image history` para alpine.
        let j = r#"[{"id":"846446f1","created":"2026-12-16T01:13:48Z","CreatedBy":"CMD [\"/bin/sh\"]","tags":["docker.io/library/alpine:latest"],"size":0,"comment":"buildkit.dockerfile.v0"},{"id":"<missing>","created":"2026-12-16T01:13:48Z","CreatedBy":"ADD alpine-minirootfs-3.25.1-x86_64.tar.gz / # buildkit","size":8749568,"comment":"buildkit.dockerfile.v0"}]"#;
        let h: Vec<HistoryEntry> = serde_json::from_str(j).unwrap();
        let cf = reconstruct("alpine", &h);
        let add = cf.find("ADD alpine-minirootfs").unwrap();
        let cmd = cf.find(r#"CMD ["/bin/sh"]"#).unwrap();
        assert!(add < cmd);
        assert!(cf.contains("# capa de 8.7 MB\nADD"));
    }
}
