<script lang="ts">
 import {untrack} from 'svelte';
 import {BookmarkPlus,X} from 'lucide-svelte';
 import {readBookmarks,type Bookmark} from './reading-state';
 let {path,pages,page,lang,onselect,onerror}:{path:string;pages:number;page:number;lang:string;onselect:(page:number)=>void;onerror:(message:string)=>void}=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 let entries=$state<Bookmark[]>([]);
 const key=untrack(()=>'bpdf-bookmarks:'+path);
 untrack(()=>{try{entries=readBookmarks(localStorage.getItem(key)||'[]',pages);}catch{}});
 function update(next:Bookmark[]){try{localStorage.setItem(key,JSON.stringify(next));entries=next;}catch{onerror(t('书签未能保存：本地存储空间不足或不可用。','Could not save bookmarks: local storage is full or unavailable.'));}}
 function add(){if(entries.some(e=>e.page===page))return;if(entries.length>=200){onerror(t('每份文档最多保留 200 个书签。','Up to 200 bookmarks per document.'));return;}update([...entries,{page,title:t('第 '+(page+1)+' 页','Page '+(page+1))}].sort((a,b)=>a.page-b.page));}
</script>
<div class="bookmarks">
 <button class="text-button" disabled={entries.some(e=>e.page===page)} onclick={add}><BookmarkPlus size={16}/>{t('收藏当前页','Bookmark this page')}</button>
 <p>{t('仅保存在此设备，不修改原文件。','Saved on this device; the document is unchanged.')}</p>
 {#each entries as entry (entry.page)}
 <div class="bookmark-row">
 <button class="page-link" onclick={()=>onselect(entry.page)} aria-label={t('跳转到第 '+(entry.page+1)+' 页','Go to page '+(entry.page+1))}>{entry.page+1}</button>
 <input aria-label={t('书签名称','Bookmark name')} value={entry.title} maxlength="120" onchange={e=>update(entries.map(v=>v.page===entry.page?{...v,title:e.currentTarget.value.trim()||String(entry.page+1)}:v))}/>
 <button class="icon-button" title={t('删除书签','Remove bookmark')} onclick={()=>update(entries.filter(v=>v.page!==entry.page))}><X size={13}/></button>
 </div>
 {/each}
</div>
<style>
 .bookmarks{padding:10px}.bookmarks>p{font-size:11px;opacity:.65;line-height:1.5;margin:10px 0 16px}.bookmark-row{display:flex;align-items:center;gap:4px;margin:6px 0}.bookmark-row input{min-width:0;width:100%;padding:6px;border:1px solid transparent;background:transparent;color:inherit;border-radius:5px}.bookmark-row input:focus{border-color:currentColor}.page-link{min-width:28px;border:0;border-radius:5px;padding:5px;background:var(--accent-soft,#e9efff);color:var(--accent,#4267c9);cursor:pointer}.bookmark-row .icon-button{flex-shrink:0}
</style>
