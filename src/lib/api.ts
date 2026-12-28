import {invoke,convertFileSrc} from '@tauri-apps/api/core';
import type { DocumentSession, PageData, SearchHit, Task } from './types';
export const imageUrl=(token:string)=>convertFileSrc(token,'bpdf-image');
export const native = '__TAURI_INTERNALS__' in window;
import {WorkQueue,BoundedCache} from './work-queue';
const renderQueue=new WorkQueue(2),textQueue=new WorkQueue(1);
// Keep only revision-specific results. Repeated searches no longer cross IPC.
const searchCache=new BoundedCache<SearchHit[]>(2*1024*1024,16);
async function findText(id:string,query:string,revision?:number,fuzzy=false){
 searches.get(id)?.abort();
 const key=revision===undefined?null:id+':'+revision+':'+Number(fuzzy)+':'+query.trim();
 const cached=key&&searchCache.get(key);
 if(cached)return cached;
 const controller=new AbortController();
 searches.set(id,controller);
 try{
  const hits=await request<SearchHit[]>('search_document',{id,query,revision,fuzzy},controller.signal);
  if(key&&!controller.signal.aborted&&hits.length<=2000)searchCache.put(key,hits,retainedBytes(hits)+key.length*2);
  return hits;
 }finally{if(searches.get(id)===controller)searches.delete(id);}
}
const pageCache=new BoundedCache<PageData>(4*1024*1024,24);
import {SharedWork,retainedBytes} from './shared-work';
const shared=new SharedWork();const searches=new Map<string,AbortController>();const previews=new Map<string,AbortController>();
function request<T>(command:string,args:Record<string,unknown>,signal?:AbortSignal):Promise<T>{
 const requestId=crypto.randomUUID();
 if(signal?.aborted)return Promise.reject(new DOMException('Superseded work','AbortError'));
 const cancel=()=>{void invoke('cancel_request',{requestId}).catch(()=>{});};
 signal?.addEventListener('abort',cancel,{once:true});
 return invoke<T>(command,{...args,requestId}).then(value=>{if(signal?.aborted)throw new DOMException('Superseded work','AbortError');return value;}).finally(()=>signal?.removeEventListener('abort',cancel));
}
async function renderPage(id:string,page:number,scale:number,signal?:AbortSignal,thumbnail=false,revision=0){
 scale=Math.round(scale*20)/20;
 return shared.run(`${id}:render:${revision}:${page}:${scale}`,controller=>renderQueue.run(()=>request<string>('render_page',{id,page,scale,revision,thumbnail},controller).then(imageUrl),thumbnail?1:0,controller),signal);
}
function pageData(id:string,page:number,revision=0,signal?:AbortSignal,includeChars=false){
 const key=`${id}:text:${revision}:${page}:${includeChars?1:0}`,cached=pageCache.get(key);
 if(signal?.aborted)return Promise.reject(new DOMException('Superseded work','AbortError'));
 if(cached)return Promise.resolve(cached);
 return shared.run(key,controller=>textQueue.run(()=>request<PageData>('page_data',{id,page,includeChars,revision},controller),0,controller).then(data=>{if(!controller.aborted)pageCache.put(key,data,retainedBytes(data));return data;}),signal);
}
export const api = {
 open:(path:string,password='')=>invoke<DocumentSession>('open_document',{path,password}),
 close:(id:string)=>{shared.cancelPrefix(id+':');previews.get(id)?.abort();previews.delete(id);searches.get(id)?.abort();searches.delete(id);pageCache.clearPrefix(id+':');searchCache.clearPrefix(id+':');return invoke('close_document',{id});},
 render:renderPage,
 page:pageData,
 search:findText,
 cancelSearch:(id:string)=>{searches.get(id)?.abort();searches.delete(id);},
 previewEdit:(id:string,edit:Record<string,unknown>,revision:number)=>{previews.get(id)?.abort();const controller=new AbortController();previews.set(id,controller);return request<string>('preview_edit',{id,edit,revision},controller.signal).then(imageUrl).finally(()=>{if(previews.get(id)===controller)previews.delete(id);});},
 cancelPreview:(id:string)=>{previews.get(id)?.abort();previews.delete(id);},
 edit:(id:string,edit:Record<string,unknown>,expectedRevision?:number)=>invoke<DocumentSession>('edit_document',{id,edit,expectedRevision}),
 history:(id:string,direction:string)=>invoke<DocumentSession>('document_history',{id,direction}),
 save:(id:string,output:string)=>invoke('save_document',{id,output}),
 submit:(tool:string,inputs:string[],output:string,options:Record<string,unknown>)=>invoke<string>('submit_task',{tool,inputs,output,options}),
 cancel:(id:string)=>invoke<Task|null>('cancel_task',{id}),
 tasks:()=>invoke<Task[]>('list_tasks'),
 clearTaskHistory:(ids:string[])=>invoke<void>('clear_task_history',{ids}),
 capabilities:()=>invoke<Record<string,boolean>>('capabilities'),
 preview:(tool:string,inputs:string[],options:Record<string,unknown>,signal?:AbortSignal)=>request<{remaining?:[number,number]|null;pages:number;selected:number;message:string;original?:string;image?:string;affected?:number;instances?:number;sampleSizes?:[number,number]|null}>('preview_task',{tool,inputs,options},signal).then(v=>({...v,original:v.original?imageUrl(v.original):undefined,image:v.image?imageUrl(v.image):undefined})),
 print:(id:string)=>invoke('print_document',{id})
};
