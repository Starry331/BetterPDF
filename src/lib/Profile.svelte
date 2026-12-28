<script lang="ts">
 import {confirm,message} from '@tauri-apps/plugin-dialog';
 import {invoke} from '@tauri-apps/api/core';
 let stats=$state<{cacheBytes:number;drafts:number;draftBytes:number;recoveries:number;recoveryBytes:number}>();
 let measuring=$state(false);
 const bytes=(n:number)=>n<1024?n+' B':n<1048576?(n/1024).toFixed(1)+' KB':(n/1048576).toFixed(1)+' MB';
 async function storage(clearCache=false){
   if(measuring)return;
   page='storage';measuring=true;error='';
   try{stats=await invoke('local_storage',{clearCache})}
   catch{error=t('无法读取本机存储','Could not inspect local storage')}
   finally{measuring=false}
 }
 async function clearDrafts(){
   if(!await confirm(t('删除未应用的输入草稿？已保存的文档和历史记录将保留。','Discard unapplied drafts? Saved documents and history will be kept.')))return;
   try{await invoke('typing_input',{id:'',request:{action:'clear'}});await storage()}catch{await message(t('无法清理草稿','Could not clear drafts'))}
 }
 import {UserRound, Settings2, BookOpen, Command, History, CheckCheck, ChevronRight, Star, Trash2, X, ArrowLeft, Camera} from 'lucide-svelte';
 import {tools} from './catalog';
 import type {Task,Language} from './types';
 type Action='settings'|'shortcuts'|'guide'|'tasks';
 let {lang,version,recent,tasks,recording=$bindable(),visible=$bindable(),pinned=$bindable(),defaults,navigate,reopen,clear,blocked}:{
   lang:Language;version:string;recent:{path:string;name:string}[];tasks:Task[];
   recording:boolean;visible:boolean;pinned:string[];defaults:string[];
   navigate:(action:Action)=>void;reopen:(path:string)=>void;clear:()=>void;blocked:boolean
 }=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 const read=(key:string)=>{try{return localStorage.getItem(key)||''}catch{return ''}};
 let avatar=$state(read('bpdf-avatar'));
 let name=$state(read('bpdf-name'));
 let dialog:HTMLDialogElement;
 let input=$state<HTMLInputElement>();
 let opened=$state(false);
 let page=$state<'main'|'recent'|'tools'|'clear'|'storage'>('main');
 let error=$state('');
 let loading=$state(false);
 function store(key:string,value:string){
   try{if(value)localStorage.setItem(key,value);else localStorage.removeItem(key);return true}
   catch{error=t('无法保存，请检查本机存储空间','Could not save to local storage');return false}
 }
 function show(){
   error='';page='main';opened=true;dialog.showModal();
 }
 $effect(()=>{if(blocked && opened)dialog.close()});
 function go(action:Action){dialog.close();navigate(action)}
 async function photo(){
   if(!input)return;
   const file=input.files?.[0];input.value='';
   if(!file || loading)return;
   error='';
   if(file.size>8*1024*1024||!['image/png','image/jpeg','image/webp'].includes(file.type)){
     error=t('请选择 8 MB 以内的 PNG、JPEG 或 WebP 图片','Choose PNG, JPEG or WebP up to 8 MB');return;
   }
   loading=true;
   const url=URL.createObjectURL(file);
   try{
     const image=new Image();image.src=url;await image.decode();
     const w=image.naturalWidth,h=image.naturalHeight,size=Math.min(w,h);
     const canvas=document.createElement('canvas');canvas.width=canvas.height=160;
     canvas.getContext('2d')!.drawImage(image,(w-size)/2,(h-size)/2,size,size,0,0,160,160);
     const data=canvas.toDataURL('image/png');
     if(store('bpdf-avatar',data))avatar=data;
   }catch{error=t('图片无法读取','Unable to read image')}
   finally{URL.revokeObjectURL(url);loading=false}
 }
 function reorder(index:number,id:string){
   const next=[...pinned],other=next.indexOf(id);
   if(other>=0)next[other]=next[index];
   next[index]=id;
   if(store('bpdf-quick-tools',next.join(',')))pinned=next;
 }
</script>
{#snippet portrait(size:number)}
 {#if avatar.startsWith('data:image/png;base64,')}<img alt="" src={avatar} width={size} height={size}/>{:else}<UserRound size={size*.57}/>{/if}
{/snippet}
<button class="profile-trigger" title={t('我的','Profile')} aria-label={t('我的','Profile')} aria-haspopup="dialog" aria-expanded={opened} onclick={show}>{@render portrait(32)}</button>
<dialog class="profile" bind:this={dialog} aria-label={t('我的','Profile')} onclose={()=>opened=false}
 onpointerdown={e=>{if(e.target===dialog)dialog.close()}}>
 {#if opened}
  <div class="body">
   <header>
    {#if page!=='main'}<button class="icon-button" aria-label={t('返回','Back')} onclick={()=>page='main'}><ArrowLeft size={16}/></button>{/if}
    <strong>{page==='storage'?t('本机存储','Device storage'):page==='recent'?t('最近打开','Recent files'):page==='tools'?t('自定义常用工具','Customize shortcuts'):page==='clear'?t('清空记录','Clear history'):t('我的','Profile')}</strong>
    <button class="icon-button" aria-label={t('关闭','Close')} onclick={()=>dialog.close()}><X size={17}/></button>
   </header>
   {#if error}<p role="alert">{error}</p>{/if}
   {#if page==='main'}
    <div class="identity">
     <input type="file" accept="image/png,image/jpeg,image/webp" bind:this={input} hidden onchange={photo}/>
     <button class="pic" disabled={loading} aria-label={t('更换头像','Choose picture')} onclick={()=>input?.click()}>{@render portrait(56)}<i><Camera size={12}/></i></button>
     <div>
      <input class="name" aria-label={t('本机昵称','Local name')} placeholder={t('我的工作区','My workspace')} maxlength="24" bind:value={name} onchange={()=>store('bpdf-name',name.trim())}/>
      <small>{t('仅保存在本机','Only on this device')}{#if avatar} · <button disabled={loading} onclick={()=>{if(store('bpdf-avatar',''))avatar=''}}>{t('移除头像','Remove picture')}</button>{/if}</small>
     </div>
    </div>
    <div class="group">
     <button onclick={()=>page='recent'}><History size={17}/>{t('最近打开','Recent files')}<small>{recent.length}</small><ChevronRight size={14}/></button>
     <button onclick={()=>go('tasks')}><CheckCheck size={17}/>{t('处理记录与保存路径','Tasks and output paths')}<small>{tasks.length}</small><ChevronRight size={14}/></button>
    </div>
    <div class="group">
     <button onclick={()=>page='tools'}><Star size={17}/>{t('自定义常用工具','Customize shortcuts')}</button>
     <button onclick={()=>go('settings')}><Settings2 size={17}/>{t('设置与个性化','Settings and appearance')}</button>
     <button onclick={()=>go('shortcuts')}><Command size={17}/>{t('键盘快捷键','Keyboard shortcuts')}</button>
     <button onclick={()=>go('guide')}><BookOpen size={17}/>{t('新手教程','Quick tour')}</button>
    </div>
    <div class="group">
     <label>{t('记录最近打开的文件和页码','Remember recent files and pages')}<input type="checkbox" checked={recording} onchange={e=>{if(store('bpdf-record-recent',String(e.currentTarget.checked)))recording=e.currentTarget.checked}}/></label>
     <label>{t('首页显示最近打开','Show recent files on Home')}<input type="checkbox" checked={visible} onchange={e=>{if(store('bpdf-show-recent',String(e.currentTarget.checked)))visible=e.currentTarget.checked}}/></label>
    </div>
    <button onclick={()=>storage()}>{t('本机存储与草稿','Storage and drafts')}<ChevronRight size={15}/></button>
    <footer><button onclick={()=>page='clear'}><Trash2 size={14}/>{t('清空记录','Clear history')}</button><small>BPDF {version}</small></footer>
   {:else if page==='storage'}
    {#if measuring}<p>{t('正在统计…','Calculating…')}</p>{/if}
    {#if stats}
     <div class="group">
      <button disabled={measuring||!stats.cacheBytes} onclick={()=>storage(true)}><Trash2 size={15}/>{t('清理预览缓存','Clear preview cache')} · {bytes(stats.cacheBytes)}</button>
      <button disabled={blocked||measuring||!stats.draftBytes} onclick={clearDrafts}><Trash2 size={15}/>{t('清除输入草稿','Clear typing drafts')} ({stats.drafts}) · {bytes(stats.draftBytes)}</button>
      <p>{t('自动恢复副本','Recovery files')} ({stats.recoveries}) · {bytes(stats.recoveryBytes)}</p>
     </div>
     <p>{t('清理缓存仅释放可重新生成的页面与内容。恢复副本请在主页单独管理，原文件和历史记录始终保留。','Clearing cache removes regenerable page data. Manage recovery files separately on Home. Originals and history are kept.')}</p>
    {/if}
   {:else if page==='recent'}
    <div class="group">
     {#each recent as file}
      <button title={file.path} onclick={()=>{dialog.close();reopen(file.path)}}><span>{file.name}<small>{file.path}</small></span></button>
     {:else}<p>{t('还没有打开过文件','No recent files')}</p>{/each}
    </div>
   {:else if page==='tools'}
    <p>{t('重复选择已有工具可交换位置。','Choose a tool already on Home to swap positions.')}</p>
    <div class="group">
     {#each pinned as id,i}
      <label>{i+1}<select value={id} onchange={e=>reorder(i,e.currentTarget.value)}>{#each tools as tool}<option value={tool.id}>{tool[lang]}</option>{/each}</select></label>
     {/each}
    </div>
    <button class="text-button" onclick={()=>{if(store('bpdf-quick-tools',''))pinned=[...defaults]}}>{t('恢复默认顺序','Reset shortcuts')}</button>
   {:else}
    <p>{t('将清除最近打开的文件记录、阅读位置和已结束任务的记录。所有文件和进行中的任务都会保留。','Clear recent files, reading positions and finished tasks. Your files and running tasks will be kept.')}</p>
    <footer><button onclick={()=>page='main'}>{t('取消','Cancel')}</button><button class="erase" onclick={()=>{dialog.close();clear()}}>{t('确认清空','Clear history')}</button></footer>
   {/if}
  </div>
 {/if}
</dialog>
<style>
 .profile-trigger,.pic{display:grid;place-items:center;padding:0;border-radius:50%;background:var(--blue-soft);color:var(--blue)}
 .profile-trigger{position:fixed;top:6px;right:14px;width:32px;height:32px;z-index:9;box-shadow:0 0 0 1px var(--line)}
 .profile-trigger:hover,.pic:hover{box-shadow:0 0 0 2px var(--blue)}
 img{border-radius:50%}
 .profile{position:fixed;margin:0;inset:46px 10px auto auto;border:1px solid var(--line);border-radius:19px;padding:0;box-shadow:var(--shadow);color:var(--text);background:var(--surface);width:min(358px,94vw);max-height:calc(100dvh - 58px);overscroll-behavior:contain}
 .profile:focus{outline:none}
 .profile::backdrop{background:#14243921}
 @media(prefers-reduced-motion:no-preference){.profile[open]{animation:pop .14s ease-out}}
 @keyframes pop{from{opacity:0;transform:translateY(-6px)}}
 .body{padding:14px 16px}
 header,footer,footer button,.identity,label,.group button{display:flex;align-items:center;gap:10px}
 header strong{flex:1;font-size:16px}
 .identity{margin:14px 0 18px}
 .pic{position:relative;width:56px;height:56px;flex-shrink:0}
 i{display:grid;place-items:center;position:absolute;bottom:-2px;right:-2px;border-radius:50%;width:20px;height:20px;background:var(--blue);color:white}
 .identity div{min-width:0}
 .name{max-width:100%;padding:4px 6px;background:transparent;border:1px solid transparent;font-size:16px;font-weight:600;color:inherit}
 .name:hover,.name:focus{border-color:var(--line)}
 .name::placeholder{color:var(--text)}
 .identity small{padding-left:7px}
 .group{border-radius:12px;background:var(--soft);margin:10px 0;overflow:hidden}
 .group button,label{width:100%;min-height:38px;padding:9px 12px;text-align:left;color:inherit}
 .group button:hover{background:var(--blue-soft)}
 .group button :global(svg:first-child){color:var(--blue)}
 small,p{color:var(--secondary);font-size:12px}
 p{padding:12px;line-height:1.6}
 small button{color:var(--blue)}
 .group small,label input,select{margin-left:auto}
 label{flex-direction:row;justify-content:space-between;cursor:pointer}label input{width:16px;height:16px;flex-shrink:0;cursor:pointer;accent-color:var(--blue)}
 select{width:88%;padding:5px}
 span,span small{display:block;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
 footer{justify-content:space-between;margin-top:12px}
 footer button{padding:6px;color:var(--secondary)}
 .erase,[role=alert]{color:#d94343}
</style>
