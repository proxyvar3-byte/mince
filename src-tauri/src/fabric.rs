use serde::Deserialize;

#[derive(Deserialize)]
struct Entry { loader: Loader }
#[derive(Deserialize)]
struct Loader { version: String, stable: bool }

/// უახლესი სტაბილური Fabric Loader მოცემული ვერსიისთვის
pub async fn latest_loader(http: &reqwest::Client, game: &str) -> Result<String, String> {
    let url = format!("https://meta.fabricmc.net/v2/versions/loader/{game}");
    let list: Vec<Entry> = http.get(url).send().await
        .and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?
        .json().await.map_err(|e| e.to_string())?;
    list.into_iter().find(|e| e.loader.stable).map(|e| e.loader.version)
        .ok_or_else(|| format!("Fabric ჯერ არ უჭერს მხარს ვერსიას {game}"))
}

/// Fabric-ის გაშვების პროფილი (mainClass, ბიბლიოთეკები, არგუმენტები)
pub async fn profile(http: &reqwest::Client, game: &str) -> Result<serde_json::Value, String> {
    let loader = latest_loader(http, game).await?;
    let url = format!("https://meta.fabricmc.net/v2/versions/loader/{game}/{loader}/profile/json");
    http.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?
        .json().await.map_err(|e| e.to_string())
}
