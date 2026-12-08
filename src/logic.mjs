export function bytes(n){if(!Number.isFinite(n)||n<0)return '—';const units=['B','KiB','MiB','GiB','TiB'];let i=0;while(n>=1024&&i<units.length-1){n/=1024;i++;}return n.toFixed(i===0?0:1)+' '+units[i];}
export function sum(items){return items.reduce((n,i)=>n+i.bytes,0);}
export function eligibleSelection(items,ids){const selected=new Set(ids);return items.filter(i=>i.cleanable&&selected.has(i.id));}
export function ratio(n,d){return d>0?Math.min(100,Math.max(0,n/d*100)):0;}
