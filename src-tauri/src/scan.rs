use serde::Serialize;
use std::{collections::HashSet,fs,path::{Path,PathBuf},sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},time::{SystemTime,Duration,UNIX_EPOCH},os::unix::{fs::MetadataExt,ffi::{OsStrExt,OsStringExt}}};
use tauri::{AppHandle,Manager};
use walkdir::WalkDir;
use rusqlite::{Connection,OptionalExtension,params};
const OLD:Duration=Duration::from_secs(14*24*3600);
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
struct Item {id:String,name:String,path:String,root:String,category:String,bytes:u64,modified:u64,cleanable:bool}
#[derive(Clone,Debug)]
struct Candidate {item:Item,path:PathBuf,root:PathBuf,dev:u64,ino:u64,mtime:i64,mtime_nsec:i64,ctime:i64,ctime_nsec:i64}
// A private SQLite temporary database keeps candidate metadata off the Rust heap.
// Preserve raw Unix path bytes so validation never uses a lossy display path.
struct Inventory {db:Connection}
fn db_error(_:rusqlite::Error)->String{"Falha no inventário SQLite temporário (verifique o espaço livre em disco)".into()}
impl Inventory{
 fn new()->Result<Self,String>{
  let db=Connection::open("").map_err(db_error)?;
  db.execute_batch("PRAGMA temp_store=FILE; PRAGMA cache_size=-4096; PRAGMA mmap_size=0;
   CREATE TABLE candidates(id TEXT PRIMARY KEY,name TEXT NOT NULL,path_display TEXT NOT NULL,root_display TEXT NOT NULL,category TEXT NOT NULL,bytes INTEGER NOT NULL,modified INTEGER NOT NULL,cleanable INTEGER NOT NULL,path_raw BLOB NOT NULL,root_raw BLOB NOT NULL,dev INTEGER NOT NULL,ino INTEGER NOT NULL,mtime INTEGER NOT NULL,mtime_nsec INTEGER NOT NULL,ctime INTEGER NOT NULL,ctime_nsec INTEGER NOT NULL);").map_err(db_error)?;
  Ok(Self{db})
 }
 fn insert(&self,c:&Candidate)->Result<(),String>{
  self.db.prepare_cached("INSERT INTO candidates VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)").map_err(db_error)?.execute(params![c.item.id,c.item.name,c.item.path,c.item.root,c.item.category,c.item.bytes as i64,c.item.modified as i64,c.item.cleanable,c.path.as_os_str().as_bytes(),c.root.as_os_str().as_bytes(),c.dev as i64,c.ino as i64,c.mtime,c.mtime_nsec,c.ctime,c.ctime_nsec]).map_err(db_error)?;
  Ok(())
 }
 fn decode(row:&rusqlite::Row<'_>)->rusqlite::Result<Candidate>{
  let item=Item{id:row.get(0)?,name:row.get(1)?,path:row.get(2)?,root:row.get(3)?,category:row.get(4)?,bytes:row.get::<_,i64>(5)? as u64,modified:row.get::<_,i64>(6)? as u64,cleanable:row.get(7)?};
  Ok(Candidate{item,path:PathBuf::from(std::ffi::OsString::from_vec(row.get(8)?)),root:PathBuf::from(std::ffi::OsString::from_vec(row.get(9)?)),dev:row.get::<_,i64>(10)? as u64,ino:row.get::<_,i64>(11)? as u64,mtime:row.get(12)?,mtime_nsec:row.get(13)?,ctime:row.get(14)?,ctime_nsec:row.get(15)?})
 }
 fn get(&self,id:&str)->Result<Option<Candidate>,String>{
  self.db.prepare_cached("SELECT * FROM candidates WHERE id=?1").map_err(db_error)?.query_row([id],Self::decode).optional().map_err(db_error)
 }
 fn remove(&self,id:&str)->Result<(),String>{
  self.db.execute("DELETE FROM candidates WHERE id=?1",[id]).map_err(db_error)?;Ok(())
 }
 fn count(&self)->Result<u64,String>{self.db.query_row("SELECT count(*) FROM candidates",[],|r|r.get(0)).map_err(db_error)}
 fn for_each(&self,mut visit:impl FnMut(Candidate))->Result<(),String>{
  let mut stmt=self.db.prepare("SELECT * FROM candidates").map_err(db_error)?;
  let mut rows=stmt.query([]).map_err(db_error)?;
  while let Some(row)=rows.next().map_err(db_error)?{visit(Self::decode(row).map_err(db_error)?);}
  Ok(())
 }
 fn shrink(&self){let _=self.db.execute_batch("PRAGMA shrink_memory;");}
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Report {items:Vec<Item>,visited:usize,skipped:usize,elapsed_ms:u128,dev_tools:Vec<crate::development::Tool>}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct TrashReport {moved:Vec<String>,failed:Vec<Failure>,bytes:u64,blocked:Vec<String>,check_error:Option<String>}
#[derive(Serialize)]
struct Failure {id:String,error:String}
pub struct Engine {home:PathBuf,candidates:Mutex<Option<Inventory>>,operation:Mutex<()>,active_scan:Mutex<Option<ScanJob>>}
impl Engine {pub fn new(home:PathBuf)->Self{Self{home,candidates:Mutex::new(None),operation:Mutex::new(()),active_scan:Mutex::new(None)}}}
#[derive(Clone)]
struct ScanJob{id:String,cancelled:Arc<AtomicBool>}
impl ScanJob{fn cancelled(&self)->bool{self.cancelled.load(Ordering::Acquire)}}
impl Engine{
 fn begin_scan(&self,id:String)->Result<ScanJob,String>{
  let mut active=self.active_scan.lock().map_err(|_|"Controle da análise indisponível")?;
  if active.is_some(){return Err("Uma análise já está em andamento".into());}
  let job=ScanJob{id,cancelled:Arc::new(AtomicBool::new(false))};*active=Some(job.clone());Ok(job)
 }
 fn cancel(&self,id:&str)->Result<bool,String>{
  let active=self.active_scan.lock().map_err(|_|"Controle da análise indisponível")?;
  if let Some(job)=active.as_ref().filter(|j|j.id==id){job.cancelled.store(true,Ordering::Release);Ok(true)}else{Ok(false)}
 }
 fn finish_scan(&self,id:&str){
  if let Ok(mut active)=self.active_scan.lock(){if active.as_ref().is_some_and(|j|j.id==id){*active=None;}}
 }
}
struct ScanLease<'a>{engine:&'a Engine,id:&'a str}
impl Drop for ScanLease<'_>{fn drop(&mut self){self.engine.finish_scan(self.id);}}
fn old(m:&fs::Metadata)->bool{m.modified().ok().and_then(|t|SystemTime::now().duration_since(t).ok()).is_some_and(|age|age>=OLD)}
fn regular(path:&Path,root:&Path)->Result<fs::Metadata,String>{
 if !path.starts_with(root)||path==root{return Err("Fora da pasta autorizada".into())}
 if root.canonicalize().map_err(|e|e.to_string())?!=root || path.canonicalize().map_err(|e|e.to_string())?!=path{return Err("Caminho alterado ou link simbólico".into())}
 let m=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
 if !m.is_file()||m.file_type().is_symlink()||m.nlink()!=1{return Err("Não é arquivo regular com link único".into())}
 Ok(m)
}
fn eligible(c:&Candidate)->Result<(),String>{
 if !c.item.cleanable{return Err("Item apenas para inspeção".into())}
 let m=regular(&c.path,&c.root)?;
 if !old(&m)||m.dev()!=c.dev||m.ino()!=c.ino||m.len()!=c.item.bytes||m.mtime()!=c.mtime||m.mtime_nsec()!=c.mtime_nsec||m.ctime()!=c.ctime||m.ctime_nsec()!=c.ctime_nsec{return Err("Arquivo mudou desde a análise; faça uma nova varredura".into())}
 Ok(())
}
fn candidate(path:PathBuf,root:&Path,category:&str,m:&fs::Metadata,cleanable:bool)->Candidate{
 let modified=m.modified().ok().and_then(|t|t.duration_since(UNIX_EPOCH).ok()).map(|t|t.as_secs()).unwrap_or(0);
 let item=Item{id:uuid::Uuid::new_v4().to_string(),name:path.file_name().unwrap_or_default().to_string_lossy().into_owned(),path:path.display().to_string(),root:root.display().to_string(),category:category.into(),bytes:m.len(),modified,cleanable};
 Candidate{item,path,root:root.into(),dev:m.dev(),ino:m.ino(),mtime:m.mtime(),mtime_nsec:m.mtime_nsec(),ctime:m.ctime(),ctime_nsec:m.ctime_nsec()}
}
fn roots(home:&Path)->Vec<(PathBuf,&'static str,bool)>{
 [("Library/Caches","cache",true),("Library/Logs","logs",true),("Downloads","large",false),("Desktop","large",false),("Documents","large",false)].into_iter().map(|(p,c,b)|(home.join(p),c,b)).collect()
}
fn scan(engine:&Engine,job:&ScanJob)->Result<Option<Report>,String>{
 let _lease=ScanLease{engine,id:&job.id};
 if job.cancelled(){return Ok(None);}
 let _operation=engine.operation.try_lock().map_err(|_|"Outra operação está em andamento")?;
 if job.cancelled(){return Ok(None);}
 let start=std::time::Instant::now();let mut visited=0;let mut skipped=0;let mut items=Vec::new();
 let next=Inventory::new()?;next.db.execute_batch("BEGIN").map_err(db_error)?;
 let dev_tools=crate::development::discover(&engine.home);
 if job.cancelled(){return Ok(None);}
 let dev_roots:HashSet<PathBuf>=dev_tools.iter().flat_map(|t|t.roots.iter().cloned()).collect();
 let mut scan_roots=roots(&engine.home);
 for t in &dev_tools {for path in &t.roots {scan_roots.push((path.clone(),t.id,false));}}
 for (root,category,cleanable) in scan_roots{
  if job.cancelled(){return Ok(None);}
  match root.try_exists(){Ok(true)=>{},Ok(false)=>continue,Err(_)=>{skipped+=1;continue}}
  if root.canonicalize().ok().as_ref()!=Some(&root){skipped+=1;continue}
  let mut walker=WalkDir::new(&root).follow_links(false).same_file_system(true).into_iter();
  loop{
   if job.cancelled(){return Ok(None);}
   let Some(entry)=walker.next() else{break};
   let e=match entry{Ok(e)=>e,Err(_)=>{visited+=1;skipped+=1;continue}};
   if e.depth()!=0&&(dev_roots.contains(e.path())||e.file_type().is_symlink()||e.file_name().to_string_lossy().ends_with(".app")||e.file_name().to_string_lossy().ends_with(".photoslibrary")||e.file_name()==".git"){
    if e.file_type().is_dir(){walker.skip_current_dir();}
    continue;
   }
   visited+=1;
   if !e.file_type().is_file(){continue}
   let m=match e.metadata(){Ok(m)=>m,Err(_)=>{skipped+=1;continue}};
   if m.len()==0 || m.nlink()!=1{continue}
   if cleanable && !old(&m){continue}
   if category=="large" && m.len()<100*1024*1024{continue}
   let c=candidate(e.into_path(),&root,category,&m,cleanable);next.insert(&c)?;items.push(c.item);
  }
 }
 // Installed bundles and launch agents are inventory only. No recursive deletion.
 for (root,category) in [(PathBuf::from("/Applications"),"app"),(engine.home.join("Applications"),"app"),(engine.home.join("Library/LaunchAgents"),"startup"),(PathBuf::from("/Library/LaunchAgents"),"startup"),(PathBuf::from("/Library/LaunchDaemons"),"startup")]{
  if job.cancelled(){return Ok(None);}
  match root.try_exists(){Ok(true)=>{},Ok(false)=>continue,Err(_)=>{skipped+=1;continue}}
  if root.canonicalize().ok().as_ref()!=Some(&root){skipped+=1;continue}
  let entries=match fs::read_dir(&root){Ok(e)=>e,Err(_)=>{skipped+=1;continue}};
  for entry in entries{
   if job.cancelled(){return Ok(None);}
   visited+=1;
   let e=match entry{Ok(e)=>e,Err(_)=>{skipped+=1;continue}};
   let p=e.path();let ext=p.extension().and_then(|s|s.to_str()).unwrap_or("");
   if (category=="app"&&ext!="app")||(category=="startup"&&ext!="plist"){continue}
   match fs::symlink_metadata(&p){Ok(m) if !m.file_type().is_symlink()=>{let mut c=candidate(p,&root,category,&m,false);c.item.bytes=0;next.insert(&c)?;items.push(c.item);},Ok(_)=>{},Err(_)=>{skipped+=1;}}
  }
 }
 if job.cancelled(){return Ok(None);}
 items.sort_unstable_by(|a,b|b.bytes.cmp(&a.bytes));
 if job.cancelled(){return Ok(None);}
 next.db.execute_batch("COMMIT").map_err(db_error)?;
 next.shrink();
 // Cancellation and publication are mutually exclusive.
 let mut active=engine.active_scan.lock().map_err(|_|"Controle da análise indisponível")?;
 if job.cancelled(){return Ok(None);}
 let previous=std::mem::replace(&mut *engine.candidates.lock().map_err(|e|e.to_string())?,Some(next));
 *active=None;drop(active);drop(previous);
 Ok(Some(Report{items,visited,skipped,elapsed_ms:start.elapsed().as_millis(),dev_tools}))
}
#[tauri::command]
pub async fn scan_mac(app:AppHandle,scan_id:String)->Result<Option<Report>,String>{
 let job=app.state::<Engine>().begin_scan(scan_id.clone())?;
 let handle=app.clone();
 let result=tauri::async_runtime::spawn_blocking(move||scan(&handle.state::<Engine>(),&job)).await;
 app.state::<Engine>().finish_scan(&scan_id);
 result.map_err(|e|e.to_string())?
}
impl Engine{
 pub fn trim_cache(&self){
  if let Ok(db)=self.candidates.try_lock(){if let Some(db)=db.as_ref(){db.shrink();}}
 }
 fn discard_inventory(&self)->Result<u64,String>{
  let _operation=self.operation.try_lock().map_err(|_|"Outra operação está em andamento")?;
  let active=self.active_scan.lock().map_err(|_|"Controle de análise indisponível")?;
  if active.is_some(){return Err("Finalize ou cancele a análise primeiro".into());}
  let mut current=self.candidates.lock().map_err(|_|"Inventário indisponível")?;
  let count=current.as_ref().map(Inventory::count).transpose()?.unwrap_or(0);
  let previous=current.take();drop(current);drop(active);drop(previous);
  Ok(count)
 }
}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Optimization{discarded_items:u64,allocator_released_bytes:u64}
#[tauri::command]
pub async fn optimize_memory(app:AppHandle)->Result<Optimization,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let discarded_items=app.state::<Engine>().discard_inventory()?;
  let allocator_released_bytes=crate::system::relieve_own_allocator();
  Ok(Optimization{discarded_items,allocator_released_bytes})
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub fn cancel_scan(app:AppHandle,scan_id:String)->Result<bool,String>{app.state::<Engine>().cancel(&scan_id)}
#[tauri::command]
pub async fn trash_selected(app:AppHandle,ids:Vec<String>)->Result<TrashReport,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let engine=app.state::<Engine>();let _operation=engine.operation.lock().map_err(|e|e.to_string())?;
  if ids.len()>500{return Err("Selecione até 500 arquivos por operação".into())}
  let inventory=engine.candidates.lock().map_err(|e|e.to_string())?;
  let map=inventory.as_ref().ok_or("Faça uma nova análise antes da limpeza")?;
  let mut report=TrashReport{moved:vec![],failed:vec![],bytes:0,blocked:vec![],check_error:None};let mut seen=HashSet::new();
  // Preflight the entire selection before moving any file. Recheck each batch
  // to stop remaining work if an application opens during cleanup.
  let candidates:Vec<_>=ids.iter().map(|id|map.get(id)).collect::<Result<Vec<_>,_>>()?.into_iter().flatten().filter(|c|eligible(c).is_ok()).collect();
  let targets:Vec<_>=candidates.iter().map(|c|crate::guard::Target{path:c.path.clone(),root:c.root.clone()}).collect();
  drop(candidates);
  match crate::guard::check(&targets){
   Ok(blocked) if !blocked.is_empty()=>{report.blocked=blocked;return Ok(report)},
   Err(e)=>{report.check_error=Some(e);return Ok(report)},
   _=>{}
  }
  let mut since_check=0usize;
  for id in &ids {if !seen.insert(id.clone()){continue}
   if since_check>=25 {
    let remaining:Vec<_>=ids.iter().filter(|id|!seen.contains(*id)).chain(std::iter::once(id)).map(|id|map.get(id)).collect::<Result<Vec<_>,_>>()?.into_iter().flatten().filter(|c|eligible(c).is_ok()).map(|c|crate::guard::Target{path:c.path.clone(),root:c.root.clone()}).collect();
    match crate::guard::check(&remaining){Ok(blocked) if !blocked.is_empty()=>{report.blocked=blocked;break},Err(e)=>{report.check_error=Some(e);break},_=>{}}
    since_check=0;
   }
   since_check+=1;
   let outcome=match map.get(id)?{Some(c)=>eligible(&c).and_then(|_|trash::delete(&c.path).map_err(|e|e.to_string())).map(|_|c.item.bytes),None=>Err("Item não pertence à análise atual".into())};
   match outcome{Ok(bytes)=>{report.bytes+=bytes;report.moved.push(id.clone());if map.remove(id).is_err(){report.check_error=Some("Não foi possível atualizar o inventário. Faça uma nova análise antes de continuar.".into());break;}},Err(error)=>report.failed.push(Failure{id:id.clone(),error})}
  }
  Ok(report)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn reveal_item(app:AppHandle,id:String)->Result<(),String>{
 tauri::async_runtime::spawn_blocking(move||{
  let engine=app.state::<Engine>();let path={let db=engine.candidates.lock().map_err(|e|e.to_string())?;db.as_ref().ok_or("Faça uma nova análise")?.get(&id)?.map(|c|c.path).ok_or("Item desconhecido")?};
  let output=std::process::Command::new("/usr/bin/open").arg("-R").arg(path).output().map_err(|e|e.to_string())?;
  if output.status.success(){Ok(())}else{Err(String::from_utf8_lossy(&output.stderr).into_owned())}
 }).await.map_err(|e|e.to_string())?
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn scan_reaches_deep_files(){
  let d=tempfile::tempdir().unwrap();let home=d.path().canonicalize().unwrap();
  let mut folder=home.join("Library/Developer/Xcode/DerivedData");
  for _ in 0..25{folder.push("nested");}
  fs::create_dir_all(&folder).unwrap();fs::write(folder.join("artifact"),b"test").unwrap();
  let engine=Engine::new(home);let job=engine.begin_scan("deep".into()).unwrap();let report=scan(&engine,&job).unwrap().unwrap();
  assert!(report.items.iter().any(|i|i.name=="artifact" && i.category=="xcode"));
 }
 #[test]fn cancelled_scan_preserves_previous_candidates(){
  let d=tempfile::tempdir().unwrap();let home=d.path().canonicalize().unwrap();
  let folder=home.join("Library/Developer/Xcode/DerivedData");fs::create_dir_all(&folder).unwrap();fs::write(folder.join("artifact"),b"test").unwrap();
  let engine=Engine::new(home);let first=engine.begin_scan("first".into()).unwrap();
  let report=scan(&engine,&first).unwrap().unwrap();
  let id=report.items.iter().find(|i|i.name=="artifact").unwrap().id.clone();
  let second=engine.begin_scan("second".into()).unwrap();
  assert!(engine.begin_scan("duplicate".into()).is_err());
  assert!(!engine.cancel("first").unwrap());assert!(engine.cancel("second").unwrap());
  assert!(scan(&engine,&second).unwrap().is_none());
  assert!(engine.candidates.lock().unwrap().as_ref().unwrap().get(&id).unwrap().is_some());
  assert!(!engine.cancel("second").unwrap());assert!(engine.begin_scan("third".into()).is_ok());
 }
 #[test]fn inventory_roundtrip_and_discard(){
  let temp=tempfile::tempdir().unwrap();let root=temp.path().canonicalize().unwrap();let file=root.join(std::ffi::OsString::from_vec(vec![b'x',0xff]));fs::write(&file,b"test").unwrap();
  let c=candidate(file.clone(),&root,"cache",&fs::metadata(&file).unwrap(),true);
  let db=Inventory::new().unwrap();db.insert(&c).unwrap();
  let got=db.get(&c.item.id).unwrap().unwrap();assert_eq!(got.path,file);assert_eq!(got.ino,c.ino);assert_eq!(got.item.bytes,4);
  let engine=Engine::new(root);*engine.candidates.lock().unwrap()=Some(db);
  assert_eq!(engine.discard_inventory().unwrap(),1);assert!(engine.candidates.lock().unwrap().is_none());
 }
 #[test]fn rejects_symlink_and_outside(){
  let d=tempfile::tempdir().unwrap();let root=d.path().canonicalize().unwrap();let file=root.join("file");fs::write(&file,b"test").unwrap();
  assert!(regular(&file,&root).is_ok());let link=root.join("link");std::os::unix::fs::symlink(&file,&link).unwrap();assert!(regular(&link,&root).is_err());assert!(regular(&root,&root).is_err());
 }
 #[test]fn rejects_new_file_and_readonly(){
  let d=tempfile::tempdir().unwrap();let root=d.path().canonicalize().unwrap();let file=root.join("file");fs::write(&file,b"test").unwrap();let m=fs::metadata(&file).unwrap();
  assert!(eligible(&candidate(file.clone(),&root,"cache",&m,true)).is_err());
  assert!(eligible(&candidate(file,&root,"large",&m,false)).is_err());
 }
}

#[derive(Serialize,Clone,PartialEq,Eq)]
pub struct AiPreview {pub paths:Vec<String>,pub count:usize}
fn masked_path(c:&Candidate,home:&Path,focused:bool)->String{
 let root=if let Ok(p)=c.root.strip_prefix(home){format!("~/{}",p.display())}else{c.root.display().to_string()};
 let relative=c.path.strip_prefix(&c.root).unwrap_or(Path::new(""));
 let safe=["com.apple.Safari","com.apple.dt.Xcode","com.microsoft.VSCode","com.google.Chrome","com.docker.docker","org.mozilla.firefox","com.spotify.client","com.apple.finder","com.apple.SafariTechnologyPreview","Cache","Caches","Code Cache","GPUCache","CacheStorage","logs","Logs","Build","Index.noindex","ModuleCache.noindex","_cacache","content-v2","index-v5","tmp","CrashReporter","DiagnosticReports"];
 // Only known technical names are disclosed. Never send arbitrary filenames
 // or project identifiers, even in focused reviews.
 let technical:&[&str]=match c.item.category.as_str(){
  "dev:colima"=>&["colima","_config","_networks","diffdisk","basedisk","cidata.iso","vz-efi","ha.stderr.log","ha.stdout.log","lima.yaml","lima-version","ssh.config","serial.log","serialv.log","ga.sock","ha.sock","ha.pid","disk","disks"],
  "dev:docker"=>&["Docker.raw","Docker.qcow2","data","vms","log","host","vm"],
  "xcode"=>&["CompilationCache.noindex","generic","v8.data","v8.index","v3.actions","data.mdb","Build","Products","Intermediates.noindex","Index.noindex","DataStore","ModuleCache.noindex","Logs","SourcePackages","checkouts","repositories","artifacts"],
  "dev:ios"=>&["data","Library","Caches","device.plist","Containers","Application","Bundle","Data","tmp","Logs"],
  "dev:android"=>&["platform-tools","build-tools","platforms","system-images","emulator","ndk","cmdline-tools","sources","skins","avd","userdata-qemu.img","cache.img","snapshots"],
  "npm"|"dev:pnpm"|"dev:yarn"|"dev:bun"=>&["files","index","content-v2","index-v5","tmp","metadata","node_modules","cache"],
  "dev:gradle"=>&["modules-2","files-2.1","transforms","jars-9","wrapper","dists","build-cache-1"],
  "dev:cargo"=>&["registry","cache","src","index","db","checkouts"],
  _=>&[],
 };
 let depth=if focused{usize::MAX}else{3};
 let mut parts=Vec::new();
 for part in relative.components().take(depth){
  let v=part.as_os_str().to_string_lossy();
  parts.push(if safe.contains(&v.as_ref())||technical.contains(&v.as_ref()){v.into_owned()}else{"[oculto]".into()});
 }
 if relative.components().count()>depth{parts.push("[…]".into());}
 if parts.is_empty(){root}else{format!("{}/{}",root,parts.join("/"))}
}
#[derive(serde::Deserialize,Clone,Debug,PartialEq,Eq,Hash)]
#[serde(tag="kind",content="value",rename_all="lowercase")]
pub enum AiEntry{File(String),Folder(PathBuf)}
impl Engine {
 pub fn ai_preview(&self,id:Option<&str>,category:Option<&str>,entries:Option<&[AiEntry]>)->Result<AiPreview,String>{
  if (id.is_some() as usize)+(category.is_some() as usize)+(entries.is_some() as usize)!=1{return Err("Selecione um arquivo, uma categoria ou entradas do explorador".into());}
  if let Some(c)=category{if !["cache","logs","large","app","startup"].contains(&c)&&!crate::development::known_category(c){return Err("Categoria inválida".into());}}
  let mut files=HashSet::new();let mut folders=HashSet::new();
  if let Some(entries)=entries{
   if entries.is_empty()||entries.len()>100{return Err("Selecione de 1 a 100 entradas do explorador por vez".into());}
   for entry in entries{match entry{
    AiEntry::File(id)=>{files.insert(id.as_str());},
    AiEntry::Folder(path)=>{if !path.is_absolute()||path.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir)){return Err("Pasta inválida".into());}folders.insert(path.as_path());}
   }}
  }
  let map=self.candidates.lock().map_err(|_|"Análise indisponível")?;
  let mut paths=std::collections::BTreeSet::new();let mut count=0;
  let mut matched_files=HashSet::new();let mut matched_folders=HashSet::new();
  let map=map.as_ref().ok_or("Faça uma nova análise")?;
  map.for_each(|c|{
   let mut selected=false;
   if entries.is_some(){
    if files.contains(c.item.id.as_str()){matched_files.insert(c.item.id.clone());selected=true;}
    // Only folders strictly below an inventoried root may be selected.
    // Compare actual path components, not string prefixes. No filesystem reads.
    if !folders.is_empty(){
     for parent in c.path.ancestors().skip(1).take_while(|p|*p!=c.root.as_path()){
      if folders.contains(parent){matched_folders.insert(parent.to_path_buf());selected=true;}
     }
    }
   }
   if id==Some(c.item.id.as_str())||category==Some(c.item.category.as_str())||selected{
    count+=1;paths.insert(masked_path(&c,&self.home,category.is_none()));
   }
  })?;
  if matched_files.len()!=files.len()||matched_folders.len()!=folders.len(){return Err("A seleção mudou ou contém entradas fora da análise atual. Selecione novamente.".into());}
  if count==0{return Err("Nenhum item na análise atual".into());}
  Ok(AiPreview{paths:paths.into_iter().collect(),count})
 }
}
#[cfg(test)]
mod privacy_tests {
 use super::*;
 #[test]fn focused_colima_selection_preserves_known_names_and_boundaries(){
  let d=tempfile::tempdir().unwrap();let home=d.path().canonicalize().unwrap();let engine=Engine::new(home.clone());
  let root=home.join(".colima/_lima");let sample=d.path().join("metadata");fs::write(&sample,b"x").unwrap();let m=fs::metadata(sample).unwrap();
  let a=candidate(root.join("private-profile/colima/diffdisk"),&root,"dev:colima",&m,false);
  let b=candidate(root.join("private-profile/colima/basedisk"),&root,"dev:colima",&m,false);
  let other=candidate(root.join("private-profile-other/diffdisk"),&root,"dev:colima",&m,false);
  let id=a.item.id.clone();let other_id=other.item.id.clone();
  let db=Inventory::new().unwrap();for c in [a,b,other]{db.insert(&c).unwrap();}*engine.candidates.lock().unwrap()=Some(db);
  let entries=[AiEntry::Folder(root.join("private-profile")),AiEntry::File(id)];
  let p=engine.ai_preview(None,None,Some(&entries)).unwrap();
  assert_eq!(p.count,2);assert_eq!(p.paths,vec!["~/.colima/_lima/[oculto]/colima/basedisk","~/.colima/_lima/[oculto]/colima/diffdisk"]);
  assert_eq!(engine.ai_preview(Some(&other_id),None,None).unwrap().count,1);
  assert!(engine.ai_preview(None,None,Some(&[AiEntry::Folder(home)])).is_err());
  assert!(engine.ai_preview(None,None,Some(&[AiEntry::File("stale".into())])).is_err());
 }
 #[test]fn masks_private_segments(){
  let home=PathBuf::from("/Users/private-name");let root=home.join("Library/Caches");
  let dir=tempfile::tempdir().unwrap();let f=dir.path().join("test");fs::write(&f,b"x").unwrap();
  let c=candidate(root.join("com.microsoft.VSCode/private-project/secret.txt"),&root,"cache",&fs::metadata(f).unwrap(),true);
  assert_eq!(masked_path(&c,&home,true),"~/Library/Caches/com.microsoft.VSCode/[oculto]/[oculto]");
 }
}
