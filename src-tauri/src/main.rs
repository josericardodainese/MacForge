mod scan;
mod development;
mod guard;
mod ai;
mod system;
use std::sync::Mutex;
use tauri::Manager;
fn main(){
 tauri::Builder::default().plugin(tauri_plugin_notification::init()).setup(|app|{
  let home=app.path().home_dir()?.canonicalize()?;
  app.manage(scan::Engine::new(home));
  app.manage(Mutex::new(system::Monitor::new()));
  Ok(())
 }).invoke_handler(tauri::generate_handler![scan::scan_mac,scan::cancel_scan,scan::trash_selected,scan::reveal_item,system::snapshot,ai::ai_list_models,ai::ai_settings,ai::ai_save,ai::ai_remove,ai::ai_test,ai::ai_preview,ai::ai_analyze]).run(tauri::generate_context!()).expect("MacForge failed");
}
