use serde::Serialize;
use sysinfo::{System,Disks};
use tauri::{AppHandle,Manager};
use std::sync::Mutex;
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Snapshot{cpu:f32,memory_used:u64,memory_total:u64,swap_used:u64,swap_total:u64,os:String,hostname:String,arch:String,uptime:u64,disks:Vec<Disk>,processes:Vec<Process>}
#[derive(Serialize)]
struct Disk{mount:String,name:String,total:u64,available:u64}
#[derive(Serialize)]
struct Process{pid:u32,name:String,cpu:f32,memory:u64}
pub struct Monitor{sys:System}
impl Monitor{pub fn new()->Self{Self{sys:System::new_all()}} fn sample(&mut self)->Snapshot{
 self.sys.refresh_all();
 let mut processes:Vec<_>=self.sys.processes().iter().map(|(pid,p)|Process{pid:pid.as_u32(),name:p.name().to_string_lossy().into_owned(),cpu:p.cpu_usage(),memory:p.memory()}).collect();
 processes.sort_by(|a,b|b.cpu.total_cmp(&a.cpu));processes.truncate(100);
 let disks=Disks::new_with_refreshed_list().iter().map(|d|Disk{mount:d.mount_point().display().to_string(),name:d.name().to_string_lossy().into_owned(),total:d.total_space(),available:d.available_space()}).collect();
 Snapshot{cpu:self.sys.global_cpu_usage(),memory_used:self.sys.used_memory(),memory_total:self.sys.total_memory(),swap_used:self.sys.used_swap(),swap_total:self.sys.total_swap(),os:System::long_os_version().unwrap_or_default(),hostname:System::host_name().unwrap_or_default(),arch:std::env::consts::ARCH.into(),uptime:System::uptime(),disks,processes}
}}
#[tauri::command]
pub async fn snapshot(app:AppHandle)->Result<Snapshot,String>{tauri::async_runtime::spawn_blocking(move||{let state=app.state::<Mutex<Monitor>>();let mut monitor=state.lock().map_err(|e|e.to_string())?;Ok(monitor.sample())}).await.map_err(|e|e.to_string())?}
