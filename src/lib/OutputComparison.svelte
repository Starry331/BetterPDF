<script lang="ts">
 import {onMount} from 'svelte';
 import {imageUrl} from './api';
 import type {Language} from './types';
 let {files,lang,close}:{files:string[];lang:Language;close:()=>void}=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 let dialog:HTMLDialogElement;
 let index=$state(1),scale=$state(1.5);
 onMount(()=>dialog.showModal());
</script>
<dialog bind:this={dialog} onclose={close} aria-label={t('压缩结果对比','Compare compression')}>
 <header>
  <span>{t('第 1 页','Page 1')}</span>
  {#each files as _,i}
   <button class="secondary" aria-pressed={index===i} onclick={()=>index=i}>{i===0?t('原件','Original'):t('导出文件','Output')}</button>
  {/each}
  <input aria-label={t('缩放','Zoom')} type="range" min="1" max="5" step=".1" bind:value={scale}/>
  <button class="text-button" onclick={close}>{t('关闭','Close')}</button>
 </header>
 <div>
  <section style:width={scale*100+'%'}>
   {#each files as token,i}
    <img src={imageUrl(token)} class:hidden={index!==i} alt={i===0?t('原件','Original'):t('导出文件','Output')}/>
   {/each}
  </section>
 </div>
</dialog>
<style>
 dialog{width:min(920px,93vw);background:var(--surface);color:var(--text);border:1px solid var(--line);border-radius:16px}
 dialog::backdrop{background:#10152099}
 header{display:flex;align-items:center;justify-content:space-between;padding-bottom:12px;gap:8px}
 button[aria-pressed=true]{background:var(--blue);color:white}
 div{overflow:auto;height:72vh}
 section{display:grid}
 img{width:100%;grid-area:1/1}
 .hidden{visibility:hidden}
</style>
