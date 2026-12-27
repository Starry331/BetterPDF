<script lang="ts">
 import themes from './themes.json';
 import {Check} from 'lucide-svelte';
 let {lang,theme=$bindable(),phase=$bindable(),accent=$bindable(),night}:
   {lang:string;theme:string;phase:string;accent:string;night:boolean}=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
</script>
<div class="appearance">
 <div class="field-heading"><b>{t('个性化主题','Appearance')}</b>
  <button class="text-button" aria-pressed={theme==='system'} onclick={()=>theme='system'}>{#if theme==='system'}<Check size={14}/>{/if}{t('跟随系统','Use system')}</button>
 </div>
 <div class="swatches">
  {#each themes as item}
   <button aria-pressed={theme===item.id} onclick={()=>theme=item.id}>
    <span style:background-color={'#'+item.bg} style:background-image={item.scene?'url(/themes/'+item.id+(night?'-night':'-day')+'.jpg)':'none'}>
     {#if theme===item.id}<Check size={18}/>{:else if !item.scene}<b style:color={'#'+item.ink}>Aa</b>{/if}
    </span>{item[lang==='zh'?'zh':'en']}
   </button>
  {/each}
 </div>
 <label>{t('风景光线','Scenery lighting')}
 <select bind:value={phase}><option value="auto">{t('随当地时间变化','Local time')}</option><option value="day">{t('日景','Day')}</option><option value="night">{t('夜景','Night')}</option></select></label>
 <label>{t('强调色','Accent')}
 <select bind:value={accent}><option value="auto">{t('跟随主题','Theme default')}</option><option value="blue">{t('蓝色','Blue')}</option><option value="jade">{t('青绿','Jade')}</option><option value="iris">{t('紫罗兰','Iris')}</option><option value="rose">{t('玫瑰','Rose')}</option></select></label>
</div>
<style>
 .swatches{display:grid;grid-template-columns:repeat(5,minmax(0,1fr));gap:12px 8px;margin:14px 0}
 button{font-size:11px}
 .swatches span{display:grid;place-items:center;height:52px;border-radius:10px;background-size:cover;background-position:center;border:1px solid var(--line);margin-bottom:6px;transition:transform .14s}
 .swatches button[aria-pressed=true] span{outline:2px solid var(--blue);outline-offset:2px}
 .swatches :global(svg){background:var(--blue);color:var(--surface);border-radius:50%;padding:2px}
 label{display:flex;flex-direction:row;align-items:center;justify-content:space-between;margin-top:10px}
 select{width:54%}
 @media(prefers-reduced-motion:no-preference){.swatches button:hover span{transform:translateY(-2px)}}
</style>
