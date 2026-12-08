import {useEffect,useRef,useState,useMemo} from 'react';
import {Bell,BellOff,MemoryStick,AlertTriangle,Activity,ShieldCheck,Search} from 'lucide-react';
import {isPermissionGranted,requestPermission} from '@tauri-apps/plugin-notification';
import {invoke} from '@tauri-apps/api/core';
import type {Snapshot,MemoryOptimization,MemoryHistoryPoint} from './types';
import {bytes} from './logic.mjs';
import {pressureLabels} from './memory-logic.mjs';
function storedAlerts(){try{return localStorage.getItem('macforge.memory.alerts')==='true'}catch{return false}}
export function useMemoryAlerts(){
 const [enabled,setEnabled]=useState(storedAlerts),[error,setError]=useState(''),[busy,setBusy]=useState(false);
 const lock=useRef(false);
 // Restore the previous preference once the webview starts; the Rust worker
 // then owns all alert timing and delivery, including while hidden.
 useEffect(()=>{let active=true;invoke('set_memory_alerts',{enabled:storedAlerts()}).catch(()=>{if(active)setError('Não foi possível restaurar os alertas de memória.');});return()=>{active=false;};},[]);
 async function toggle(){
  if(lock.current)return;lock.current=true;setBusy(true);setError('');
  try{
   const next=!enabled;
   if(next){let granted=await isPermissionGranted();if(!granted)granted=(await requestPermission())==='granted';if(!granted){setError('Autorize as notificações do MacForge nos Ajustes do Sistema.');return}}
   await invoke('set_memory_alerts',{enabled:next});setEnabled(next);
   try{localStorage.setItem('macforge.memory.alerts',String(next))}catch{}
  }catch{setError('Não foi possível alterar os alertas de memória.')}
  finally{setBusy(false);lock.current=false;}
 }
 return {enabled,error,busy,toggle};
}
type Props={snapshot:Snapshot|null;error:string;alerts:ReturnType<typeof useMemoryAlerts>;onOptimize:()=>Promise<MemoryOptimization>;optimizing:boolean;inventoryCount:number};
function formatGrowth(n:number|null,seconds:number|null){
 if(n===null||seconds===null)return 'Coletando…';
 return (n>0?'+':n<0?'−':'')+bytes(Math.abs(n))+' / '+(seconds>=3600?(seconds/3600).toFixed(1)+' h':Math.floor(seconds/60)+' min');
}
function Timeline({points,total}:{points:MemoryHistoryPoint[];total:number}){
 if(points.length<2)return <div className="empty">Coletando histórico (uma amostra a cada cinco minutos).</div>;
 const min=points[0].epoch,max=points.at(-1)!.epoch,scale=Math.max(1,total,...points.map(p=>p.swap));
 const line=(key:'used'|'swap')=>points.map(p=>((p.epoch-min)/Math.max(1,max-min)*600).toFixed(1)+','+(110-Math.min(1,p[key]/scale)*100).toFixed(1)).join(' ');
 return <><svg className="memory-timeline" viewBox="0 0 600 120" preserveAspectRatio="none" role="img" aria-label="Histórico de memória e swap"><path d="M0 10H600 M0 60H600 M0 110H600" stroke="currentColor" opacity=".18" strokeDasharray="4 4" fill="none"/><polyline points={line('used')} fill="none" stroke="#8ed3ff" strokeWidth="2" vectorEffect="non-scaling-stroke"/><polyline points={line('swap')} fill="none" stroke="#f3c36b" strokeWidth="2" vectorEffect="non-scaling-stroke"/></svg><div className="memory-legend"><span>RAM utilizada</span><span>Swap</span><small>{new Date(min*1000).toLocaleString('pt-BR')} – {new Date(max*1000).toLocaleString('pt-BR')}</small></div></>;
}
export function MemoryGuardian({snapshot:s,error,alerts,onOptimize,optimizing,inventoryCount}:Props){
 const [sort,setSort]=useState<'memory'|'growth'|'long'|'quiet'>('memory'),[filter,setFilter]=useState(''),[confirm,setConfirm]=useState(false),[optimization,setOptimization]=useState<MemoryOptimization|null>(null),[optError,setOptError]=useState('');
 async function optimize(){setOptError('');setOptimization(null);try{setOptimization(await onOptimize());setConfirm(false);}catch(e){setOptError(String(e));}}
 const pressure=s?.memoryPressure??'unknown';
 const groups=useMemo(()=>[...(s?.memoryGroups??[])].filter(g=>g.name.toLowerCase().includes(filter.toLowerCase())).sort((a,b)=>sort==='growth'?(b.growthBytes??-Infinity)-(a.growthBytes??-Infinity)||b.memory-a.memory:sort==='long'?(b.longGrowthBytes??-Infinity)-(a.longGrowthBytes??-Infinity)||b.memory-a.memory:sort==='quiet'?b.lowCpuSeconds-a.lowCpuSeconds||b.memory-a.memory:b.memory-a.memory),[s,filter,sort]);
 return <div className="memory-guardian">
 {error&&<div className="alert danger" role="alert">{error}</div>}
 <section className={'panel memory-pressure '+pressure}><div className="memory-pressure-head"><div><small>PRESSÃO DE MEMÓRIA DO MACOS</small><h2><span className="pressure-dot"/> {pressureLabels[pressure]}</h2><p>{{normal:'O sistema está gerenciando a memória normalmente.',warning:'O sistema está sob pressão. Revise os aplicativos antes que o desempenho piore.',critical:'Pressão crítica. Salve seu trabalho e revise os aplicativos de maior consumo.',unknown:'A leitura nativa não está disponível.'}[pressure]}</p></div><Activity size={38}/></div></section>
 <div className="metrics"><div className="metric"><div className="metriclabel"><MemoryStick size={18}/> Memória utilizada</div><strong>{s?bytes(s.memoryUsed):'—'}</strong><small>{s?'de '+bytes(s.memoryTotal):'Aguardando sistema'}</small></div><div className="metric"><div className="metriclabel"><MemoryStick size={18}/> Swap utilizado</div><strong>{s?bytes(s.swapUsed):'—'}</strong><small>Uso de disco como memória virtual</small></div><div className="metric"><div className="metriclabel"><Activity size={18}/> Maior grupo por RAM</div><strong className="memory-top">{s?.memoryGroups[0]?.name??'—'}</strong><small>{s?.memoryGroups[0]?bytes(s.memoryGroups[0].memory):'Aguardando processos'}</small></div></div>
 <section className="panel"><header><div><h3>Composição da memória</h3><small>Contadores nativos do macOS · valores aproximados, não idênticos ao Monitor de Atividade.</small></div></header>
 <div className="metrics memory-breakdown">{[{name:'Aplicativos (estimativa)',value:s?.vmMemory?.appEstimate},{name:'Residente / wired',value:s?.vmMemory?.wired},{name:'Comprimida',value:s?.vmMemory?.compressed},{name:'Páginas de arquivos',value:s?.vmMemory?.fileBacked},{name:'Purgável',value:s?.vmMemory?.purgeable},{name:'MacForge (processo Rust)',value:s?.ownRss}].map(m=><div className="metric" key={m.name}><div className="metriclabel">{m.name}</div><strong>{m.value==null?'—':bytes(m.value)}</strong></div>)}</div><small>As categorias podem se sobrepor. A estimativa de aplicativos usa páginas anônimas menos purgáveis; não é a métrica oficial App Memory.</small></section>
 <section className="panel"><header><div><h3>Otimizar memória do MacForge</h3><small>Liberação automática de memória ociosa do próprio processo sob pressão, sem descartar a análise.</small></div><button className="primary" disabled={optimizing} onClick={()=>{setConfirm(true);setOptError('');}}><MemoryStick size={17}/> Otimizar agora</button></header><p>Otimização manual descarta o inventário de arquivos do Smart Scan e solicita ao alocador do macOS a devolução de memória ociosa. Não apaga arquivos pessoais nem fecha aplicativos.</p>
 {confirm&&<div className="notice memory-confirm"><div><b>Descartar {inventoryCount.toLocaleString('pt-BR')} registros do Smart Scan?</b><p>Será necessário realizar uma nova análise para inspecionar ou limpar arquivos.</p></div><button disabled={optimizing} onClick={()=>setConfirm(false)}>Cancelar</button><button className="primary" disabled={optimizing} onClick={()=>void optimize()}>{optimizing?'Otimizando…':'Confirmar otimização'}</button></div>}
 {optError&&<div className="alert danger" role="alert">{optError}</div>}
 {optimization&&<div className="notice" role="status"><ShieldCheck size={17}/><div><b>{optimization.discardedItems.toLocaleString('pt-BR')} registros descartados · {bytes(optimization.allocatorReleasedBytes)} devolvidos pelo alocador nativo</b><p>O WebKit pode liberar suas referências posteriormente; a variação da RAM total não é garantida.</p></div></div>}
 </section>
 <section className="panel"><header><div><h3>Histórico de memória e swap · até 24 horas</h3><small>Enquanto o MacForge estiver executando; não persistido após encerrar.</small></div></header><Timeline points={s?.memoryHistory??[]} total={s?.memoryTotal??0}/></section>
 <section className="panel"><header><div><h3>Monitoramento preventivo</h3><small>Notifica em pressão elevada por 30 s ou crítica por 5 s, com controle de repetição.</small></div><button className={alerts.enabled?'secondary':'primary'} disabled={alerts.busy} onClick={()=>void alerts.toggle()}>{alerts.enabled?<BellOff size={17}/>:<Bell size={17}/>} {alerts.enabled?'Desativar alertas':'Ativar alertas'}</button></header>{alerts.error&&<div className="notice" role="status">{alerts.error}</div>}<div className="notice"><ShieldCheck size={17}/> Nenhum aplicativo é fechado automaticamente. Os alertas continuam funcionando com a janela fechada e o MacForge na barra de menus. A entrega depende das permissões do macOS.</div></section>
 <section className="panel"><header><div><h3>Aplicativos e processos por memória</h3><small>Até 100 grupos com maior RAM residente. Crescimento em até 10 minutos e 24 horas. CPU baixa não significa aplicativo sem uso.</small></div><div className="tools"><div className="searchbox"><Search size={15}/><input aria-label="Filtrar aplicativos" placeholder="Buscar aplicativo…" value={filter} onChange={e=>setFilter(e.target.value)}/></div><select aria-label="Ordenar memória" value={sort} onChange={e=>setSort(e.target.value as typeof sort)}><option value="memory">Consumo atual</option><option value="growth">Crescimento recente</option><option value="long">Crescimento longo</option><option value="quiet">CPU baixa há mais tempo</option></select></div></header>
 <div className="tablewrap memory-table"><table><thead><tr><th>Aplicativo / processo</th><th>Processos</th><th>RAM residente</th><th>Crescimento recente</th><th>Crescimento longo</th><th>CPU / atividade</th></tr></thead><tbody>{groups.map(g=><tr key={g.id}><td><b>{g.name}</b></td><td>{g.processCount}</td><td>{bytes(g.memory)}</td><td className={(g.growthBytes??0)>0?'growth-up':''}>{formatGrowth(g.growthBytes,g.growthSeconds)}</td><td className={(g.longGrowthBytes??0)>0?'growth-up':''}>{formatGrowth(g.longGrowthBytes,g.longGrowthSeconds)}{(g.longGrowthBytes??0)>=536870912&&(g.longGrowthSeconds??0)>=1800&&<small className="memory-trend">Crescimento elevado · investigar</small>}</td><td>{g.cpu.toFixed(1)}%{g.lowCpuSeconds>=300&&<small className="memory-trend">CPU baixa há {Math.floor(g.lowCpuSeconds/60)} min</small>}</td></tr>)}</tbody></table>{!groups.length&&<div className="empty">Nenhum processo encontrado.</div>}</div>
 <small className="storage-note">A soma de RAM residente pode contar páginas compartilhadas mais de uma vez e não equivale à coluna Memória de Aplicativos do Monitor de Atividade. Crescimento não prova vazamento; novos subprocessos também aumentam o consumo.</small>
 </section></div>;
}
