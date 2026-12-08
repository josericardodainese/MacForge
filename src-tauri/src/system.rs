use serde::Serialize;
use sysinfo::{System,Disks};
use tauri::{AppHandle,Manager};
use std::{sync::Mutex,collections::{HashMap,VecDeque},time::{Instant,Duration},process::Command};
#[derive(Clone,Copy,Debug,Serialize,PartialEq,Eq)]
#[serde(rename_all="lowercase")]
enum Pressure{Normal,Warning,Critical,Unknown}
fn decode_pressure(raw:&str)->Pressure{match raw.trim(){"1"=>Pressure::Normal,"2"=>Pressure::Warning,"4"=>Pressure::Critical,_=>Pressure::Unknown}}
fn memory_pressure()->Pressure{
 // Read-only XNU pressure level. Do not infer pressure from RAM occupancy.
 match Command::new("/usr/sbin/sysctl").args(["-n","kern.memorystatus_vm_pressure_level"]).output(){
  Ok(out) if out.status.success()=>decode_pressure(&String::from_utf8_lossy(&out.stdout)),
  _=>Pressure::Unknown
 }
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
struct MemoryGroup {id:u32,name:String,memory:u64,process_count:usize,growth_bytes:Option<i64>,growth_seconds:Option<u64>}
struct Track{id:u32,samples:VecDeque<(Instant,u64)>}
#[derive(Default)]
struct MemoryTracker{tracks:HashMap<String,Track>,next_id:u32}
impl MemoryTracker{
 fn sample(&mut self,sys:&System,now:Instant)->Vec<MemoryGroup>{
  let mut groups:HashMap<String,(String,u64,usize)>=HashMap::new();
  for p in sys.processes().values(){
   // Group helpers inside the outermost .app. Other processes use executable
   // identity, or PID/start time if the executable is unavailable.
   let bundle=p.exe().and_then(|exe|exe.ancestors().filter(|a|a.extension().is_some_and(|s|s=="app")).last());
   let (key,name)=if let Some(bundle)=bundle{
    (format!("app:{}",bundle.display()),bundle.file_stem().unwrap_or_default().to_string_lossy().into_owned())
   }else if let Some(exe)=p.exe().filter(|p|!p.as_os_str().is_empty()){
    (format!("exe:{}",exe.display()),p.name().to_string_lossy().into_owned())
   }else{
    (format!("pid:{}:{}",p.pid().as_u32(),p.start_time()),p.name().to_string_lossy().into_owned())
   };
   let g=groups.entry(key).or_insert((name,0,0));g.1=g.1.saturating_add(p.memory());g.2+=1;
  }
  self.tracks.retain(|key,_|groups.contains_key(key));
  let mut result=Vec::with_capacity(groups.len());
  for (key,(name,memory,process_count)) in groups{
   if !self.tracks.contains_key(&key){
    self.next_id=self.next_id.wrapping_add(1);
    self.tracks.insert(key.clone(),Track{id:self.next_id,samples:VecDeque::new()});
   }
   let t=self.tracks.get_mut(&key).expect("track exists");
   while t.samples.front().is_some_and(|(at,_)|now.duration_since(*at)>Duration::from_secs(600)){t.samples.pop_front();}
   if t.samples.back().is_none_or(|(at,_)|now.duration_since(*at)>=Duration::from_secs(10)){t.samples.push_back((now,memory));}
   let growth=t.samples.front().and_then(|(at,previous)|{
    let seconds=now.duration_since(*at).as_secs();
    if seconds<60{None}else{Some(((memory as i128-*previous as i128).clamp(i64::MIN as i128,i64::MAX as i128) as i64,seconds))}
   });
   result.push(MemoryGroup{id:t.id,name,memory,process_count,growth_bytes:growth.map(|g|g.0),growth_seconds:growth.map(|g|g.1)});
  }
  result.sort_unstable_by(|a,b|b.memory.cmp(&a.memory).then(a.id.cmp(&b.id)));result.truncate(100);result
 }
}
#[cfg(test)]
mod memory_tests{
 use super::*;
 #[test]fn pressure_values(){assert_eq!(decode_pressure("1\n"),Pressure::Normal);assert_eq!(decode_pressure("2"),Pressure::Warning);assert_eq!(decode_pressure("4"),Pressure::Critical);assert_eq!(decode_pressure("0"),Pressure::Unknown);}
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Snapshot{cpu:f32,memory_used:u64,memory_total:u64,swap_used:u64,swap_total:u64,os:String,hostname:String,arch:String,uptime:u64,disks:Vec<Disk>,processes:Vec<Process>,memory_pressure:Pressure,memory_groups:Vec<MemoryGroup>}
#[derive(Serialize)]
struct Disk{mount:String,name:String,total:u64,available:u64}
#[derive(Serialize)]
struct Process{pid:u32,name:String,cpu:f32,memory:u64}
pub struct Monitor{sys:System,memory_tracker:MemoryTracker}
impl Monitor{pub fn new()->Self{Self{sys:System::new_all(),memory_tracker:MemoryTracker::default()}} fn sample(&mut self)->Snapshot{
 self.sys.refresh_all();
 let pressure=memory_pressure();let memory_groups=self.memory_tracker.sample(&self.sys,Instant::now());
 let mut processes:Vec<_>=self.sys.processes().iter().map(|(pid,p)|Process{pid:pid.as_u32(),name:p.name().to_string_lossy().into_owned(),cpu:p.cpu_usage(),memory:p.memory()}).collect();
 processes.sort_by(|a,b|b.cpu.total_cmp(&a.cpu));processes.truncate(100);
 let disks=Disks::new_with_refreshed_list().iter().map(|d|Disk{mount:d.mount_point().display().to_string(),name:d.name().to_string_lossy().into_owned(),total:d.total_space(),available:d.available_space()}).collect();
 Snapshot{cpu:self.sys.global_cpu_usage(),memory_used:self.sys.used_memory(),memory_total:self.sys.total_memory(),swap_used:self.sys.used_swap(),swap_total:self.sys.total_swap(),os:System::long_os_version().unwrap_or_default(),hostname:System::host_name().unwrap_or_default(),arch:std::env::consts::ARCH.into(),uptime:System::uptime(),disks,processes,memory_pressure:pressure,memory_groups}
}}
#[tauri::command]
pub async fn snapshot(app:AppHandle)->Result<Snapshot,String>{tauri::async_runtime::spawn_blocking(move||{let state=app.state::<Mutex<Monitor>>();let mut monitor=state.lock().map_err(|e|e.to_string())?;Ok(monitor.sample())}).await.map_err(|e|e.to_string())?}
