export interface Bookmark { page:number; title:string }
export function readBookmarks(raw:string,pages:number):Bookmark[]{
 try {const values=JSON.parse(raw);if(!Array.isArray(values))return [];const seen=new Set<number>();return values.filter(v=>v&&Number.isInteger(v.page)&&v.page>=0&&v.page<pages&&typeof v.title==='string').filter(v=>{if(seen.has(v.page))return false;seen.add(v.page);return true;}).slice(0,200).map(v=>({page:v.page,title:v.title.slice(0,120)})).sort((a,b)=>a.page-b.page);}catch{return [];}
}
export interface Navigation {back:number[];forward:number[]}
export function visit(state:Navigation,current:number,target:number):Navigation {
 return current===target?state:{back:[...state.back,current].slice(-100),forward:[]};
}
export function retrace(state:Navigation,current:number,direction:'back'|'forward') {
 const from=state[direction];if(!from.length)return;
 const other=direction==='back'?'forward':'back';return {page:from[from.length-1],state:{...state,[direction]:from.slice(0,-1),[other]:[...state[other],current].slice(-100)}};
}
