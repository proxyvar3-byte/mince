use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tokio::fs;

/// თითო ვერსიას თავისი mods საქაღალდე აქვს (იქმნება ავტომატურად)
pub async fn dir(app: &AppHandle, version: &str) -> Result<PathBuf, String> {
    // ვერსია გზის ნაწილია, ამიტომ ".." და "/" არ დაიშვება
    if version.contains("..") || !version.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)) {
        return Err("არასწორი ვერსია".into());
    }
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let dir = base.join("instances").join(format!("fabric-{version}")).join("mods");
    fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    Ok(dir)
}

pub async fn list(dir: &Path) -> Result<Vec<String>, String> {
    let mut rd = fs::read_dir(dir).await.map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    while let Some(f) = rd.next_entry().await.map_err(|e| e.to_string())? {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.ends_with(".jar") { out.push(name); }
    }
    out.sort();
    Ok(out)
}
