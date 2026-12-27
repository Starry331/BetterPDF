import type { Tool } from './types';
import { groups, tools } from './catalog';
import index from './tool-index.json';

export function glyph(id:string) {
  return index[id as keyof typeof index].path;
}

export function normalize(value:string) {
  return value.normalize('NFKC').toLowerCase().replace(/[\s_./-]+/gu,'');
}

const entries = tools.map(tool=>{
  const info=index[tool.id as keyof typeof index];
  const group=groups.find(g=>g.id===tool.group)!;
  const name=normalize(tool.zh+'|'+tool.en);
  const terms=normalize([name,info.keywords,tool.id,group.zh,group.en,tool.desc,tool.descEn].join('|'));
  return {tool,name,terms};
});

const recent = new Map<string,Tool[]>();
export function searchTools(input:string,category:string) {
  const key=category+'\0'+input;
  const previous=recent.get(key);
  if(previous)return previous;
  const tokens=input.normalize('NFKC').trim().split(/\s+/u).map(normalize).filter(Boolean);
  const direct:Tool[]=[], related:Tool[]=[];
  for(const item of entries) {
    if(category!=='all' && item.tool.group!==category) continue;
    if(tokens.every(t=>item.name.includes(t))) direct.push(item.tool);
    else if(tokens.every(t=>item.terms.includes(t))) related.push(item.tool);
  }
  const result=direct.concat(related);
  if(recent.size>=48)recent.delete(recent.keys().next().value!);
  recent.set(key,result);
  return result;
}
