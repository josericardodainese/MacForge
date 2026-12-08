export const pressureLabels={normal:'Normal',warning:'Elevada',critical:'Crítica',unknown:'Indisponível'};
// Require sustained pressure; escalation may alert again, recovery resets episode.
export function alertDecision(state,pressure,now){
 if(pressure==='normal'||pressure==='unknown')return {state:{level:pressure,since:now,last:state.last,notified:null},notify:false};
 const next=state.level===pressure?{...state}:{...state,level:pressure,since:now};
 const sustained=now-next.since>=(pressure==='critical'?5000:30000);
 const escalation=pressure==='critical'&&next.notified!=='critical';
 const interval=next.last===null||now-next.last>=300000;
 const notify=sustained&&(escalation||(interval&&next.notified!==pressure));
 if(notify){next.last=now;next.notified=pressure;}
 return {state:next,notify};
}
