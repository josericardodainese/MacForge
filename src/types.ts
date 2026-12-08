export type Category='cache'|'logs'|'xcode'|'npm'|'large'|'app'|'startup';
export interface Item{id:string;name:string;path:string;root:string;category:Category;bytes:number;modified:number;cleanable:boolean}
export interface Report{items:Item[];visited:number;skipped:number;elapsedMs:number}
export interface TrashReport{moved:string[];failed:{id:string;error:string}[];bytes:number;blocked:string[];checkError:string|null}
export interface Snapshot{cpu:number;memoryUsed:number;memoryTotal:number;swapUsed:number;swapTotal:number;os:string;hostname:string;arch:string;uptime:number;disks:{mount:string;name:string;total:number;available:number}[];processes:{pid:number;name:string;cpu:number;memory:number}[]}
