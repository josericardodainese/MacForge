import type {MemoryPressure} from './types';
export const pressureLabels:Record<MemoryPressure,string>;
export type AlertState={level:MemoryPressure;since:number;last:number|null;notified:MemoryPressure|null};
export function alertDecision(state:AlertState,pressure:MemoryPressure,now:number):{state:AlertState;notify:boolean};
