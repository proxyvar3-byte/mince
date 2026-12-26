use sha1::{Digest, Sha1};
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Emitter};
use tokio::{fs, sync::Semaphore, task::JoinSet};

pub struct Job { pub url: String, pub path: PathBuf, pub sha1: Option<String> }

fn matches(data: &[u8], sha1: &Option<String>) -> bool {
    sha1.as_ref().is_none_or(|want| {
        let got: String = Sha1::digest(data).iter().map(|b| format!("{b:02x}")).collect();
        &got == want
    })
}

/// ერთი ფაილი: არსებულს ტოვებს, ახალს ამოწმებს SHA-1-ით
async fn one(http: reqwest::Client, job: Job) -> Result<(), String> {
    if let Ok(old) = fs::read(&job.path).await {
        if matches(&old, &job.sha1) { return Ok(()); }
    }
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", job.url);
    let data = http.get(&job.url).send().await.and_then(|r| r.error_for_status())
        .map_err(|e| err(&e))?.bytes().await.map_err(|e| err(&e))?;
    if !matches(&data, &job.sha1) { return Err(err(&"SHA-1 არ ემთხვევა")); }
    fs::create_dir_all(job.path.parent().ok_or("არასწორი გზა")?).await.map_err(|e| err(&e))?;
    // .part -> rename, რომ ნახევრად ჩამოტვირთული ფაილი არ დარჩეს
    let mut part = job.path.clone().into_os_string();
    part.push(".part");
    fs::write(&part, &data).await.map_err(|e| err(&e))?;
    fs::rename(&part, &job.path).await.map_err(|e| err(&e))
}

/// მაქსიმუმ 16 პარალელური ჩამოტვირთვა, პროგრესი ფრონტენდში
pub async fn all(app: &AppHandle, http: &reqwest::Client, jobs: Vec<Job>) -> Result<(), String> {
    let (total, limit) = (jobs.len(), Arc::new(Semaphore::new(16)));
    let mut set = JoinSet::new();
    for job in jobs {
        let permit = limit.clone().acquire_owned().await.map_err(|e| e.to_string())?;
        let http = http.clone();
        set.spawn(async move { let _p = permit; one(http, job).await });
    }
    let mut done = 0;
    while let Some(res) = set.join_next().await {
        res.map_err(|e| e.to_string())??;
        done += 1;
        if done % 25 == 0 || done == total {
            let _ = app.emit("progress", format!("ჩამოტვირთვა: {done}/{total}"));
        }
    }
    Ok(())
}
