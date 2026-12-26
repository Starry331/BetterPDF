<script lang="ts">
  import { ChevronLeft, ChevronRight, Search, X } from 'lucide-svelte';
  import type { Language, SearchHit } from './types';

  interface Props {
    lang: Language;
    query: string;
    fuzzy: boolean;
    hits: SearchHit[];
    index: number;
    searching: boolean;
    searched: boolean;
    onfind: () => void;
    onstop: () => void;
    onselect: (index: number) => void;
  }

  let {
    lang, query = $bindable(), fuzzy = $bindable(), hits, index,
    searching, searched, onfind, onstop, onselect
  }: Props = $props();
  const t = (zh: string, en: string) => lang === 'zh' ? zh : en;

  function keydown(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === 'Escape' && query) {
      event.preventDefault();
      event.stopPropagation();
      query = '';
    } else if (event.key === 'Enter' && event.shiftKey && hits.length) {
      event.preventDefault();
      onselect(index - 1);
    }
  }
</script>

<form class="doc-search" onsubmit={event => { event.preventDefault(); onfind(); }}>
  <input type="search" aria-label={t('查找文字','Find text')} onkeydown={keydown}
    bind:value={query} placeholder={t('查找文字…','Find text…')}/>
  {#if searching}
    <button type="button" class="icon-button" aria-label={t('停止搜索','Stop searching')} onclick={onstop}>
      <X size={16}/>
    </button>
  {:else}
    <button class="icon-button" aria-label={t('查找','Find')} type="submit"><Search size={16}/></button>
  {/if}
</form>
<label title={t('忽略空格和连字符，允许少量错字','Ignore spacing and hyphens and allow minor typos')}>
  <input type="checkbox" bind:checked={fuzzy}/> {t('模糊查找','Fuzzy search')}
</label>
{#if searching}
  <div class="side-empty"><span class="spinner"></span></div>
{:else if searched}
  <div class="search-summary">
    <span aria-live="polite">{hits.length ? (index + 1) + ' / ' + hits.length : t('未找到匹配文字','No matches')}</span>
    {#if hits.length > 1}
      <button class="icon-button" aria-label={t('上一个结果','Previous match')} onclick={() => onselect(index - 1)}>
        <ChevronLeft size={16}/>
      </button>
      <button class="icon-button" aria-label={t('下一个结果','Next match')} onclick={() => onselect(index + 1)}>
        <ChevronRight size={16}/>
      </button>
    {/if}
  </div>
{/if}
{#each hits as hit, i}
  <button class="search-result" aria-current={i === index ? 'true' : undefined}
    onclick={() => onselect(i)} title={hit.snippet}>
    <strong>{t('第','Page')} {hit.page + 1} {t('页','')}</strong>
    <span>{hit.snippet ?? query}</span>
  </button>
{/each}

<style>
  label {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 4px 12px 10px;
    font-size: 12px;
    cursor: pointer;
  }
  label input { margin: 0; accent-color: var(--accent); }
</style>
