//! Read-only detection of related applications and open files.
//! No termination, signals, AppleScript or privileged execution.
use std::{collections::{BTreeSet,HashMap},path::{Path,PathBuf},process::{Command,Stdio}};
use sysinfo::System;
pub struct Target {pub path:PathBuf,pub root:PathBuf}
#[derive(Debug)]
struct Running {name:String,identifiers:Vec<String>,names:Vec<String>}
fn normalize(s:&str)->String{s.trim().to_lowercase()}
fn boundary_match(a:&str,b:&str)->bool{
 !a.is_empty()&&!b.is_empty()&&(a==b||a.strip_prefix(b).is_some_and(|s|s.starts_with('.'))||b.strip_prefix(a).is_some_and(|s|s.starts_with('.')))
}
fn owner_keys(target:&Target)->Vec<String>{
 let Ok(relative)=target.path.strip_prefix(&target.root)else{return vec![]};
 let components:Vec<_>=relative.components().take(3).map(|c|normalize(&c.as_os_str().to_string_lossy())).collect();
 let Some(first)=components.first()else{return vec![]};
 let mut keys=vec![first.clone()];
 if first=="google" && components.get(1).is_some_and(|v|v=="chrome"){keys.push("com.google.chrome".into());keys.push("google chrome".into());}
 if first=="microsoft" && components.get(1).is_some_and(|v|v=="vscode"||v=="visual studio code"){keys.push("com.microsoft.vscode".into());}
 for (aliases,canonical) in [
  (&["code","vscode","visual studio code"][..],"com.microsoft.vscode"),
  (&["safari","com.apple.webkit"][..],"com.apple.safari"),
  (&["chrome","google chrome"][..],"com.google.chrome"),
  (&["firefox","mozilla"][..],"org.mozilla.firefox"),
  (&["docker","docker desktop"][..],"com.docker.docker"),
  (&["xcode"][..],"com.apple.dt.xcode"),
  (&["spotify"][..],"com.spotify.client"),
  (&["slack"][..],"com.tinyspeck.slackmacgap"),
  (&["discord"][..],"com.hnc.discord")
 ]{if aliases.contains(&first.as_str()){keys.push(canonical.into());}}
 keys
}
fn related(keys:&[String],process:&Running)->bool{
 keys.iter().any(|key|process.identifiers.iter().any(|id|boundary_match(key,id))||
 process.names.iter().any(|name|key==name||name.strip_prefix(key).is_some_and(|suffix|suffix.starts_with(" helper"))))
}
fn running()->Result<Vec<Running>,String>{
 let system=System::new_all();if system.processes().is_empty(){return Err("Lista de processos indisponível".into())}
 let mut bundles:HashMap<PathBuf,(String,Vec<String>)>=HashMap::new();
 let mut result=Vec::new();
 for process in system.processes().values(){
  let name=process.name().to_string_lossy().into_owned();
  let mut names=vec![normalize(&name)];let mut identifiers=Vec::new();
  if let Some(exe)=process.exe(){
   if let Some(stem)=exe.file_name(){names.push(normalize(&stem.to_string_lossy()));}
   for bundle in exe.ancestors().filter(|p|p.extension().is_some_and(|s|s=="app")){
    let (id,bundle_names)=bundles.entry(bundle.to_owned()).or_insert_with(||{
     let mut names=vec![normalize(&bundle.file_stem().unwrap_or_default().to_string_lossy())];
     let mut id=String::new();
     if let Ok(plist::Value::Dictionary(info))=plist::Value::from_file(bundle.join("Contents/Info.plist")){
      if let Some(v)=info.get("CFBundleIdentifier").and_then(plist::Value::as_string){id=normalize(v);}
      for key in ["CFBundleName","CFBundleDisplayName","CFBundleExecutable"]{if let Some(v)=info.get(key).and_then(plist::Value::as_string){names.push(normalize(v));}}
     }
     (id,names)
    });
    if !id.is_empty(){identifiers.push(id.clone());}names.extend(bundle_names.iter().cloned());
   }
  }
  result.push(Running{name,identifiers,names});
 }
 Ok(result)
}
fn lsof_names(output:&[u8])->BTreeSet<String>{
 output.split(|b|*b==0).filter_map(|field|{
  let field=field.strip_prefix(b"\n").unwrap_or(field);
  let value=field.strip_prefix(b"c")?;
  let name=String::from_utf8_lossy(value).trim().to_owned();
  if name.is_empty(){None}else{Some(name)}
 }).collect()
}
pub fn check(targets:&[Target])->Result<Vec<String>,String>{
 if targets.is_empty(){return Ok(vec![])}
 let keys:BTreeSet<_>=targets.iter().flat_map(owner_keys).collect();
 let keys:Vec<_>=keys.into_iter().collect();
 let mut blocked:BTreeSet<String>=running()?.into_iter().filter(|p|related(&keys,p)).map(|p|p.name).collect();
 if !blocked.is_empty(){return Ok(blocked.into_iter().collect())}
 // lsof accepts explicit paths, not a recursive walk. Chunk arguments to
 // avoid the OS argument-size limit. -S bounds kernel stat/readlink timeouts.
 for chunk in targets.chunks(50){
  let out=Command::new("/usr/sbin/lsof").args(["-nP","-S","5","-F0pcn","--"]).args(chunk.iter().map(|t|&t.path)).stdin(Stdio::null()).output().map_err(|_|"Não foi possível executar a verificação de arquivos abertos")?;
  let names=lsof_names(&out.stdout);blocked.extend(names);
  if !blocked.is_empty(){return Ok(blocked.into_iter().collect())}
  // lsof returns 1 when no matching files are open. Any diagnostics or
  // unparseable nonempty output are treated as an incomplete check.
  if !matches!(out.status.code(),Some(0|1))||!out.stderr.is_empty()||out.stdout.iter().any(|b|!b.is_ascii_whitespace()&&*b!=0){
   return Err("A verificação de arquivos abertos não pôde ser concluída".into());
  }
 }
 Ok(vec![])
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn matches_bundle_and_helpers(){
  let t=Target{root:PathBuf::from("/Users/u/Library/Caches"),path:PathBuf::from("/Users/u/Library/Caches/com.microsoft.VSCode/log")};
  let p=Running{name:"Code Helper".into(),identifiers:vec!["com.microsoft.vscode.helper".into()],names:vec!["code helper".into()]};
  assert!(related(&owner_keys(&t),&p));
  assert!(!boundary_match("com.example.app","com.example.application"));
 }
 #[test]fn parses_nul_fields(){
  assert_eq!(lsof_names(b"p42\0cGoogle Chrome\0\nf12\0n/tmp/test\0\n").into_iter().collect::<Vec<_>>(),vec!["Google Chrome"]);
 }
 #[test]fn google_chrome_alias(){
  let t=Target{root:PathBuf::from("/Users/u/Library/Caches"),path:PathBuf::from("/Users/u/Library/Caches/Google/Chrome/Cache/x")};
  let p=Running{name:"Google Chrome".into(),identifiers:vec!["com.google.chrome".into()],names:vec!["google chrome".into()]};
  assert!(related(&owner_keys(&t),&p));
 }
}
