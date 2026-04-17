pub mod analysis;
pub mod ai;
pub mod domain;
pub mod error;
pub mod github;
pub mod search;
pub mod storage;
pub mod tasks;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_opener::init())
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
