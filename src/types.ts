export type Category='cache'|'logs'|'xcode'|'npm'|'large'|'app'|'startup'|`dev:${string}`;
export interface Item{id:string;name:string;path:string;root:string;category:Category;bytes:number;modified:number;cleanable:boolean}
export interface DevTool{id:Category;name:string;description:string;installationDetected:boolean;roots:string[]}
export interface Report{items:Item[];visited:number;skipped:number;elapsedMs:number;devTools:DevTool[]}
export interface TrashReport{moved:string[];failed:{id:string;error:string}[];bytes:number;blocked:string[];checkError:string|null}
export interface VmMemory{wired:number;compressed:number;fileBacked:number;anonymous:number;purgeable:number;appEstimate:number}
export interface MemoryHistoryPoint{epoch:number;used:number;swap:number;pressure:MemoryPressure}
export interface MemoryOptimization{discardedItems:number;allocatorReleasedBytes:number}
export interface Snapshot{vmMemory:VmMemory|null;memoryHistory:MemoryHistoryPoint[];ownRss:number|null;memoryPressure:MemoryPressure;memoryGroups:MemoryGroup[];cpu:number;memoryUsed:number;memoryTotal:number;swapUsed:number;swapTotal:number;os:string;hostname:string;arch:string;uptime:number;disks:{mount:string;name:string;total:number;available:number}[];processes:{pid:number;name:string;cpu:number;memory:number}[]}

export type MemoryPressure='normal'|'warning'|'critical'|'unknown';
export interface MemoryGroup{id:number;name:string;memory:number;processCount:number;growthBytes:number|null;growthSeconds:number|null;longGrowthBytes:number|null;longGrowthSeconds:number|null;cpu:number;lowCpuSeconds:number}
