// Windows-ის release-ში კონსოლის ფანჯარა არ გამოჩნდეს
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod download; // პარალელური ჩამოტვირთვა
mod launch; // Java პროცესის გაშვება
mod commands; // ფრონტენდიდან გამოსაძახებელი ფუნქციები
mod fabric; // Fabric Meta API
mod mojang; // Mojang-ის API
mod mods; // მოდების მართვა
mod offline; // ოფლაინ პროფილი

fn main() {
    tauri::Builder::default()
        // ერთი HTTP კლიენტი მთელი აპისთვის (კავშირების ხელახლა გამოყენება)
        .manage(reqwest::Client::new())
        .invoke_handler(tauri::generate_handler![
            commands::list_versions,
            commands::play,
            commands::list_mods,
            commands::add_mods,
            commands::remove_mod
        ])
        .run(tauri::generate_context!())
        .expect("Tauri ვერ გაეშვა");
}
