use serde::Serialize;
use std::{collections::{HashMap,HashSet},fs,path::{Path,PathBuf},sync::Mutex,time::{SystemTime,Duration,UNIX_EPOCH},os::unix::fs::MetadataExt};
use tauri::{AppHandle,Manager};
use walkdir::WalkDir;
const OLD:Duration=Duration::from_secs(14*24*3600);
#[derive(Clone,Debug,Serialize)]
#[serde(rename_all="camelCase")]
struct Item {id:String,name:String,path:String,category:String,bytes:u64,modified:u64,cleanable:bool}
#[derive(Clone,Debug)]
struct Candidate {item:Item,path:PathBuf,root:PathBuf,dev:u64,ino:u64,mtime:i64,mtime_nsec:i64,ctime:i64,ctime_nsec:i64}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Report {items:Vec<Item>,visited:usize,skipped:usize,elapsed_ms:u128}
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct TrashReport {moved:Vec<String>,failed:Vec<Failure>,bytes:u64}
#[derive(Serialize)]
struct Failure {id:String,error:String}
pub struct Engine {home:PathBuf,candidates:Mutex<HashMap<String,Candidate>>,operation:Mutex<()>}
impl Engine {pub fn new(home:PathBuf)->Self{Self{home,candidates:Mutex::new(HashMap::new()),operation:Mutex::new(())}}}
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
 let item=Item{id:uuid::Uuid::new_v4().to_string(),name:path.file_name().unwrap_or_default().to_string_lossy().into_owned(),path:path.display().to_string(),category:category.into(),bytes:m.len(),modified,cleanable};
 Candidate{item,path,root:root.into(),dev:m.dev(),ino:m.ino(),mtime:m.mtime(),mtime_nsec:m.mtime_nsec(),ctime:m.ctime(),ctime_nsec:m.ctime_nsec()}
}
fn roots(home:&Path)->Vec<(PathBuf,&'static str,bool)>{
 [("Library/Caches","cache",true),("Library/Logs","logs",true),("Library/Developer/Xcode/DerivedData","xcode",false),(".npm/_cacache","npm",false),("Downloads","large",false),("Desktop","large",false),("Documents","large",false)].into_iter().map(|(p,c,b)|(home.join(p),c,b)).collect()
}
fn scan(engine:&Engine)->Result<Report,String>{
 let _operation=engine.operation.lock().map_err(|e|e.to_string())?;
 let start=std::time::Instant::now();let mut visited=0;let mut skipped=0;let mut result=Vec::new();
 for (root,category,cleanable) in roots(&engine.home){
  match root.try_exists(){Ok(true)=>{},Ok(false)=>continue,Err(_)=>{skipped+=1;continue}}
  if root.canonicalize().ok().as_ref()!=Some(&root){skipped+=1;continue}
  for entry in WalkDir::new(&root).follow_links(false).same_file_system(true).into_iter().filter_entry(|e| e.depth()==0||!e.file_type().is_symlink() && !e.file_name().to_string_lossy().ends_with(".app") && !e.file_name().to_string_lossy().ends_with(".photoslibrary") && e.file_name()!=".git"){
   visited+=1;
   let e=match entry{Ok(e)=>e,Err(_)=>{skipped+=1;continue}};
   if !e.file_type().is_file(){continue}
   let m=match e.metadata(){Ok(m)=>m,Err(_)=>{skipped+=1;continue}};
   if m.len()==0 || m.nlink()!=1{continue}
   if cleanable && !old(&m){continue}
   if category=="large" && m.len()<100*1024*1024{continue}
   result.push(candidate(e.into_path(),&root,category,&m,cleanable));
  }
 }
 // Installed bundles and launch agents are inventory only. No recursive deletion.
 for (root,category) in [(PathBuf::from("/Applications"),"app"),(engine.home.join("Applications"),"app"),(engine.home.join("Library/LaunchAgents"),"startup"),(PathBuf::from("/Library/LaunchAgents"),"startup"),(PathBuf::from("/Library/LaunchDaemons"),"startup")]{
  match root.try_exists(){Ok(true)=>{},Ok(false)=>continue,Err(_)=>{skipped+=1;continue}}
  if root.canonicalize().ok().as_ref()!=Some(&root){skipped+=1;continue}
  let entries=match fs::read_dir(&root){Ok(e)=>e,Err(_)=>{skipped+=1;continue}};
  for entry in entries{
   visited+=1;
   let e=match entry{Ok(e)=>e,Err(_)=>{skipped+=1;continue}};
   let p=e.path();let ext=p.extension().and_then(|s|s.to_str()).unwrap_or("");
   if (category=="app"&&ext!="app")||(category=="startup"&&ext!="plist"){continue}
   match fs::symlink_metadata(&p){Ok(m) if !m.file_type().is_symlink()=>{let mut c=candidate(p,&root,category,&m,false);c.item.bytes=0;result.push(c);},Ok(_)=>{},Err(_)=>{skipped+=1;}}
  }
 }
 result.sort_by(|a,b|b.item.bytes.cmp(&a.item.bytes));
 let items=result.iter().map(|c|c.item.clone()).collect();
 *engine.candidates.lock().map_err(|e|e.to_string())?=result.into_iter().map(|c|(c.item.id.clone(),c)).collect();
 Ok(Report{items,visited,skipped,elapsed_ms:start.elapsed().as_millis()})
}
#[tauri::command]
pub async fn scan_mac(app:AppHandle)->Result<Report,String>{
 tauri::async_runtime::spawn_blocking(move||scan(&app.state::<Engine>())).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn trash_selected(app:AppHandle,ids:Vec<String>)->Result<TrashReport,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let engine=app.state::<Engine>();let _operation=engine.operation.lock().map_err(|e|e.to_string())?;
  if ids.len()>500{return Err("Selecione até 500 arquivos por operação".into())}
  let mut map=engine.candidates.lock().map_err(|e|e.to_string())?;
  let mut report=TrashReport{moved:vec![],failed:vec![],bytes:0};let mut seen=HashSet::new();
  for id in ids {if !seen.insert(id.clone()){continue}
   let outcome=match map.get(&id){Some(c)=>eligible(c).and_then(|_|trash::delete(&c.path).map_err(|e|e.to_string())).map(|_|c.item.bytes),None=>Err("Item não pertence à análise atual".into())};
   match outcome{Ok(bytes)=>{report.bytes+=bytes;map.remove(&id);report.moved.push(id)},Err(error)=>report.failed.push(Failure{id,error})}
  }
  Ok(report)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn reveal_item(app:AppHandle,id:String)->Result<(),String>{
 tauri::async_runtime::spawn_blocking(move||{
  let engine=app.state::<Engine>();let path=engine.candidates.lock().map_err(|e|e.to_string())?.get(&id).map(|c|c.path.clone()).ok_or("Item desconhecido")?;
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
  let report=scan(&Engine::new(home)).unwrap();
  assert!(report.items.iter().any(|i|i.name=="artifact" && i.category=="xcode"));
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
