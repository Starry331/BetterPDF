<script lang="ts">
 import {onMount} from 'svelte';
 import {FolderOpen,Search,FileCheck2,ChevronRight} from 'lucide-svelte';
 import {motion} from './motion';
 let {lang,finish}:{lang:string;finish:(tools:boolean)=>void}=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 let step=$state(0);
 let dialog: HTMLDialogElement;
 const pages=$derived([
   {icon:FolderOpen,title:t('从一份文档开始','Start with a document'),text:t('打开 PDF，或直接拖入 Word、Excel、PPT。点击「编辑」就能添加批注、填写表单。','Open a PDF or drop in an Office file. In a PDF, choose Edit to leave a note or fill out a form.')},
   {icon:Search,title:t('说说你想做什么','Find the right tool'),text:t('试试搜索「减小体积」「去水印」或「扫描件」。选择工具，添加文件，确认参数后查看预览。','Try “shrink”, “remove watermark” or “OCR”. Pick a tool, add a file and preview your settings.')},
   {icon:FileCheck2,title:t('保留你的原件','Keep your original'),text:t('工具会导出新副本。在阅读器中编辑后，用「另存副本」保存。仅主动开启协作时才分享文档。','Tools export copies. Use Save a Copy after editing. A document is shared only when you start a collaboration.')}
 ]);
 const Icon=$derived(pages[step].icon);
 onMount(()=>{dialog.showModal();const node=dialog;node.querySelector<HTMLButtonElement>('.primary')?.focus();return ()=>node.close();});
</script>
<dialog bind:this={dialog} aria-labelledby="guide-title" oncancel={e=>{e.preventDefault();finish(false);}}>
 <div class="guide-top"><b>Better PDF</b><button class="text-button" onclick={()=>finish(false)}>{t('跳过','Skip')}</button></div>
 <div aria-live="polite" use:motion={{key:step,kind:'item'}}>

  <div class="hero"><Icon size={44} strokeWidth={1.6}/></div>
  <h2 id="guide-title">{pages[step].title}</h2>
  <p>{pages[step].text}</p>
 </div>
 <div class="guide-bottom">
  {#if step}<button class="text-button" onclick={()=>step--}>{t('上一步','Back')}</button>{/if}
  <span>{step+1} / 3</span>
  <button class="primary" onclick={()=>step===2?finish(true):step++}>{step===2?t('探索工具','Explore tools'):t('下一步','Next')}<ChevronRight size={16}/></button>
 </div>
</dialog>
<style>
 dialog{margin:auto;border:1px solid var(--line);color:var(--text);background:var(--surface);width:min(418px,94vw);border-radius:22px;box-shadow:var(--shadow);padding:24px}
 dialog::backdrop{background:rgb(9 17 32 / .4)}
 .guide-top,.guide-bottom{display:flex;gap:18px;align-items:center;justify-content:space-between}
 .guide-bottom span{font-size:12px;color:var(--secondary);margin-right:auto}
 .hero{margin:22px 0;display:grid;place-items:center;height:126px;color:var(--blue);background:radial-gradient(ellipse at center,var(--surface),var(--blue-soft));border-radius:16px}
 h2{font-size:23px;letter-spacing:-.6px}
 p{font-size:14px;line-height:1.7;min-height:74px;margin:10px 0 20px;color:var(--secondary)}
</style>
