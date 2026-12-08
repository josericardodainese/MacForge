use serde::Serialize;
use sysinfo::{System,Disks};
use tauri::{AppHandle,Manager};
use tauri_plugin_notification::NotificationExt;
use std::{sync::{Mutex,atomic::{AtomicBool,Ordering}},collections::{HashMap,VecDeque},time::{Instant,Duration},process::Command};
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
// vm_stat reports native page counters. These are not exact Activity Monitor totals.
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
struct VmMemory{wired:u64,compressed:u64,file_backed:u64,anonymous:u64,purgeable:u64,app_estimate:u64}
fn parse_vm_stat(raw:&str)->Option<VmMemory>{
 let page=raw.lines().next()?.split("page size of ").nth(1)?.split_whitespace().next()?.parse::<u64>().ok()?;
 if page==0||!page.is_power_of_two(){return None;}
 let values:HashMap<&str,u64>=raw.lines().filter_map(|line|{
  let (key,value)=line.split_once(':')?;Some((key.trim(),value.trim().trim_end_matches('.').parse().ok()?))
 }).collect();
 let get=|name:&str|values.get(name).and_then(|v|v.checked_mul(page));
 let wired=get("Pages wired down")?;let compressed=get("Pages occupied by compressor").or_else(||get("Pages used by VM compressor"))?;
 let file_backed=get("File-backed pages")?;let anonymous=get("Anonymous pages")?;let purgeable=get("Pages purgeable")?;
 Some(VmMemory{wired,compressed,file_backed,anonymous,purgeable,app_estimate:anonymous.saturating_sub(purgeable)})
}
fn vm_memory()->Option<VmMemory>{
 let out=Command::new("/usr/bin/vm_stat").output().ok()?;
 if !out.status.success(){return None;}
 parse_vm_stat(&String::from_utf8_lossy(&out.stdout))
}
#[cfg(target_os="macos")]
pub fn relieve_own_allocator()->u64{
 unsafe extern "C"{fn malloc_zone_pressure_relief(zone:*mut std::ffi::c_void,goal:usize)->usize;}
 // Null zone + zero goal: best effort for all malloc zones in THIS process.
 unsafe{malloc_zone_pressure_relief(std::ptr::null_mut(),0) as u64}
}
#[cfg(not(target_os="macos"))]
pub fn relieve_own_allocator()->u64{0}
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
struct HistoryPoint{epoch:u64,used:u64,swap:u64,pressure:Pressure}
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
struct MemoryGroup {id:u32,name:String,memory:u64,process_count:usize,growth_bytes:Option<i64>,growth_seconds:Option<u64>,long_growth_bytes:Option<i64>,long_growth_seconds:Option<u64>,cpu:f32,low_cpu_seconds:u64}
struct Track{id:u32,samples:VecDeque<(Instant,u64)>,long:VecDeque<(Instant,u64)>,quiet_since:Option<Instant>,last_sample:Instant}
#[derive(Default)]
struct MemoryTracker{tracks:HashMap<String,Track>,next_id:u32}
impl MemoryTracker{
 fn sample(&mut self,sys:&System,now:Instant)->Vec<MemoryGroup>{
  let mut groups:HashMap<String,(String,u64,usize,f32)>=HashMap::new();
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
   let g=groups.entry(key).or_insert((name,0,0,0.0));g.1=g.1.saturating_add(p.memory());g.2+=1;g.3+=p.cpu_usage();
  }
  self.tracks.retain(|key,_|groups.contains_key(key));
  let mut result=Vec::with_capacity(groups.len());
  for (key,(name,memory,process_count,cpu)) in groups{
   if !self.tracks.contains_key(&key){
    self.next_id=self.next_id.wrapping_add(1);
    self.tracks.insert(key.clone(),Track{id:self.next_id,samples:VecDeque::new(),long:VecDeque::new(),quiet_since:None,last_sample:now});
   }
   let t=self.tracks.get_mut(&key).expect("track exists");
   while t.samples.front().is_some_and(|(at,_)|now.duration_since(*at)>Duration::from_secs(600)){t.samples.pop_front();}
   if t.samples.back().is_none_or(|(at,_)|now.duration_since(*at)>=Duration::from_secs(10)){t.samples.push_back((now,memory));}
   let growth=t.samples.front().and_then(|(at,previous)|{
    let seconds=now.duration_since(*at).as_secs();
    if seconds<60{None}else{Some(((memory as i128-*previous as i128).clamp(i64::MIN as i128,i64::MAX as i128) as i64,seconds))}
   });
   if now.duration_since(t.last_sample)>Duration::from_secs(15){t.quiet_since=None;}
   t.last_sample=now;
   if cpu.is_finite()&&cpu<1.0{if t.quiet_since.is_none(){t.quiet_since=Some(now);}}else{t.quiet_since=None;}
   // Long-term history uses one sample per five minutes: at most 289 per running group.
   while t.long.front().is_some_and(|(at,_)|now.duration_since(*at)>Duration::from_secs(86400)){t.long.pop_front();}
   if t.long.back().is_none_or(|(at,_)|now.duration_since(*at)>=Duration::from_secs(300)){t.long.push_back((now,memory));}
   let long=t.long.front().and_then(|(at,previous)|{
    let seconds=now.duration_since(*at).as_secs();if seconds<1800{None}else{Some(((memory as i128-*previous as i128).clamp(i64::MIN as i128,i64::MAX as i128) as i64,seconds))}
   });
   result.push(MemoryGroup{id:t.id,name,memory,process_count,growth_bytes:growth.map(|g|g.0),growth_seconds:growth.map(|g|g.1),long_growth_bytes:long.map(|g|g.0),long_growth_seconds:long.map(|g|g.1),cpu,low_cpu_seconds:t.quiet_since.map(|at|now.duration_since(at).as_secs()).unwrap_or(0)});
  }
  result.sort_unstable_by(|a,b|b.memory.cmp(&a.memory).then(a.id.cmp(&b.id)));result.truncate(100);result
 }
}
#[cfg(test)]
mod memory_tests{
 use super::*;
 #[test]fn vm_stat_uses_native_page_size(){
  let raw="Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages wired down: 10.\nPages occupied by compressor: 5.\nFile-backed pages: 8.\nAnonymous pages: 20.\nPages purgeable: 2.\n";
  let m=parse_vm_stat(raw).unwrap();assert_eq!(m.wired,163840);assert_eq!(m.compressed,81920);assert_eq!(m.app_estimate,18*16384);assert!(parse_vm_stat("bad").is_none());
 }
 #[test]fn pressure_values(){assert_eq!(decode_pressure("1\n"),Pressure::Normal);assert_eq!(decode_pressure("2"),Pressure::Warning);assert_eq!(decode_pressure("4"),Pressure::Critical);assert_eq!(decode_pressure("0"),Pressure::Unknown);}
}
#[derive(Clone,Serialize)]
#[serde(rename_all="camelCase")]
pub struct Snapshot{cpu:f32,memory_used:u64,memory_total:u64,swap_used:u64,swap_total:u64,os:String,hostname:String,arch:String,uptime:u64,disks:Vec<Disk>,processes:Vec<Process>,memory_pressure:Pressure,memory_groups:Vec<MemoryGroup>,vm_memory:Option<VmMemory>,memory_history:Vec<HistoryPoint>,own_rss:Option<u64>}
#[derive(Clone,Serialize)]
struct Disk{mount:String,name:String,total:u64,available:u64}
#[derive(Clone,Serialize)]
struct Process{pid:u32,name:String,cpu:f32,memory:u64}
pub struct Monitor{sys:System,memory_tracker:MemoryTracker,vm:Option<VmMemory>,last_vm:Option<Instant>,history:VecDeque<HistoryPoint>,last_history:Option<Instant>}
impl Monitor{pub fn new()->Self{Self{sys:System::new_all(),memory_tracker:MemoryTracker::default(),vm:None,last_vm:None,history:VecDeque::new(),last_history:None}} fn sample(&mut self)->Snapshot{
 self.sys.refresh_all();
 let now=Instant::now();let pressure=memory_pressure();let memory_groups=self.memory_tracker.sample(&self.sys,now);
 if self.last_vm.is_none_or(|at|now.duration_since(at)>=Duration::from_secs(10)){self.vm=vm_memory();self.last_vm=Some(now);}
 let epoch=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
 while self.history.front().is_some_and(|p|epoch.saturating_sub(p.epoch)>86400){self.history.pop_front();}
 if self.last_history.is_none_or(|at|now.duration_since(at)>=Duration::from_secs(300)){
  self.history.push_back(HistoryPoint{epoch,used:self.sys.used_memory(),swap:self.sys.used_swap(),pressure});self.last_history=Some(now);
  while self.history.len()>289{self.history.pop_front();}
 }
 let own_rss=self.sys.process(sysinfo::Pid::from_u32(std::process::id())).map(|p|p.memory());
 let mut processes:Vec<_>=self.sys.processes().iter().map(|(pid,p)|Process{pid:pid.as_u32(),name:p.name().to_string_lossy().into_owned(),cpu:p.cpu_usage(),memory:p.memory()}).collect();
 processes.sort_by(|a,b|b.cpu.total_cmp(&a.cpu));processes.truncate(100);
 let disks=Disks::new_with_refreshed_list().iter().map(|d|Disk{mount:d.mount_point().display().to_string(),name:d.name().to_string_lossy().into_owned(),total:d.total_space(),available:d.available_space()}).collect();
 Snapshot{cpu:self.sys.global_cpu_usage(),memory_used:self.sys.used_memory(),memory_total:self.sys.total_memory(),swap_used:self.sys.used_swap(),swap_total:self.sys.total_swap(),os:System::long_os_version().unwrap_or_default(),hostname:System::host_name().unwrap_or_default(),arch:std::env::consts::ARCH.into(),uptime:System::uptime(),disks,processes,memory_pressure:pressure,memory_groups,vm_memory:self.vm.clone(),memory_history:self.history.iter().cloned().collect(),own_rss}
}}
// A single native producer keeps the memory history alive while WebKit is hidden.
pub struct BackgroundMonitor{
 latest:Mutex<Option<Snapshot>>,
 alerts:AtomicBool,
 stopping:AtomicBool,
}
impl BackgroundMonitor{
 pub fn new()->Self{Self{latest:Mutex::new(None),alerts:AtomicBool::new(false),stopping:AtomicBool::new(false)}}
 pub fn stop(&self){self.stopping.store(true,Ordering::Release);}
}
struct AlertTracker{level:Pressure,since:Instant,last_sample:Instant,last_alert:Option<Instant>,notified:Option<Pressure>}
impl AlertTracker{
 fn new(now:Instant)->Self{Self{level:Pressure::Unknown,since:now,last_sample:now,last_alert:None,notified:None}}
 fn update(&mut self,pressure:Pressure,now:Instant)->bool{
  if now.duration_since(self.last_sample)>Duration::from_secs(15){self.level=Pressure::Unknown;self.notified=None;}
  self.last_sample=now;
  if matches!(pressure,Pressure::Normal|Pressure::Unknown){self.level=pressure;self.since=now;self.notified=None;return false;}
  if self.level!=pressure{self.level=pressure;self.since=now;}
  let sustained=now.duration_since(self.since)>=Duration::from_secs(if pressure==Pressure::Critical{5}else{30});
  let escalation=pressure==Pressure::Critical&&self.notified!=Some(Pressure::Critical);
  let interval=self.last_alert.is_none_or(|at|now.duration_since(at)>=Duration::from_secs(300));
  if sustained&&(escalation||(interval&&self.notified!=Some(pressure))){self.last_alert=Some(now);self.notified=Some(pressure);true}else{false}
 }
}
pub fn start_background(app:AppHandle)->std::io::Result<()>{
 std::thread::Builder::new().name("macforge-monitor".into()).spawn(move||{
  let mut monitor=Monitor::new();
  let mut alerts=AlertTracker::new(Instant::now());
  let mut previously_enabled=false;
  let mut last_relief:Option<Instant>=None;
  loop{
   let state=app.state::<BackgroundMonitor>();
   if state.stopping.load(Ordering::Acquire){break;}
   let sample=monitor.sample();
   if state.stopping.load(Ordering::Acquire){break;}
   let enabled=state.alerts.load(Ordering::Acquire);
   let now=Instant::now();
   // Automatic self-only relief never discards a scan, closes apps or purges system caches.
   if matches!(sample.memory_pressure,Pressure::Warning|Pressure::Critical)&&last_relief.is_none_or(|at|now.duration_since(at)>=Duration::from_secs(60)){
    app.state::<crate::scan::Engine>().trim_cache();relieve_own_allocator();last_relief=Some(now);
   }
   if enabled!=previously_enabled{alerts=AlertTracker::new(now);previously_enabled=enabled;}
   if enabled&&alerts.update(sample.memory_pressure,now)&&state.alerts.load(Ordering::Acquire){
    let pressure=if sample.memory_pressure==Pressure::Critical{"crítica"}else{"elevada"};
    let largest=sample.memory_groups.iter().take(3).map(|g|format!("{} ({:.1} GiB)",g.name,g.memory as f64/1073741824.0)).collect::<Vec<_>>().join(", ");
    let body=format!("Revise os aplicativos com maior consumo: {largest}. Salve seu trabalho antes de fechar qualquer aplicativo.");
    if let Err(e)=app.notification().builder().title(format!("MacForge — pressão de memória {pressure}")).body(body).show(){eprintln!("MacForge notification: {e}");}
   }
   if let Ok(mut latest)=state.latest.lock(){*latest=Some(sample);}
   std::thread::sleep(Duration::from_millis(2500));
  }
 })?;
 Ok(())
}
#[tauri::command]
pub fn set_memory_alerts(app:AppHandle,enabled:bool){app.state::<BackgroundMonitor>().alerts.store(enabled,Ordering::Release);}
#[tauri::command]
pub fn snapshot(app:AppHandle)->Result<Option<Snapshot>,String>{
 let state=app.state::<BackgroundMonitor>();
 let latest=state.latest.lock().map_err(|_|"Monitor indisponível".to_owned())?;
 Ok(latest.clone())
}
#[cfg(test)]
mod background_tests{
 use super::*;
 #[test]fn sustained_warning_and_critical_escalation(){
  let t=Instant::now();let mut a=AlertTracker::new(t);
  assert!(!a.update(Pressure::Warning,t));
  for i in 1..6{assert!(!a.update(Pressure::Warning,t+Duration::from_secs(i*5)));}
  assert!(a.update(Pressure::Warning,t+Duration::from_secs(30)));
  assert!(!a.update(Pressure::Critical,t+Duration::from_secs(31)));
  assert!(a.update(Pressure::Critical,t+Duration::from_secs(36)));
  assert!(!a.update(Pressure::Critical,t+Duration::from_secs(41)));
 }
 #[test]fn sleep_gap_does_not_count_as_sustained_pressure(){
  let t=Instant::now();let mut a=AlertTracker::new(t);
  assert!(!a.update(Pressure::Critical,t));
  assert!(!a.update(Pressure::Critical,t+Duration::from_secs(120)));
  assert!(a.update(Pressure::Critical,t+Duration::from_secs(125)));
 }
}
