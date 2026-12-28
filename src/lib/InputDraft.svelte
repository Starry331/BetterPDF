<script lang="ts">
 import {onMount} from 'svelte';
 import {invoke} from '@tauri-apps/api/core';
 import type {Language} from './types';
 import {native} from './api';
 let {id,location,revision,value,original,restore,lang}:{
   id:string;location:string;revision:number;value:string;original:string;restore:(s:string)=>void;lang:Language
 }=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 type Reply={token?:string;text?:string;changed?:boolean};
 let previous=$state<Reply>();
 let message=$state('');
 let ready=$state(false);
 let last=$state('');
 let token:string|undefined;
 let timer:ReturnType<typeof setTimeout>|undefined;
 let writes=Promise.resolve();
 let disposed=false;
 function update(action:string,text?:string){
   const req={id,request:{location,revision,original,action,text}};
   return invoke<Reply>('typing_input',{...req,request:{...req.request,token}}).then(r=>{token=r.token;return r});
 }
 function persist(text:string){
   clearTimeout(timer);timer=undefined;last=text;
   writes=writes.then(async()=>{
     await update(text===original?'drop':'save',text);
     if(text===last)message=text===original?'':t('草稿已保存到本机','Draft saved on device');
   }).catch(()=>{message=t('草稿写入失败，请勿关闭','Could not save draft. Keep this open.')});
 }
 export async function discard(){
   disposed=true;previous=undefined;clearTimeout(timer);timer=undefined;
   await writes;
   if(ready)await update('drop');
 }
 onMount(()=>{
   if(!native)return;
   last=original;
   writes=update('load').then(r=>{
     if(r.text!==undefined && r.text!==value)previous=r;
     ready=true;
   }).catch(()=>{message=t('本次输入不暂存','Input recovery unavailable')});
   return ()=>{if(!disposed && timer)persist(value)};
 });
 $effect(()=>{
   if(!ready||disposed||previous||value===last)return;
   const text=value;
   message=t('输入中…','Typing…');
   timer=setTimeout(()=>persist(text),260);
   return ()=>clearTimeout(timer);
 });
</script>
{#if previous}
 <section class="restore">
  <strong>{previous.changed?t('原文或修订已变化，请核对','Document changed. Review before applying.'):t('有未应用的输入','Unapplied input')}</strong>
  <p>{previous.text}</p>
  <button onclick={()=>{if(previous){restore(previous.text??'');previous=undefined}}}>{t('恢复到输入框','Restore to editor')}</button>
  <button onclick={()=>{previous=undefined;persist(original)}}>{t('放弃草稿','Discard draft')}</button>
 </section>
{:else if message}
 <small class="hint" role="status">{message}</small>
{/if}
<style>
 .restore{background:var(--blue-soft);padding:10px;border-radius:10px;font-size:13px}
 .restore p{max-height:120px;white-space:pre-wrap;overflow:auto;overflow-wrap:anywhere}
 .restore button{color:var(--blue);padding:6px}
</style>
