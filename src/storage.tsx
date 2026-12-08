import {useMemo,useState,useEffect} from 'react';
import {ChevronLeft,ChevronRight,Folder,FolderOpen,File,Search,Sparkles,HardDrive,ArrowUp,Home} from 'lucide-react';
import type {Item} from './types';
import type {AiEntry,AiTarget} from './ai';
import type {StorageRow} from './storage-logic.mjs';
import {bytes,sum,ratio} from './logic.mjs';
import {storageRows,storageScope,storageBreadcrumbs} from './storage-logic.mjs';
type Props={items:Item[];mode?:'storage'|'dev';disabled:boolean;onReveal:(id:string)=>void;onAnalyze:(target:AiTarget)=>void};
const PAGE_SIZE=100;
export function StorageExplorer({items,mode='storage',disabled,onReveal,onAnalyze}:Props){
 const [folder,setFolder]=useState<string|null>(null),[stack,setStack]=useState<(string|null)[]>([]),[filter,setFilter]=useState(''),[sort,setSort]=useState<'size'|'name'|'date'|'count'>('size'),[offset,setOffset]=useState(0);
 const [selected,setSelected]=useState<Set<string>>(()=>new Set());
 const rowKey=(row:StorageRow)=>row.kind+':'+row.key;
 const entry=(row:StorageRow):AiEntry=>({kind:row.kind,value:row.kind==='file'?row.item.id:row.path});
 const scope=useMemo(()=>storageScope(items,folder),[items,folder]);
 const search=filter.trim().toLowerCase();
 const filtered=useMemo(()=>search?scope.filter(i=>i.path.toLowerCase().includes(search)):scope,[scope,search]);
 const rows=useMemo(()=>storageRows(filtered,folder).sort((a,b)=>{
  const delta=sort==='size'?b.bytes-a.bytes:sort==='count'?b.count-a.count:sort==='date'?b.modified-a.modified:a.name.localeCompare(b.name,'pt-BR');
  return delta||a.path.localeCompare(b.path,'pt-BR');
 }),[filtered,folder,sort]);
 const total=sum(scope),filteredTotal=sum(filtered),crumbs=storageBreadcrumbs(folder,items);
 const visible=rows.slice(offset,offset+PAGE_SIZE);
 const chosen=visible.filter(row=>selected.has(rowKey(row)));
 const allSelected=visible.length>0&&chosen.length===visible.length;
 function toggle(row:StorageRow){setSelected(old=>{const next=new Set(old);const key=rowKey(row);if(next.has(key))next.delete(key);else next.add(key);return next;});}
 function analyzeRows(list:StorageRow[],title:string){if(!list.length)return;onAnalyze({title,entries:list.map(entry)});}
 useEffect(()=>{setSelected(new Set());},[folder,offset,search,sort,items]);
 useEffect(()=>{if(folder&&!scope.length){setFolder(null);setStack([]);setOffset(0);}},[folder,scope.length]);
 useEffect(()=>{if(offset>=rows.length&&offset>0)setOffset(Math.max(0,Math.floor((rows.length-1)/PAGE_SIZE)*PAGE_SIZE));},[rows.length,offset]);
 function enter(path:string){setSelected(new Set());setStack(s=>[...s,folder]);setFolder(path);setOffset(0);}
 function back(){setSelected(new Set());const previous=stack.at(-1)??null;setStack(s=>s.slice(0,-1));setFolder(previous);setOffset(0);}
 function jump(path:string|null){setSelected(new Set());setFolder(path);setStack(path===null?[]:[null,...crumbs.filter(c=>c.path!==path&&path.startsWith(c.path+'/')).map(c=>c.path)]);setOffset(0);}
 return <section className="panel storage-panel">
 <header><div><h3>{mode==='dev'?'Explorador de desenvolvimento':'Explorador de armazenamento'}</h3><small>{scope.length.toLocaleString('pt-BR')} arquivos encontrados · {bytes(total)}</small></div><div className="tools"><div className="searchbox"><Search size={15}/><input aria-label="Buscar nesta pasta" placeholder="Buscar nesta pasta…" value={filter} onChange={e=>{setFilter(e.target.value);setOffset(0);}}/></div><select aria-label="Ordenar" value={sort} onChange={e=>{setSort(e.target.value as typeof sort);setOffset(0);}}><option value="size">Tamanho</option><option value="count">Arquivos</option><option value="name">Nome</option><option value="date">Modificação</option></select></div></header>
 <div className="storage-location"><button className="iconbtn" disabled={!folder||disabled} aria-label="Voltar pasta" onClick={back}><ArrowUp size={18}/></button><div className="storage-crumbs"><button className="iconbtn" disabled={disabled} onClick={()=>jump(null)}><Home size={15}/> Todas as pastas</button>{crumbs.map(c=><span key={c.path}><ChevronRight size={14}/><button className="iconbtn" disabled={disabled} onClick={()=>jump(c.path)}>{c.name}</button></span>)}</div></div>
 {folder&&<div className="storage-fullpath">{folder}</div>}
 <div className="storage-summary"><HardDrive size={16}/><span>{rows.length} {rows.length===1?'entrada':'entradas'} neste nível{search?' · '+filtered.length+' arquivos correspondentes':''}</span><b>{bytes(filteredTotal)}</b></div>
 <div className="storage-ai-toolbar"><small>{chosen.length?chosen.length+' entradas selecionadas · '+bytes(chosen.reduce((n,row)=>n+row.bytes,0)):'Selecione arquivos ou pastas deste nível. Pastas incluem seus descendentes.'}</small><div className="storage-ai-actions">{folder&&<button className="ai-button" disabled={disabled||!scope.length} onClick={()=>onAnalyze({title:'Pasta: '+(folder.split('/').at(-1)??folder),entries:[{kind:'folder',value:folder}]})}><Sparkles size={16}/> Analisar pasta inteira</button>}<button className="ai-button" disabled={disabled||!visible.length} onClick={()=>analyzeRows(visible,'Entradas desta página ('+visible.length+')')}><Sparkles size={16}/> Analisar página</button><button className="primary" disabled={disabled||!chosen.length} onClick={()=>analyzeRows(chosen,'Seleção ('+chosen.length+' entradas)')}><Sparkles size={16}/> Analisar selecionados</button></div></div>
 <div className="tablewrap storage-table"><table><thead><tr><th className="check"><input type="checkbox" aria-label="Selecionar todas as entradas desta página" checked={allSelected} disabled={disabled||!visible.length} onChange={()=>setSelected(allSelected?new Set():new Set(visible.map(rowKey)))}/></th><th>Pasta / arquivo</th><th>Arquivos</th><th>Tamanho identificado</th><th>Modificação{folder?'':' mais recente'}</th><th/></tr></thead><tbody>
 {visible.map(row=><tr key={row.kind+':'+row.key} className={row.kind==='folder'?'storage-folder':''}>
 <td className="check"><input type="checkbox" aria-label={'Selecionar para IA '+row.name} checked={selected.has(rowKey(row))} disabled={disabled} onChange={()=>toggle(row)}/></td><td>{row.kind==='folder'?<button className="storage-open" disabled={disabled} onClick={()=>enter(row.path)}><Folder size={19}/><div><b>{row.name}</b><small>{row.path}</small></div></button>:<div className="file"><File size={17}/><div><b>{row.name}</b><small>{row.path}</small></div></div>}</td>
 <td>{row.count.toLocaleString('pt-BR')}</td><td><div className="storage-size"><b>{bytes(row.bytes)}</b><div className="storage-meter" aria-label={ratio(row.bytes,filteredTotal).toFixed(1)+'% dos resultados'}><i style={{width:ratio(row.bytes,filteredTotal)+'%'}}/></div></div></td><td>{row.modified?new Date(row.modified*1000).toLocaleDateString('pt-BR'):'—'}</td>
 <td>{row.kind==='folder'?<div className="file-actions"><button className="ai-button" disabled={disabled} title="Analisar esta pasta e seus descendentes" onClick={()=>analyzeRows([row],'Pasta: '+row.name)}><Sparkles size={15}/> IA</button><button className="iconbtn" disabled={disabled} aria-label={'Abrir '+row.name} onClick={()=>enter(row.path)}><ChevronRight size={19}/></button></div>:<div className="file-actions"><button className="ai-button" disabled={disabled} title="Analisar com IA" onClick={()=>onAnalyze({id:row.item.id,title:row.name})}><Sparkles size={15}/> IA</button><button className="iconbtn" title="Mostrar no Finder" aria-label={'Mostrar '+row.name+' no Finder'} disabled={disabled} onClick={()=>onReveal(row.item.id)}><FolderOpen size={17}/></button></div>}</td>
 </tr>)}</tbody></table>{!visible.length&&<div className="empty"><Folder size={32}/><p>{mode==='dev'?'Nenhum artefato encontrado neste nível.':'Nenhum arquivo grande encontrado neste nível.'}</p></div>}</div>
 <div className="pagination"><span>{rows.length?offset+1:0}–{Math.min(offset+PAGE_SIZE,rows.length)} de {rows.length}</span><button aria-label="Página anterior" disabled={!offset} onClick={()=>setOffset(n=>Math.max(0,n-PAGE_SIZE))}><ChevronLeft size={17}/></button><button aria-label="Próxima página" disabled={offset+PAGE_SIZE>=rows.length} onClick={()=>setOffset(n=>n+PAGE_SIZE)}><ChevronRight size={17}/></button></div>
 <small className="storage-note">{mode==='dev'?'Totais lógicos dos arquivos identificados; podem incluir dados essenciais, SDKs e discos virtuais. Nenhuma exclusão é permitida nesta seção.':'Os totais das pastas representam apenas os arquivos de pelo menos 100 MiB encontrados na análise, não o tamanho completo das pastas.'}</small>
 </section>;
}
