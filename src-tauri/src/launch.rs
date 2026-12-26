use crate::{download::{self, Job}, fabric, mods, offline};
use serde_json::Value;
use std::{path::{Path, PathBuf}, process::Stdio, time::Duration};
use tauri::{AppHandle, Emitter, Manager};
use tokio::{fs, process::Command};

async fn json(http: &reqwest::Client, url: &str) -> Result<Value, String> {
    let r = http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?;
    r.json().await.map_err(|e| e.to_string())
}

fn text(v: &Value) -> Result<String, String> {
    v.as_str().map(String::from).ok_or_else(|| "მეტამონაცემებში ველი აკლია".into())
}

/// Mojang-ის "rules": ბოლო დამთხვეული წესი იმარჯვებს
fn allowed(item: &Value) -> bool {
    let Some(rules) = item["rules"].as_array() else { return true };
    let os = if cfg!(target_os = "macos") { "osx" } else { std::env::consts::OS };
    let arch = match std::env::consts::ARCH { "aarch64" => "arm64", a => a };
    let mut ok = false;
    for r in rules {
        if r.get("features").is_none()
            && r["os"]["name"].as_str().is_none_or(|n| n == os)
            && r["os"]["arch"].as_str().is_none_or(|a| a == arch)
        { ok = r["action"] == "allow"; }
    }
    ok
}

/// არგუმენტების გაშლა და ${...} ცვლადების ჩასმა
fn args(list: &Value, vars: &[(&str, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for item in list.as_array().into_iter().flatten().filter(|i| allowed(i)) {
        let value = item.get("value").unwrap_or(item);
        let many = value.as_array().cloned().unwrap_or_else(|| vec![value.clone()]);
        for s in many.iter().filter_map(Value::as_str) {
            out.push(vars.iter().fold(s.to_string(), |s, (k, v)| s.replace(&format!("${{{k}}}"), v)));
        }
    }
    out
}

/// "group:artifact:version[:classifier]" -> Maven გზა
fn maven(name: &str) -> Result<String, String> {
    let p: Vec<&str> = name.split(':').collect();
    if p.len() < 3 { return Err(format!("არასწორი ბიბლიოთეკა: {name}")); }
    let tail = p.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Ok(format!("{}/{}/{}/{}-{}{tail}.jar", p[0].replace('.', "/"), p[1], p[2], p[1], p[2]))
}

async fn check_java(java: &str, need: u64) -> Result<(), String> {
    let out = Command::new(java).arg("-version").output().await
        .map_err(|_| format!("Java ვერ მოიძებნა. დააყენე Java {need}"))?;
    let s = String::from_utf8_lossy(&out.stderr);
    let major: u64 = s.split('"').nth(1).and_then(|v| v.split(['.', '-']).next())
        .and_then(|v| v.parse().ok()).unwrap_or(0);
    if major < need { return Err(format!("საჭიროა Java {need}, ნაპოვნია {major}")); }
    Ok(())
}

pub struct Options { pub username: String, pub version: String, pub fabric: bool, pub ram_mb: u32, pub java: String }

pub async fn run(app: &AppHandle, http: &reqwest::Client, url: &str, o: Options) -> Result<(), String> {
    let v = json(http, url).await?;
    if v.get("arguments").is_none() { return Err("ძველი ვერსია: აირჩიე 1.19 ან უფრო ახალი".into()); }
    check_java(&o.java, v["javaVersion"]["majorVersion"].as_u64().ok_or("Java-ს ვერსია უცნობია")?).await?;

    let root: PathBuf = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let (libs, assets) = (root.join("libraries"), root.join("assets"));
    let game = if o.fabric {
        mods::dir(app, &o.version).await?.parent().ok_or("არასწორი გზა")?.to_path_buf()
    } else {
        root.join("instances").join(format!("vanilla-{}", o.version))
    };
    let natives = game.join("natives");
    fs::create_dir_all(&natives).await.map_err(|e| e.to_string())?;

    let mut jobs = Vec::new();
    let mut classpath: Vec<PathBuf> = Vec::new();
    for lib in v["libraries"].as_array().into_iter().flatten().filter(|l| allowed(l)) {
        let a = &lib["downloads"]["artifact"];
        if a.is_null() { continue; }
        let path = libs.join(text(&a["path"])?);
        jobs.push(Job { url: text(&a["url"])?, path: path.clone(), sha1: a["sha1"].as_str().map(String::from) });
        classpath.push(path);
    }

    // Fabric პროფილი ემატება vanilla-ს თავზე
    let profile = if o.fabric { Some(fabric::profile(http, &o.version).await?) } else { None };
    if let Some(p) = &profile {
        for lib in p["libraries"].as_array().into_iter().flatten() {
            let rel = maven(&text(&lib["name"])?)?;
            let path = libs.join(&rel);
            let base = text(&lib["url"])?;
            jobs.push(Job { url: format!("{}/{rel}", base.trim_end_matches('/')), path: path.clone(), sha1: lib["sha1"].as_str().map(String::from) });
            classpath.push(path);
        }
    }

    let client = root.join("versions").join(&o.version).join("client.jar");
    let c = &v["downloads"]["client"];
    jobs.push(Job { url: text(&c["url"])?, path: client.clone(), sha1: Some(text(&c["sha1"])?) });
    classpath.push(client);

    // Assets
    let index_id = text(&v["assetIndex"]["id"])?;
    let index_path = assets.join("indexes").join(format!("{index_id}.json"));
    download::all(app, http, vec![Job { url: text(&v["assetIndex"]["url"])?, path: index_path.clone(), sha1: Some(text(&v["assetIndex"]["sha1"])?) }]).await?;
    let index: Value = serde_json::from_slice(&fs::read(&index_path).await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut seen = std::collections::HashSet::new();
    for obj in index["objects"].as_object().ok_or("ცარიელი asset index")?.values() {
        let hash = text(&obj["hash"])?;
        if hash.len() < 2 || !seen.insert(hash.clone()) { continue; }
        let rel = format!("{}/{hash}", &hash[..2]);
        jobs.push(Job { url: format!("https://resources.download.minecraft.net/{rel}"), path: assets.join("objects").join(&rel), sha1: Some(hash) });
    }
    download::all(app, http, jobs).await?;

    let s = |p: &Path| p.to_string_lossy().into_owned();
    let sep = if cfg!(windows) { ";" } else { ":" };
    let vars = [
        ("natives_directory", s(&natives)), ("launcher_name", "Launcher".into()), ("launcher_version", "0.1.0".into()),
        ("classpath", classpath.iter().map(|p| s(p)).collect::<Vec<_>>().join(sep)),
        ("auth_player_name", o.username.clone()), ("auth_uuid", offline::uuid(&o.username)),
        ("auth_access_token", "0".into()), ("clientid", "0".into()), ("auth_xuid", "0".into()),
        ("user_type", "legacy".into()), ("version_type", "release".into()), ("version_name", o.version.clone()),
        ("game_directory", s(&game)), ("assets_root", s(&assets)), ("assets_index_name", index_id),
    ];
    let mut cmd = vec![format!("-Xmx{}M", o.ram_mb)];
    cmd.extend(args(&v["arguments"]["jvm"], &vars));
    let mut main_class = text(&v["mainClass"])?;
    if let Some(p) = &profile {
        cmd.extend(args(&p["arguments"]["jvm"], &vars));
        main_class = text(&p["mainClass"])?;
    }
    cmd.push(main_class);
    cmd.extend(args(&v["arguments"]["game"], &vars));
    if let Some(p) = &profile { cmd.extend(args(&p["arguments"]["game"], &vars)); }

    let _ = app.emit("progress", "ეშვება...");
    let log_path = game.join("launcher-game.log");
    let log = std::fs::File::create(&log_path).map_err(|e| e.to_string())?;
    let mut child = Command::new(&o.java).args(cmd).current_dir(&game)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?).stderr(log)
        .spawn().map_err(|e| e.to_string())?;
    // თუ მაშინვე გაითიშა, მომხმარებელს ვაჩვენოთ ლოგის გზა
    tokio::time::sleep(Duration::from_secs(5)).await;
    match child.try_wait().map_err(|e| e.to_string())? {
        Some(st) if !st.success() => Err(format!("თამაში გაითიშა. ლოგი: {}", s(&log_path))),
        _ => Ok(()),
    }
}
