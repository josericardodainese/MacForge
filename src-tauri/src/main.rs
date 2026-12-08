mod scan;
mod development;
mod guard;
mod ai;
mod system;
use tauri::{Manager,WindowEvent,RunEvent,menu::{Menu,MenuItem,PredefinedMenuItem},tray::TrayIconBuilder};
fn show_main(app:&tauri::AppHandle){
 if let Some(window)=app.get_webview_window("main"){
  // Keep the activation policy stable for the entire app lifetime.
  #[cfg(target_os="macos")]
  let _=app.show();
  let _=window.show();let _=window.unminimize();let _=window.set_focus();
 }
}
fn main(){
 let app=tauri::Builder::default().plugin(tauri_plugin_notification::init()).setup(|app|{
  #[cfg(target_os="macos")]
  app.set_activation_policy(tauri::ActivationPolicy::Regular);
  let home=app.path().home_dir()?.canonicalize()?;
  app.manage(scan::Engine::new(home));
  app.manage(system::BackgroundMonitor::new());
  let open=MenuItem::with_id(app,"macforge_open","Abrir MacForge",true,None::<&str>)?;
  let quit=MenuItem::with_id(app,"macforge_quit","Encerrar MacForge",true,None::<&str>)?;
  let sep=PredefinedMenuItem::separator(app)?;
  let menu=Menu::with_items(app,&[&open,&sep,&quit])?;
  let mut tray=TrayIconBuilder::with_id("macforge-tray").menu(&menu).tooltip("MacForge — monitoramento local").show_menu_on_left_click(true);
  if let Some(icon)=app.default_window_icon(){tray=tray.icon(icon.clone());}else{tray=tray.title("MacForge");}
  tray.on_menu_event(|app,event|match event.id.as_ref(){
   "macforge_open"=>show_main(app),
   "macforge_quit"=>app.exit(0),
   _=>{}
  }).build(app)?;
  system::start_background(app.handle().clone())?;
  Ok(())
 }).on_window_event(|window,event|{
  if window.label()=="main"{
   if let WindowEvent::CloseRequested{api,..}=event{
    // The native close request is the only automatic hide trigger.
    // Never hide on Focused(false) or change the activation policy at runtime.
    api.prevent_close();
    if let Err(error)=window.hide(){eprintln!("MacForge close-to-tray: {error}");}
   }
  }
 }).invoke_handler(tauri::generate_handler![scan::scan_mac,scan::cancel_scan,scan::optimize_memory,scan::trash_selected,scan::reveal_item,system::snapshot,system::set_memory_alerts,ai::ai_list_models,ai::ai_settings,ai::ai_save,ai::ai_remove,ai::ai_test,ai::ai_preview,ai::ai_analyze]).build(tauri::generate_context!()).expect("MacForge failed");
 app.run(|app,event|match event{
  #[cfg(target_os="macos")]
  RunEvent::Reopen{has_visible_windows:false,..}=>show_main(app),
  RunEvent::Exit=>app.state::<system::BackgroundMonitor>().stop(),
  _=>{}
 });
}
