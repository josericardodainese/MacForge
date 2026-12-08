import type {Item} from './types';
type Base={key:string;name:string;path:string;bytes:number;count:number;modified:number};
export type StorageRow=(Base&{kind:'folder'})|(Base&{kind:'file';item:Item});
export function storageRows(items:Item[],folder?:string|null):StorageRow[];
export function storageScope(items:Item[],folder:string|null):Item[];
export function storageBreadcrumbs(folder:string|null,items:Item[]):{name:string;path:string}[];
