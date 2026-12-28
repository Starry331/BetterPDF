<script lang="ts">
 import {onMount} from 'svelte';
 import type {Language} from './types';
 let {items,lang,close}:{items:{page:number;reason:string;source:string;output:string}[];lang:Language;close:()=>void}=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 let index=$state(0);
 let dialog:HTMLDialogElement;
 const current=$derived(items[index]);
 onMount(()=>{dialog.showModal()});
</script>
<dialog bind:this={dialog} onclose={close} aria-label={t('核对转换','Review conversion')}>
 <header>
  <strong>{t('核对转换','Review conversion')}</strong>
  <button class="text-button" onclick={close}>{t('关闭','Close')}</button>
 </header>
 <nav>
  {#each items as item,i}
   <button class="secondary" aria-pressed={index===i} onclick={()=>index=i}>{t('第 '+item.page+' 页','Page '+item.page)}</button>
  {/each}
 </nav>
 <p>{current.reason}</p>
 {#key index}
  <section>
   <div><strong>{t('原页提取内容','Source text')}</strong><pre>{current.source||t('没有可用文字','No text')}</pre></div>
   <div><strong>{t('导出文件回读','Exported content')}</strong><pre>{current.output||t('没有对应内容','No matching content')}</pre></div>
  </section>
 {/key}
 <small>{t('每页最多显示 1,000 字。请在 Office 中确认最终排版。','Up to 1,000 characters per page. Verify final layout in Office.')}</small>
</dialog>
<style>
 dialog{width:min(860px,92vw);background:var(--surface);color:var(--text);border:1px solid var(--line);border-radius:18px;padding:22px}
 dialog::backdrop{background:#10152088}
 header,nav{display:flex;gap:8px;align-items:center;justify-content:space-between}
 nav{overflow:auto;justify-content:flex-start;padding-block:12px}
 button{flex:none}
 button[aria-pressed=true]{background:var(--blue);color:white}
 section{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px;margin:16px 0}
 section div{border:1px solid var(--line);border-radius:10px;padding:12px}
 pre{white-space:pre-wrap;overflow-wrap:anywhere;max-height:45vh;overflow:auto;font:inherit;line-height:1.6;tab-size:5}
</style>
