use crate::{launch, mods, mojang, offline};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

type Http<'a> = State<'a, reqwest::Client>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings { username: String, version: String, fabric: bool, ram_mb: u32, java: String }

#[tauri::command]
pub async fn list_versions(http: Http<'_>) -> Result<Vec<mojang::Version>, String> {
    mojang::releases(&http).await.map_err(|e| #[tauri::command]
pub async fn play(app: AppHandle, http: Http<'_>, settings: Settings) -> Result<String, String> {
    let s = settings;
    offline::validate(&s.username)?;
    if !(1024..=16384).contains(&s.ram_mb) { return Err("RAM: 1-16 GB".into()); }
    let versions = mojang::releases(&http).await.map_err(|e| e.to_string())?;
    let v = versions.iter().find(|v| v.id == s.version).ok_or("ვერსია ვერ მოიძებნა")?;
    let java = if s.java.is_empty() { "java".into() } else { s.java };
    launch::run(&app, &http, &v.url, launch::Options {
        username: s.username, version: s.version, fabric: s.fabric, ram_mb: s.ram_mb, java,
    }).await?;
    Ok("თამაში გაშვებულია".into())
}

#[tauri::command]
pub async fn list_mods(app: AppHandle, version: String) -> Result<Vec<String>, String> {
    mods::list(&mods::dir(&app, &version).await?).await
}

/// აკოპირებს ფანჯარაში ჩაგდებულ .jar ფაილებს
#[tauri::command]
pub async fn add_mods(app: AppHandle, version: String, paths: Vec<PathBuf>) -> Result<(), String> {
    let dir = mods::dir(&app, &version).await?;
    for p in paths.iter().filter(|p| p.extension().is_some_and(|e| e == "jar")) {
        if let Some(name) = p.file_name() {
            tokio::fs::copy(p, dir.join(name)).await.map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn remove_mod(app: AppHandle, version: String, name: String) -> Result<(), String> {
    // მხოლოდ ფაილის სახელი, გზის გარეშე
    if Path::new(&name).file_name() != Some(name.as_ref()) { return Err("არასწორი სახელი".into()); }
    let dir = mods::dir(&app, &version).await?;
    tokio::fs::remove_file(dir.join(name)).await.map_err(|e| e.to_string())
}
