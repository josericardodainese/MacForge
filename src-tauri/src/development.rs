//! Local read-only discovery using known locations and installation markers.
use serde::Serialize;
use std::{path::{Path,PathBuf},fs};
struct Spec {id:&'static str,name:&'static str,description:&'static str,commands:&'static [&'static str],markers:&'static [&'static str],roots:&'static [&'static str]}
const SPECS:&[Spec]=&[
 Spec{id:"xcode",name:"Xcode",description:"DerivedData, builds e índices",commands:&[],markers:&["/Applications/Xcode.app","~/Applications/Xcode.app"],roots:&["~/Library/Developer/Xcode/DerivedData"]},
 Spec{id:"dev:ios",name:"Simuladores iOS",description:"Dispositivos virtuais; podem conter dados de aplicativos",commands:&[],markers:&[],roots:&["~/Library/Developer/CoreSimulator/Devices","~/Library/Developer/CoreSimulator/Caches"]},
 Spec{id:"npm",name:"npm",description:"Cache de pacotes Node.js",commands:&["npm"],markers:&[],roots:&["~/.npm/_cacache"]},
 Spec{id:"dev:docker",name:"Docker Desktop",description:"Discos virtuais e logs; podem conter containers, imagens e volumes",commands:&["docker"],markers:&["/Applications/Docker.app","~/Applications/Docker.app"],roots:&["~/Library/Containers/com.docker.docker/Data/vms","~/Library/Containers/com.docker.docker/Data/log"]},
 Spec{id:"dev:homebrew",name:"Homebrew",description:"Downloads e logs de instalação",commands:&["brew"],markers:&[],roots:&["~/Library/Caches/Homebrew","~/Library/Logs/Homebrew"]},
 Spec{id:"dev:gradle",name:"Gradle",description:"Dependências e distribuições do wrapper",commands:&["gradle"],markers:&[],roots:&["~/.gradle/caches","~/.gradle/wrapper/dists"]},
 Spec{id:"dev:cocoapods",name:"CocoaPods",description:"Caches de dependências e repositórios",commands:&["pod"],markers:&[],roots:&["~/Library/Caches/CocoaPods","~/.cocoapods/repos"]},
 Spec{id:"dev:android",name:"Android Studio / SDK",description:"SDK e emuladores; componentes instalados não são descartáveis",commands:&["adb"],markers:&["/Applications/Android Studio.app","~/Applications/Android Studio.app","~/Library/Android/sdk/platform-tools/adb"],roots:&["~/Library/Android/sdk","~/.android/avd","~/.android/cache"]},
 Spec{id:"dev:pnpm",name:"pnpm",description:"Store local de pacotes",commands:&["pnpm"],markers:&[],roots:&["~/Library/pnpm/store","~/.local/share/pnpm/store","~/.pnpm-store"]},
 Spec{id:"dev:yarn",name:"Yarn",description:"Caches Classic e Berry",commands:&["yarn"],markers:&[],roots:&["~/Library/Caches/Yarn","~/.cache/yarn","~/.yarn/berry/cache"]},
 Spec{id:"dev:cargo",name:"Rust / Cargo",description:"Registro de crates e dependências Git",commands:&["cargo"],markers:&["~/.cargo/bin/cargo"],roots:&["~/.cargo/registry/cache","~/.cargo/registry/src","~/.cargo/registry/index","~/.cargo/git/db","~/.cargo/git/checkouts"]},
 Spec{id:"dev:maven",name:"Maven",description:"Repositório local de dependências",commands:&["mvn"],markers:&[],roots:&["~/.m2/repository"]},
 Spec{id:"dev:pip",name:"Python / pip",description:"Cache de pacotes",commands:&["pip","pip3"],markers:&[],roots:&["~/Library/Caches/pip","~/.cache/pip"]},
 Spec{id:"dev:uv",name:"Python / uv",description:"Cache de pacotes e builds",commands:&["uv"],markers:&[],roots:&["~/.cache/uv","~/Library/Caches/uv"]},
 Spec{id:"dev:bun",name:"Bun",description:"Cache de pacotes",commands:&["bun"],markers:&["~/.bun/bin/bun"],roots:&["~/.bun/install/cache"]},
 Spec{id:"dev:go",name:"Go",description:"Cache de compilação e módulos",commands:&["go"],markers:&["/usr/local/go/bin/go"],roots:&["~/Library/Caches/go-build","~/go/pkg/mod"]},
 Spec{id:"dev:deno",name:"Deno",description:"Cache de módulos e dependências",commands:&["deno"],markers:&["~/.deno/bin/deno"],roots:&["~/Library/Caches/deno","~/.cache/deno"]},
 Spec{id:"dev:swift",name:"Swift Package Manager",description:"Cache global de pacotes Swift",commands:&[],markers:&[],roots:&["~/Library/Caches/org.swift.swiftpm"]},
 Spec{id:"dev:vscode",name:"Visual Studio Code",description:"Caches do editor, não configurações nem extensões",commands:&["code"],markers:&["/Applications/Visual Studio Code.app","~/Applications/Visual Studio Code.app"],roots:&["~/Library/Application Support/Code/Cache","~/Library/Application Support/Code/CachedData","~/Library/Application Support/Code/Code Cache","~/Library/Application Support/Code/GPUCache","~/Library/Caches/com.microsoft.VSCode"]},
 Spec{id:"dev:playwright",name:"Playwright",description:"Navegadores instalados para testes",commands:&[],markers:&[],roots:&["~/Library/Caches/ms-playwright","~/.cache/ms-playwright"]},
 Spec{id:"dev:cypress",name:"Cypress",description:"Binários e cache de testes",commands:&[],markers:&[],roots:&["~/Library/Caches/Cypress"]},
 Spec{id:"dev:ollama",name:"Ollama",description:"Modelos locais; não são arquivos temporários",commands:&["ollama"],markers:&["/Applications/Ollama.app","~/Applications/Ollama.app"],roots:&["~/.ollama/models"]},
 Spec{id:"dev:colima",name:"Colima",description:"Discos virtuais de ambientes de containers",commands:&["colima"],markers:&[],roots:&["~/.colima/_lima"]},
 Spec{id:"dev:composer",name:"PHP / Composer",description:"Cache de pacotes",commands:&["composer"],markers:&[],roots:&["~/Library/Caches/composer","~/.cache/composer","~/.composer/cache"]},
];
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Tool {pub id:&'static str,pub name:&'static str,pub description:&'static str,pub installation_detected:bool,pub roots:Vec<PathBuf>}
fn expand(home:&Path,value:&str)->PathBuf{if let Some(relative)=value.strip_prefix("~/"){home.join(relative)}else{PathBuf::from(value)}}
fn marker(path:&Path)->bool{fs::metadata(path).is_ok()}
fn present(path:&Path)->bool{!matches!(path.try_exists(),Ok(false))}
pub fn known_category(id:&str)->bool{SPECS.iter().any(|s|s.id==id)}
pub fn discover(home:&Path)->Vec<Tool>{
 let mut bins=vec![PathBuf::from("/opt/homebrew/bin"),PathBuf::from("/usr/local/bin"),home.join(".cargo/bin"),home.join(".local/bin"),home.join(".bun/bin"),home.join("Library/pnpm")];
 if let Some(path)=std::env::var_os("PATH"){bins.extend(std::env::split_paths(&path).filter(|p|p.is_absolute()));}
 // Inspect conventional NVM installations without executing shells or tools.
 if let Ok(entries)=fs::read_dir(home.join(".nvm/versions/node")){for e in entries.flatten(){bins.push(e.path().join("bin"));}}
 SPECS.iter().filter_map(|s|{
  let installation_detected=s.markers.iter().any(|p|marker(&expand(home,p)))||s.commands.iter().any(|cmd|bins.iter().any(|dir|fs::metadata(dir.join(cmd)).is_ok_and(|m|m.is_file())));
  let roots:Vec<_>=s.roots.iter().map(|p|expand(home,p)).filter(|p|present(p)).collect();
  if !installation_detected&&roots.is_empty(){None}else{Some(Tool{id:s.id,name:s.name,description:s.description,installation_detected,roots})}
 }).collect()
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn detects_residual_data_and_keeps_credentials_out(){
  let temp=tempfile::tempdir().unwrap();let home=temp.path();
  fs::create_dir_all(home.join(".cargo/registry/cache")).unwrap();
  fs::create_dir_all(home.join(".cargo/credentials")).unwrap();
  fs::create_dir_all(home.join("Library/Containers/com.docker.docker/Data/vms")).unwrap();
  let tools=discover(home);
  let cargo=tools.iter().find(|t|t.id=="dev:cargo").unwrap();
  assert_eq!(cargo.roots,vec![home.join(".cargo/registry/cache")]);
  assert!(tools.iter().any(|t|t.id=="dev:docker"));
  assert!(known_category("dev:docker"));assert!(!known_category("dev:unknown"));
 }
}
