// Hierarchy over the scanned candidates, not a recursive disk size measurement.
function within(path,folder){return path.startsWith(folder+'/');}
export function storageRows(items,folder=null){
 const groups=new Map(),rows=[];
 for(const item of items){
  const parent=folder??item.root;
  if(!parent||!within(item.path,parent))continue;
  const relative=item.path.slice(parent.length+1);
  const slash=relative.indexOf('/');
  if(slash===-1){
   rows.push({kind:'file',key:item.id,name:item.name,path:item.path,bytes:item.bytes,count:1,modified:item.modified,item});continue;
  }
  const name=relative.slice(0,slash),path=parent+'/'+name;
  let group=groups.get(path);
  if(!group){group={kind:'folder',key:path,name,path,bytes:0,count:0,modified:0};groups.set(path,group);}
  group.bytes+=item.bytes;group.count++;group.modified=Math.max(group.modified,item.modified);
 }
 return [...groups.values(),...rows];
}
export function storageScope(items,folder){
 return folder===null?items:items.filter(i=>within(i.path,folder));
}
export function storageBreadcrumbs(folder,items){
 if(!folder)return [];
 const root=items.find(i=>within(folder,i.root))?.root;
 if(!root)return [{name:folder.split('/').at(-1)||folder,path:folder}];
 let path=root;
 return folder.slice(root.length+1).split('/').filter(Boolean).map(name=>({name,path:path+='/'+name}));
}
