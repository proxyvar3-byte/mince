use serde::{Deserialize, Serialize};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Deserialize)]
struct Manifest { versions: Vec<Version> }

#[derive(Deserialize, Serialize)]
pub struct Version {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing)]
    pub url: String,
}

/// მხოლოდ ოფიციალური release ვერსიები
pub async fn releases(http: &reqwest::Client) -> Result<Vec<Version>, reqwest::Error> {
    let m: Manifest = http.get(MANIFEST).send().await?.error_for_status()?.json().await?;
    Ok(m.versions.into_iter().filter(|v| v.kind == "release").collect())
}

