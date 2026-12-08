import {useEffect,useRef,useState,useMemo} from 'react';
import {Bell,BellOff,MemoryStick,AlertTriangle,Activity,ShieldCheck,Search} from 'lucide-react';
import {isPermissionGranted,requestPermission,sendNotification} from '@tauri-apps/plugin-notification';
import type {Snapshot} from './types';
import {bytes} from './logic.mjs';
import {alertDecision,pressureLabels,type AlertState} from './memory-logic.mjs';
function storedAlerts(){try{return localStorage.getItem('macforge.memory.alerts')==='true'}catch{return false}}
export function useMemoryAlerts(snapshot:Snapshot|null){
 const [enabled,setEnabled]=useState(storedAlerts),[error,setError]=useState(''),[busy,setBusy]=useState(false);
 const state=useRef<AlertState>({level:'unknown',since:Date.now(),last:null,notified:null});
 const lock=useRef(false);
 async function toggle(){
  if(lock.current)return;lock.current=true;setBusy(true);setError('');
  try{
   if(enabled){setEnabled(false);try{localStorage.setItem('macforge.memory.alerts','false')}catch{}return}
   let granted=await isPermissionGranted();if(!granted)granted=(await requestPermission())==='granted';
   if(!granted){setError('Autorize as notificações do MacForge nos Ajustes do Sistema.');return}
   state.current={level:'unknown',since:Date.now(),last:null,notified:null};setEnabled(true);
   try{localStorage.setItem('macforge.memory.alerts','true')}catch{}
  }catch{setError('Não foi possível verificar a permissão de notificações.')}
  finally{setBusy(false);lock.current=false;}
 }
 useEffect(()=>{
  if(!enabled||!snapshot)return;
  const result=alertDecision(state.current,snapshot.memoryPressure,Date.now());state.current=result.state;
  if(!result.notify)return;
  const largest=snapshot.memoryGroups.slice(0,3).map(g=>g.name+' ('+bytes(g.memory)+')').join(', ');
  void(async()=>{try{if(!await isPermissionGranted()){setError('Notificações desativadas pelo macOS.');return}
    await sendNotification({title:'MacForge — pressão de memória '+pressureLabels[snapshot.memoryPressure].toLowerCase(),body:'Revise os aplicativos com maior consumo: '+largest+'. Salve seu trabalho antes de fechar qualquer aplicativo.'});
   }catch{setError('Não foi possível enviar a notificação.')}})();
 },[snapshot,enabled]);
 return {enabled,error,busy,toggle};
}
type Props={snapshot:Snapshot|null;error:string;alerts:ReturnType<typeof useMemoryAlerts>};
export function MemoryGuardian({snapshot:s,error,alerts}:Props){
 const [sort,setSort]=useState<'memory'|'growth'>('memory'),[filter,setFilter]=useState('');
 const pressure=s?.memoryPressure??'unknown';
 const groups=useMemo(()=>[...(s?.memoryGroups??[])].filter(g=>g.name.toLowerCase().includes(filter.toLowerCase())).sort((a,b)=>sort==='growth'?(b.growthBytes??-Infinity)-(a.growthBytes??-Infinity)||b.memory-a.memory:b.memory-a.memory),[s,filter,sort]);
 return <div className="memory-guardian">
 {error&&<div className="alert danger" role="alert">{error}</div>}
 <section className={'panel memory-pressure '+pressure}><div className="memory-pressure-head"><div><small>PRESSÃO DE MEMÓRIA DO MACOS</small><h2><span className="pressure-dot"/> {pressureLabels[pressure]}</h2><p>{{normal:'O sistema está gerenciando a memória normalmente.',warning:'O sistema está sob pressão. Revise os aplicativos antes que o desempenho piore.',critical:'Pressão crítica. Salve seu trabalho e revise os aplicativos de maior consumo.',unknown:'A leitura nativa não está disponível.'}[pressure]}</p></div><Activity size={38}/></div></section>
 <div className="metrics"><div className="metric"><div className="metriclabel"><MemoryStick size={18}/> Memória utilizada</div><strong>{s?bytes(s.memoryUsed):'—'}</strong><small>{s?'de '+bytes(s.memoryTotal):'Aguardando sistema'}</small></div><div className="metric"><div className="metriclabel"><MemoryStick size={18}/> Swap utilizado</div><strong>{s?bytes(s.swapUsed):'—'}</strong><small>Uso de disco como memória virtual</small></div><div className="metric"><div className="metriclabel"><Activity size={18}/> Maior grupo por RAM</div><strong className="memory-top">{s?.memoryGroups[0]?.name??'—'}</strong><small>{s?.memoryGroups[0]?bytes(s.memoryGroups[0].memory):'Aguardando processos'}</small></div></div>
 <section className="panel"><header><div><h3>Monitoramento preventivo</h3><small>Notifica em pressão elevada por 30 s ou crítica por 5 s, com controle de repetição.</small></div><button className={alerts.enabled?'secondary':'primary'} disabled={alerts.busy} onClick={()=>void alerts.toggle()}>{alerts.enabled?<BellOff size={17}/>:<Bell size={17}/>} {alerts.enabled?'Desativar alertas':'Ativar alertas'}</button></header>{alerts.error&&<div className="notice" role="status">{alerts.error}</div>}<div className="notice"><ShieldCheck size={17}/> Nenhum aplicativo é fechado automaticamente. Os alertas funcionam enquanto o MacForge estiver aberto e recebendo amostras.</div></section>
 <section className="panel"><header><div><h3>Aplicativos e processos por memória</h3><small>Até 100 grupos com maior RAM residente. Crescimento observado nos últimos 10 minutos.</small></div><div className="tools"><div className="searchbox"><Search size={15}/><input aria-label="Filtrar aplicativos" placeholder="Buscar aplicativo…" value={filter} onChange={e=>setFilter(e.target.value)}/></div><select aria-label="Ordenar memória" value={sort} onChange={e=>setSort(e.target.value as typeof sort)}><option value="memory">Consumo atual</option><option value="growth">Maior crescimento</option></select></div></header>
 <div className="tablewrap memory-table"><table><thead><tr><th>Aplicativo / processo</th><th>Processos</th><th>RAM residente</th><th>Crescimento observado</th></tr></thead><tbody>{groups.map(g=><tr key={g.id}><td><b>{g.name}</b></td><td>{g.processCount}</td><td>{bytes(g.memory)}</td><td className={(g.growthBytes??0)>0?'growth-up':''}>{g.growthBytes===null?'Coletando histórico…':(g.growthBytes>0?'+':g.growthBytes<0?'−':'')+bytes(Math.abs(g.growthBytes))+' / '+Math.floor((g.growthSeconds??0)/60)+' min'}</td></tr>)}</tbody></table>{!groups.length&&<div className="empty">Nenhum processo encontrado.</div>}</div>
 <small className="storage-note">A soma de RAM residente pode contar páginas compartilhadas mais de uma vez e não equivale à coluna Memória de Aplicativos do Monitor de Atividade. Crescimento não prova vazamento; novos subprocessos também aumentam o consumo.</small>
 </section></div>;
}
