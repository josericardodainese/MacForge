import {useEffect,useState,useRef} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {Sparkles,ShieldCheck,KeyRound,RefreshCw,X} from 'lucide-react';
import type {Category} from './types';
export type Provider='openai'|'anthropic'|'gemini'|'ollama'|'litellm';
export type AiEntry={kind:'file'|'folder';value:string};
export type AiTarget=({id:string;category?:never;entries?:never}|{category:Category;id?:never;entries?:never}|{entries:AiEntry[];id?:never;category?:never})&{title:string};
export type Settings={provider:Provider;model:string;hasKey:boolean;configured:boolean;baseUrl:string|null};
type Preview={paths:string[];count:number};
type Advice={risk:'low'|'medium'|'high'|'unknown';explanation:string;recommendation:string};
const providers:Record<Provider,{label:string;example:string;destination:string}>={
 openai:{label:'OpenAI',example:'gpt-4.1-mini',destination:'api.openai.com'},
 anthropic:{label:'Anthropic',example:'claude-sonnet-4-6',destination:'api.anthropic.com'},
 gemini:{label:'Google Gemini',example:'gemini-2.5-flash',destination:'generativelanguage.googleapis.com'},
 litellm:{label:'LiteLLM Proxy',example:'modelo-do-gateway',destination:'Proxy configurado'},
 ollama:{label:'Ollama (local)',example:'llama3.2',destination:'127.0.0.1:11434'}
};
export function initialProvider():Provider{try{const p=localStorage.getItem('macforge.ai.provider');if(p&&Object.hasOwn(providers,p))return p as Provider;}catch{}return 'openai';}
const err=(e:unknown)=>e instanceof Error?e.message:String(e);
const targetArgs=(t:AiTarget)=>({id:t.id??null,category:t.category??null,entries:t.entries??null});
export function AiSettings({provider,onProvider,onClose,onStatus}:{provider:Provider;onProvider:(p:Provider)=>void;onClose:()=>void;onStatus:(settings:Settings|null)=>void}){
 const [settings,setSettings]=useState<Settings|null>(null),[model,setModel]=useState(''),[baseUrl,setBaseUrl]=useState(''),[models,setModels]=useState<string[]>([]),[key,setKey]=useState(''),[busy,setBusy]=useState(false),[loading,setLoading]=useState(true),[error,setError]=useState(''),[message,setMessage]=useState('');
 const lock=useRef(false);
 useEffect(()=>{let active=true;setLoading(true);setSettings(null);setModel('');setBaseUrl('');setModels([]);setKey('');setError('');setMessage('');invoke<Settings>('ai_settings',{providerName:provider}).then(s=>{if(active){setSettings(s);setModel(s.model);setBaseUrl(s.baseUrl??'');onStatus(s);}}).catch(e=>{if(active){setError(err(e));onStatus(null);}}).finally(()=>{if(active)setLoading(false);});return()=>{active=false;};},[provider]);
 async function run(action:'save'|'test'|'remove'|'list'){if(lock.current)return;lock.current=true;setBusy(true);setMessage('');setError('');try{
  if(action==='save'){const apiKey=key.trim()||null;setKey('');const s=await invoke<Settings>('ai_save',{providerName:provider,model,apiKey,baseUrl:provider==='litellm'?baseUrl:null});setSettings(s);onStatus(s);setModel(s.model);setBaseUrl(s.baseUrl??'');setMessage('Configuração salva no Keychain.');}
  if(action==='list'){const list=await invoke<string[]>('ai_list_models',{providerName:provider,apiKey:key.trim()||null,baseUrl:provider==='litellm'?baseUrl:null});setModels(list);setMessage(list.length?list.length+' modelos encontrados. Selecione um ou informe o ID manualmente.':'Nenhum modelo disponível para esta conexão.');}
  if(action==='test'){await invoke('ai_test',{providerName:provider});setMessage('Conexão validada.');}
  if(action==='remove'){const s=await invoke<Settings>('ai_remove',{providerName:provider});setSettings(s);onStatus(s);setModel('');setBaseUrl('');setModels([]);setKey('');setMessage('Configuração removida do Keychain.');}
 }catch(e){setError(err(e));}finally{setBusy(false);lock.current=false;}}
 return <div className="overlay"><section className="modal ai-modal" role="dialog" aria-modal="true" aria-label="Configurações de inteligência artificial"><div className="ai-heading"><KeyRound size={24}/><h2>Configurações de IA</h2><button className="iconbtn" disabled={busy} aria-label="Fechar" onClick={onClose}><X size={20}/></button></div>
 <div className="notice"><ShieldCheck size={18}/> API Keys armazenadas no Keychain do macOS, separadas por provider. O valor salvo nunca é retornado à interface.</div>
 <label className="ai-label">Provider<select value={provider} disabled={busy} onChange={e=>onProvider(e.target.value as Provider)}>{Object.entries(providers).map(([p,v])=><option key={p} value={p}>{v.label}</option>)}</select></label>
 {provider==='litellm'&&<label className="ai-label">URL base do proxy<input value={baseUrl} disabled={busy||loading} placeholder="https://gateway.exemplo.com/v1" onChange={e=>{setBaseUrl(e.target.value);setModels([]);}}/><small>HTTPS para servidores remotos; HTTP permitido apenas em loopback local.</small></label>}
 {provider!=='ollama'&&<label className="ai-label">API Key<input type="password" value={key} disabled={busy||loading} autoComplete="off" spellCheck={false} placeholder={settings?.hasKey?'Chave salva · deixe vazio para manter':'Cole sua API Key'} onChange={e=>{setKey(e.target.value);setModels([]);}}/></label>}
 <label className="ai-label">Modelo<div className="model-input"><input value={model} disabled={busy||loading} placeholder={providers[provider].example} onChange={e=>setModel(e.target.value)}/><button type="button" disabled={busy||loading||(provider==='litellm'&&!baseUrl.trim())||(!['ollama','litellm'].includes(provider)&&!settings?.hasKey&&!key.trim())} onClick={()=>void run('list')}><RefreshCw size={16} className={busy?'spin':''}/> Buscar modelos</button></div></label>
 {models.length>0&&<label className="ai-label">Modelos disponíveis<select value={models.includes(model)?model:''} disabled={busy} onChange={e=>{if(e.target.value)setModel(e.target.value);}}><option value="">Selecione um modelo ({models.length})</option>{models.map(m=><option key={m} value={m}>{m}</option>)}</select><small>Nem todos os modelos listados suportam análise de texto. Use Testar conexão após salvar.</small></label>}
 <small>{provider==='ollama'?'Ollama deve estar executando localmente e o modelo já instalado. Nenhuma chave é necessária.':'Destino: '+(provider==='litellm'?baseUrl||'Proxy ainda não configurado':providers[provider].destination)+'. Requisições podem gerar custos.'}</small>
 {error&&<div className="alert danger" role="alert">{error}</div>}{message&&<div className="notice" role="status">{message}</div>}
 <div className="modalactions ai-settings-actions"><button disabled={busy||loading||!settings?.configured} onClick={()=>void run('remove')}>Remover</button><button disabled={busy||loading||!settings?.configured||model!==settings.model||!!key||(provider==='litellm'&&baseUrl!==settings.baseUrl)} onClick={()=>void run('test')}>Testar conexão</button><button className="primary" disabled={busy||loading||!model.trim()||(!['ollama','litellm'].includes(provider)&&!settings?.hasKey&&!key.trim())||(provider==='litellm'&&!baseUrl.trim())} onClick={()=>void run('save')}>{busy?'Aguarde…':'Salvar no Keychain'}</button></div>
 </section></div>
}
export function AiReview({provider,target,onClose,onSettings}:{provider:Provider;target:AiTarget;onClose:()=>void;onSettings:()=>void}){
 const [preview,setPreview]=useState<Preview|null>(null),[settings,setSettings]=useState<Settings|null>(null),[advice,setAdvice]=useState<Advice|null>(null),[loading,setLoading]=useState(true),[busy,setBusy]=useState(false),[error,setError]=useState('');
 const lock=useRef(false);
 useEffect(()=>{let active=true;Promise.all([invoke<Preview>('ai_preview',targetArgs(target)),invoke<Settings>('ai_settings',{providerName:provider})]).then(([p,s])=>{if(active){setPreview(p);setSettings(s);}}).catch(e=>{if(active)setError(err(e));}).finally(()=>{if(active)setLoading(false);});return()=>{active=false;};},[provider,target]);
 async function analyze(){if(!preview||lock.current)return;lock.current=true;setBusy(true);setError('');setAdvice(null);try{setAdvice(await invoke<Advice>('ai_analyze',{providerName:provider,...targetArgs(target),paths:preview.paths,count:preview.count}));}catch(e){setError(err(e));}finally{setBusy(false);lock.current=false;}}
 return <div className="overlay"><section className="modal ai-modal" role="dialog" aria-modal="true" aria-label="Analisar com inteligência artificial"><div className="ai-heading"><Sparkles size={24}/><h2>Analisar com IA</h2><button className="iconbtn" disabled={busy} aria-label="Fechar" onClick={onClose}><X size={20}/></button></div><p className="ai-target">{target.title}</p>
 <div className="notice"><ShieldCheck size={18}/> Análise consultiva, não autorização de exclusão. A IA não altera arquivos nem marca itens para limpeza.</div>
 {loading&&<p>Preparando caminhos anonimizados…</p>}
 {preview&&<><div className="ai-preview-title"><b>{preview.count.toLocaleString('pt-BR')} itens · {preview.paths.length} padrões únicos</b><small>Destino: {provider==='litellm'?settings?.baseUrl??'Proxy não configurado':providers[provider].destination}</small></div><pre className="ai-paths">{JSON.stringify(preview.paths,null,2)}</pre><p>Somente os caminhos acima e instruções de classificação serão enviados. Nomes desconhecidos são ocultados. Nenhum conteúdo de arquivo é lido para a IA. {target.category||target.entries?'A recomendação é sobre os padrões enviados; arquivos com o mesmo caminho anonimizado são agrupados.':''}</p></>}
 {error&&<div className="alert danger" role="alert">{error}</div>}
 {advice&&<div className="ai-advice"><b>Risco estimado: {{low:'Baixo',medium:'Moderado',high:'Alto',unknown:'Indeterminado'}[advice.risk]}</b><p>{advice.explanation}</p><b>Recomendação</b><p>{advice.recommendation}</p><small>Valide manualmente. Risco baixo não significa que a exclusão seja segura.</small></div>}
 <div className="modalactions"><button disabled={busy} onClick={onClose}>Fechar</button>{!settings?.configured&&!loading?<button onClick={onSettings}>Configurar provider</button>:<button className="primary" disabled={!preview||!settings?.configured||busy||loading} onClick={()=>void analyze()}>{busy?<RefreshCw className="spin" size={17}/>:<Sparkles size={17}/>} {busy?'Analisando…':advice?'Analisar novamente':'Confirmar envio e analisar'}</button>}</div>
 </section></div>
}
