/** One native request per key; each subscriber owns only its own cancellation. */
export class SharedWork {
 private entries=new Map<string,{controller:AbortController;promise:Promise<unknown>;users:number}>();
 run<T>(key:string,work:(signal:AbortSignal)=>Promise<T>,signal?:AbortSignal):Promise<T>{
  const aborted=()=>new DOMException('Superseded work','AbortError');
  if(signal?.aborted)return Promise.reject(aborted());
  let entry=this.entries.get(key);
  if(!entry){
   const controller=new AbortController();
   entry={controller,users:0,promise:Promise.resolve().then(()=>{if(controller.signal.aborted)throw aborted();return work(controller.signal);})};
   const own=entry;this.entries.set(key,entry);
   const finished=()=>{if(this.entries.get(key)===own)this.entries.delete(key);};
   entry.promise.then(finished,finished);
  }
  entry.users++;const own=entry;
  return new Promise<T>((resolve,reject)=>{
   let done=false;
   const release=()=>{if(done)return false;done=true;signal?.removeEventListener('abort',cancel);own.users--;if(!own.users){own.controller.abort();if(this.entries.get(key)===own)this.entries.delete(key);}return true;};
   const cancel=()=>{if(release())reject(aborted());};
   signal?.addEventListener('abort',cancel,{once:true});
   own.promise.then(value=>{const cancelled=own.controller.signal.aborted;if(release()){if(cancelled)reject(aborted());else resolve(value as T);}},error=>{if(release())reject(error);});
  });
 }
 cancelPrefix(prefix:string){for(const [key,entry]of this.entries){if(key.startsWith(prefix)){entry.controller.abort();this.entries.delete(key);}}}
}

/** Conservative retained-size estimate without allocating a second JSON document. */
export function retainedBytes(value:unknown):number {
 if(value===null||value===undefined)return 8;
 if(typeof value==='string')return 32+value.length*2;
 if(typeof value!=='object')return 8;
 let bytes=64;
 if(Array.isArray(value)){for(const item of value)bytes+=8+retainedBytes(item);}
 else{for(const [key,item]of Object.entries(value))bytes+=32+key.length*2+retainedBytes(item);}
 return bytes;
}
