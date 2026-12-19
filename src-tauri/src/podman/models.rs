use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PortMapping {
    #[serde(default)]
    pub host_ip: String,
    #[serde(default)]
    pub container_port: u32,
    #[serde(default)]
    pub host_port: u32,
    #[serde(default)]
    pub protocol: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct ContainerSummary {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub names: Option<Vec<String>>,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub ports: Option<Vec<PortMapping>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct ImageSummary {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub repo_tags: Option<Vec<String>>,
    #[serde(default)]
    pub size: i64,
    #[serde(default)]
    pub created: i64,
    /// Contenedores (en cualquier estado) que usan la imagen.
    #[serde(default)]
    pub containers: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct VolumeSummary {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub driver: String,
    #[serde(default)]
    pub mountpoint: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct SearchResult {
    #[serde(default)]
    pub index: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub stars: i64,
    /// podman devuelve "[OK]" o "".
    #[serde(default)]
    pub official: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    pub version: String,
}

/// Una muestra de `podman stats` (ver `STATS_TEMPLATE`). Contadores en crudo:
/// bytes acumulados para red y disco, CPU en porcentaje.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct StatsSample {
    /// Milisegundos desde la época Unix, puesto al recibir la línea.
    pub ts: u64,
    pub cpu: f64,
    pub mem_usage: u64,
    pub mem_limit: u64,
    /// Suma de todas las interfaces de red.
    pub net_in: u64,
    pub net_out: u64,
    pub block_in: u64,
    pub block_out: u64,
    pub pids: u64,
}

/// La línea tal como la imprime la plantilla; la red llega por interfaz.
#[derive(Deserialize)]
struct RawStats {
    cpu: f64,
    mem_usage: u64,
    mem_limit: u64,
    #[serde(default)]
    net: Option<HashMap<String, RawNetStats>>,
    block_in: u64,
    block_out: u64,
    pids: u64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawNetStats {
    #[serde(alias = "RxBytes")]
    rx_bytes: u64,
    #[serde(alias = "TxBytes")]
    tx_bytes: u64,
}

impl StatsSample {
    /// Interpreta una línea de salida; `None` si no es una muestra (cabeceras, vacías…).
    pub fn parse_line(line: &str) -> Option<Self> {
        let line = line.trim();
        if !line.starts_with('{') {
            return None;
        }
        let raw: RawStats = serde_json::from_str(line).ok()?;
        let net = raw.net.unwrap_or_default();
        Some(Self {
            ts: 0,
            cpu: raw.cpu,
            mem_usage: raw.mem_usage,
            mem_limit: raw.mem_limit,
            net_in: net.values().map(|n| n.rx_bytes).sum(),
            net_out: net.values().map(|n| n.tx_bytes).sum(),
            block_in: raw.block_in,
            block_out: raw.block_out,
            pids: raw.pids,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_container() {
        let j = r#"[{"Id":"abc","Names":["web"],"Image":"nginx","State":"running","Status":"Up 1m","Created":1700000000,"Ports":[{"host_ip":"","container_port":80,"host_port":8080,"protocol":"tcp"}]},{"Id":"d","Names":null,"Ports":null}]"#;
        let v: Vec<ContainerSummary> = serde_json::from_str(j).unwrap();
        assert_eq!(v[0].names.as_ref().unwrap()[0], "web");
        assert_eq!(v[0].ports.as_ref().unwrap()[0].host_port, 8080);
        assert!(v[1].names.is_none());
    }

    #[test]
    fn parses_stats_line() {
        // Go imprime floats pequeños en notación científica.
        let l = r#"{"cpu":1.5e-05,"mem_usage":1048576,"mem_limit":8589934592,"net":{"eth0":{"RxBytes":10,"TxBytes":20,"RxPackets":1},"eth1":{"RxBytes":5,"TxBytes":1}},"block_in":0,"block_out":4096,"pids":3}"#;
        let s = StatsSample::parse_line(l).unwrap();
        assert_eq!(s.mem_usage, 1_048_576);
        assert_eq!((s.net_in, s.net_out), (15, 21));
        assert_eq!(s.pids, 3);
        assert!(s.cpu > 0.0);
        // Sin red (p. ej. --network none) el mapa llega como null.
        let l = r#"{"cpu":0,"mem_usage":1,"mem_limit":2,"net":null,"block_in":0,"block_out":0,"pids":1}"#;
        assert_eq!(StatsSample::parse_line(l).unwrap().net_in, 0);
        assert!(StatsSample::parse_line("ID NAME CPU %").is_none());
        assert!(StatsSample::parse_line("").is_none());
        assert!(StatsSample::parse_line(r#"{"cpu":NaN}"#).is_none());
    }

    #[test]
    fn parses_real_podman_stats_output() {
        // Salida real de podman 6.2.1 con STATS_TEMPLATE (contenedor alpine).
        let l = r#"{"cpu":4.790712846677754,"mem_usage":2056192,"mem_limit":16729772032,"net":{"eth0":{"RxBytes":198,"RxDropped":0,"RxErrors":0,"RxPackets":3,"TxBytes":542,"TxDropped":0,"TxErrors":0,"TxPackets":7}},"block_in":0,"block_out":0,"pids":2}"#;
        let s = StatsSample::parse_line(l).unwrap();
        assert!((s.cpu - 4.79).abs() < 0.01);
        assert_eq!((s.mem_usage, s.mem_limit), (2_056_192, 16_729_772_032));
        assert_eq!((s.net_in, s.net_out), (198, 542));
        assert_eq!(s.pids, 2);
    }

    #[test]
    fn parses_podman_images_with_containers() {
        // Formato de `podman images --format json` (podman 4/5).
        let json = r#"[{
            "Id": "9c7a54a9a43cca047013b82af109fe963fde787f63f9e016fdc3384500c2823d",
            "ParentId": "",
            "RepoTags": ["docker.io/library/alpine:latest", "localhost/mi-alpine:1"],
            "RepoDigests": ["docker.io/library/alpine@sha256:77726ef6b57ddf65bb551896826ec38bc3e53f75cdde31354fbffb4f25238ebd"],
            "Size": 8077462,
            "SharedSize": 0,
            "VirtualSize": 8077462,
            "Labels": null,
            "Containers": 2,
            "Names": ["docker.io/library/alpine:latest", "localhost/mi-alpine:1"],
            "Digest": "sha256:77726ef6b57ddf65bb551896826ec38bc3e53f75cdde31354fbffb4f25238ebd",
            "History": ["docker.io/library/alpine:latest"],
            "Created": 1718812800,
            "CreatedAt": "2024-06-19T16:00:00Z"
        }]"#;
        let i: Vec<ImageSummary> = serde_json::from_str(json).unwrap();
        assert_eq!(i[0].containers, 2);
        assert_eq!(i[0].repo_tags.as_deref().map(<[String]>::len), Some(2));
    }

    #[test]
    fn parses_image_and_volume() {
        let i: Vec<ImageSummary> = serde_json::from_str(r#"[{"Id":"i","RepoTags":null,"Size":5,"Created":1}]"#).unwrap();
        assert_eq!(i[0].size, 5);
        assert_eq!(i[0].containers, 0);
        let v: Vec<VolumeSummary> = serde_json::from_str(r#"[{"Name":"v","Driver":"local","Mountpoint":"/x","CreatedAt":"t"}]"#).unwrap();
        assert_eq!(v[0].name, "v");
    }

    #[test]
    fn parses_search() {
        let s: Vec<SearchResult> = serde_json::from_str(
            r#"[{"Index":"docker.io","Name":"docker.io/library/nginx","Description":"Official","Stars":20000,"Official":"[OK]","Automated":"","Tag":""}]"#,
        )
        .unwrap();
        assert_eq!(s[0].stars, 20000);
        assert_eq!(s[0].official, "[OK]");
    }
}
