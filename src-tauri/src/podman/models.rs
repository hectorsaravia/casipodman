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
    fn parses_image_and_volume() {
        let i: Vec<ImageSummary> = serde_json::from_str(r#"[{"Id":"i","RepoTags":null,"Size":5,"Created":1}]"#).unwrap();
        assert_eq!(i[0].size, 5);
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
