<script lang="ts">
 import OutputComparison from "./lib/OutputComparison.svelte";
 let comparisons=$state<Record<string,string[]>>({});
 let comparing=$state('');
 import ConversionReview from "./lib/ConversionReview.svelte";
 type Readback={page:number;reason:string;source:string;output:string};
 let reviews=$state<Record<string,Readback[]>>({});
 let reviewing=$state('');
 import InputDraft from "./lib/InputDraft.svelte";
 let pendingInput:InputDraft|undefined=$state();
 import {version as appVersion} from '../src-tauri/tauri.conf.json';
 import {onMount,onDestroy,tick,untrack} from 'svelte';
 import {open,save,confirm} from '@tauri-apps/plugin-dialog';
 import {listen} from '@tauri-apps/api/event';import {invoke} from '@tauri-apps/api/core';import {getCurrentWebviewWindow} from '@tauri-apps/api/webviewWindow';import {openUrl,revealItemInDir} from '@tauri-apps/plugin-opener';
 import {applyAppearance} from './lib/appearance';
 import {glyph,searchTools} from './lib/tool-search';
 import Profile from './lib/Profile.svelte';
 import Welcome from './lib/Welcome.svelte';
 import ThemePicker from './lib/ThemePicker.svelte';
 import {Bookmark,Maximize,Users,Github,FileText,Plus,Search,Grid2X2,Clock3,Settings2,PanelLeft,ChevronLeft,ChevronRight,ZoomIn,ZoomOut,Download,Printer,Undo2,Redo2,Highlighter,Type,Image,PenLine,MessageSquare,MousePointer2,List,Layers,Check,CheckCircle2,X,XCircle,ArrowUpRight,ArrowRight,FolderOpen,Sun,Moon,Monitor,Command,ShieldCheck,ScanText,Merge,Scissors,RotateCw,Minimize2,BookOpen,SlidersHorizontal,ChevronDown,AlignLeft,SquareCheck,LoaderCircle,Trash2} from 'lucide-svelte';
 import {motion,surfaceTransition} from './lib/motion';
 import {pinchZoom,sidebarWidth} from './lib/reader-interactions';
 import {shortcut} from './lib/shortcuts';
 import SearchPanel from './lib/SearchPanel.svelte';
 import Bookmarks from './lib/Bookmarks.svelte';
 import {visit,retrace,type Navigation} from './lib/reading-state';
 import OfficeEditor from './lib/OfficeEditor.svelte';
 import {TaskHistory,terminal} from './lib/task-state';
 import {WorkQueue} from './lib/work-queue';
 import {api,native} from './lib/api';import {tools,groups,toolById} from './lib/catalog';import type {DocumentSession,Task,Tool,Language,Outline,SearchHit} from './lib/types';import ThumbnailPages from './lib/ThumbnailPages.svelte';import ReaderPages from './lib/ReaderPages.svelte';import ToolDialog from './lib/ToolDialog.svelte';import CollaborationDialog from './lib/CollaborationDialog.svelte';
 const isMac=/Mac/.test(navigator.platform);
 const readSetting=(key:string,fallback:string)=>{try{return localStorage.getItem(key)||fallback;}catch{return fallback;}};
 let lang=$state<Language>(readSetting('bpdf-language','zh')as Language);let theme=$state(readSetting('bpdf-theme','system'));const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 function officePending(d:any){return !!d&&(d.text!==d.item.text||Object.keys(d.style||{}).length>0||d.kind!==(['number','formula'].includes(d.item.kind)?d.item.kind:'text'));}
 let navigation=$state<Record<string,Navigation>>({});
 let fuzzy=$state(false);let searchGeneration=0;let searched=$state(false);
 let showShortcuts=$state(false);let searchIndex=$state(-1);
 let officeDrafts=$state<Record<string,any>>({});
 let collaborationDraft=$state({address:'',code:'',initialized:false});let showCollaboration=$state(false);let rooms=$state<Record<string,{role:string;invitation?:string;error?:string;lastSync?:number;failures?:number;nextRetry?:number;syncing?:boolean}>>({});const syncQueue=new WorkQueue(2);const roomSyncs=new Set<string>();let drafts=$state<Record<string,string>>({});let githubUrl=$state((readSetting('bpdf-github','')||'https://github.com/Starry331/BetterPDF'));let section=$state('home');let docs=$state<DocumentSession[]>([]);let activeId=$state('');const active=$derived(docs.find(d=>d.id===activeId));
 let taskList=$state<Task[]>([]);let selectedTool=$state<Tool|null>(null);let toolDialog=$state<ReturnType<typeof ToolDialog>>();let toolInputs=$state<string[]>([]);let toolPages=$state('');let query=$state('');let category=$state('all');let showSettings=$state(false);let toast=$state('');let opening=$state(false);let caps=$state<Record<string,boolean>>({});let dropActive=$state(false);
 let editTools=$state(false);let sidebar=$state(true);let sideTab=$state('pages');let page=$state(0);let scale=$state(.9);let view=$state('continuous');let mode=$state('read');let searchQuery=$state('');let hits=$state<SearchHit[]>([]);let searching=$state(false);let editor=$state<Record<string,any>|null>(null);let editing=$state(false);let passwordPath=$state('');let password=$state('');let passwordError=$state('');
 let fullscreen=$state(false),fullscreenBusy=$state(false),sidebarBeforeFullscreen=true;
 let paneWidth=$state(sidebarWidth(Number(readSetting('bpdf-pane-width','185')),window.innerWidth));
 function resizedWidth(n:number){paneWidth=sidebarWidth(n,window.innerWidth);try{localStorage.setItem('bpdf-pane-width',String(paneWidth));}catch{}}
 function resizePane(e:PointerEvent){const target=e.currentTarget as HTMLElement;target.setPointerCapture(e.pointerId);const start=e.clientX,width=paneWidth;const move=(ev:PointerEvent)=>resizedWidth(width+ev.clientX-start);const end=()=>{target.removeEventListener('pointermove',move);target.removeEventListener('pointerup',end);target.removeEventListener('pointercancel',end);target.removeEventListener('lostpointercapture',end);};target.addEventListener('pointermove',move);target.addEventListener('pointerup',end);target.addEventListener('pointercancel',end);target.addEventListener('lostpointercapture',end);}
 function syncFullscreen(value:boolean){if(value===fullscreen)return;if(value){sidebarBeforeFullscreen=sidebar;sidebar=false;}else sidebar=sidebarBeforeFullscreen;fullscreen=value;}
 async function toggleFullscreen(){if(fullscreenBusy)return;fullscreenBusy=true;try{if(native){const win=getCurrentWebviewWindow();const next=!await win.isFullscreen();await win.setFullscreen(next);syncFullscreen(next);}else{if(document.fullscreenElement)await document.exitFullscreen();else await document.documentElement.requestFullscreen();syncFullscreen(!!document.fullscreenElement);}}catch(e){notify(String(e));}finally{fullscreenBusy=false;}}
 onMount(()=>{let ended=false,stop:(()=>void)|undefined;const update=()=>{if(native)getCurrentWebviewWindow().isFullscreen().then(v=>{if(!ended)syncFullscreen(v);});else syncFullscreen(!!document.fullscreenElement);};if(native)getCurrentWebviewWindow().onResized(update).then(fn=>{if(ended)fn();else stop=fn;});document.addEventListener('fullscreenchange',update);update();return()=>{ended=true;stop?.();document.removeEventListener('fullscreenchange',update);};});
 async function zoomAt(factor:number,x:number,y:number){if(!viewport)return;const el=viewport,r=el.getBoundingClientRect();const px=Math.max(0,Math.min(r.width,x-r.left)),py=Math.max(0,Math.min(r.height,y-r.top));const old=scale,next=Math.max(.25,Math.min(4,old*factor));if(old===next)return;const candidates=[...el.querySelectorAll<HTMLElement>('[data-reader-page]')];const anchor=candidates.find(n=>{const b=n.getBoundingClientRect();return b.top<=y&&b.bottom>=y;})||candidates[0];const bounds=anchor?.getBoundingClientRect(),id=anchor?.dataset.readerPage;const ax=bounds?(x-bounds.left)/old:0,ay=bounds?(y-bounds.top)/old:0;const top=el.scrollTop,left=el.scrollLeft;scale=next;await tick();const after=id!==undefined?el.querySelector<HTMLElement>('[data-reader-page="'+id+'"]')?.getBoundingClientRect():null;if(after){el.scrollTop+=after.top+ay*next-y;el.scrollLeft+=after.left+ax*next-x;}else{el.scrollTop=(top+py)*next/old-py;el.scrollLeft=(left+px)*next/old-px;}}
 let pendingReaderTool:{path:string;tool:Tool}|null=null;
 let recent=$state<{path:string;name:string;date:string}[]>([]);let pageView=$state<ReaderPages>();let viewport=$state<HTMLDivElement>();let toastTimer:ReturnType<typeof setTimeout>;
 let guide=$state(readSetting('bpdf-welcome','')!=='done');
 let phase=$state(readSetting('bpdf-lighting','auto'));
 let accent=$state(readSetting('bpdf-accent','auto'));
 let hour=$state(new Date().getHours());
 const darkMode=matchMedia('(prefers-color-scheme:dark)');
 let darkSystem=$state(darkMode.matches);
 const night=$derived(phase==='night'||phase==='auto'&&(hour<6||hour>=18));
 onMount(()=>{
   const update=()=>{hour=new Date().getHours();darkSystem=darkMode.matches;};
   const timer=setInterval(update,60000);
   darkMode.addEventListener('change',update);
   document.addEventListener('visibilitychange',update);
   return()=>{clearInterval(timer);darkMode.removeEventListener('change',update);document.removeEventListener('visibilitychange',update);};
 });
 function finishGuide(explore:boolean){
   guide=false;
   try{localStorage.setItem('bpdf-welcome','done');}catch{}
   if(explore&&!active&&!passwordPath)void menuAction('tools');
 }
 const running=$derived(taskList.filter(t=>t.state==='queued'||t.state==='running').length);
 const filteredTools=$derived(searchTools(query,category));
 const sections=$derived(query.trim()
   ? [{id:'matches',title:t('搜索结果','Results'),items:filteredTools,color:'blue'}]
   : groups.map(g=>({...g,title:t(g.zh,g.en),items:filteredTools.filter(x=>x.group===g.id)})));
 function searchKey(e:KeyboardEvent){
   if(e.isComposing)return;
   if(e.key==='Escape'){e.preventDefault();query='';category='all';}
   if(e.key==='Enter'&&filteredTools.length){e.preventDefault();void launchTool(filteredTools[0]);}
 }
 const defaultTools=['merge','split','compress','to_docx','ocr','images_pdf'];
 function loadShortcuts(){
  const ids=readSetting('bpdf-quick-tools','').split(',');
  return [...new Set([...ids.filter(id=>tools.some(tool=>tool.id===id)),...defaultTools])].slice(0,defaultTools.length);
 }
 let popular=$state(loadShortcuts());
 let recordRecent=$state(readSetting('bpdf-record-recent','true')!=='false');
 let showRecent=$state(readSetting('bpdf-show-recent','true')!=='false');
 let positionPausedFor=$state('');
 function clearRecent(){
  recent=[];pendingPosition=undefined;positionPausedFor=activeId;
  try{
   localStorage.removeItem('bpdf-recent');
   for(const key of Object.keys(localStorage))if(key.startsWith('bpdf-page:'))localStorage.removeItem(key);
  }catch{notify(t('未能移除本机记录','Could not remove local history'))}
 }
 function profileAction(action:'tasks'|'settings'|'shortcuts'|'guide'){
  if(action==='tasks')section='tasks';
  if(action==='settings')showSettings=true;
  if(action==='shortcuts')showShortcuts=true;
  if(action==='guide')guide=true;
 }
 const toolColor=(id:string)=>groups.find(g=>g.id===toolById(id)?.group)?.color||'blue';
 $effect(()=>{applyAppearance(theme,night,darkSystem,accent);try{localStorage.setItem('bpdf-lighting',phase);localStorage.setItem('bpdf-accent',accent);localStorage.setItem('bpdf-theme',theme);localStorage.setItem('bpdf-language',lang);}catch{}document.documentElement.lang=lang==='zh'?'zh-CN':'en';});
 $effect(()=>{const identity=active?.id,revision=active?.revision,query=searchQuery,mode=fuzzy;untrack(()=>{searchGeneration++;searched=false;searching=false;hits=[];searchIndex=-1;});return()=>{if(identity)api.cancelSearch(identity);};});
 function notify(s:string){toast=s;clearTimeout(toastTimer);toastTimer=setTimeout(()=>toast='',6500);}
 function remember(d:DocumentSession){if(!recordRecent)return;positionPausedFor='';recent=[{path:d.path,name:d.name,date:new Date().toISOString()},...recent.filter(r=>r.path!==d.path)].slice(0,12);try{localStorage.setItem('bpdf-recent',JSON.stringify(recent));}catch{}}
 async function openPaths(paths:string[],pw=''){opening=true;for(const path of paths){try{const existing=docs.find(d=>d.path===path);if(existing){switchDoc(existing.id);continue;}const d=await api.open(path,pw);flushPosition();docs=[...docs,d];activeId=d.id;editor=null;hits=[];searchIndex=-1;mode='read';page=Number(readSetting('bpdf-page:'+d.path,'0'))||0;page=Math.min(Math.max(page,0),d.pages-1);section='reader';remember(d);passwordPath='';password='';await tick();if(page)go(page);}catch(e){if(String(e).includes('PASSWORD_REQUIRED')){passwordPath=path;passwordError=pw?t('密码不正确，请重试。','Incorrect password. Try again.'):'';password='';}else notify(String(e));}}opening=false;}
 async function choosePDF(){if(!native){notify(t('这是界面预览。请启动 BPDF 桌面应用以处理文件。','This is a UI preview. Start the BPDF desktop app to work with files.'));return;}try{const files=await open({multiple:true,filters:[{name:'PDF / Office',extensions:['pdf','doc','docx','xls','xlsx','ppt','pptx']}]});if(files)await openPaths(Array.isArray(files)?files:[files]);}catch(e){notify(String(e));}}
 async function closeDoc(id:string){if(editing){notify(t('请等待当前修改完成。','Wait for the current edit to finish.'));return;}if(rooms[id]&&!await confirm(t('关闭此标签将结束或退出协作。请先另存需要保留的修改，仍要关闭吗？','Closing this tab ends or leaves the collaboration. Save changes you want to keep first. Close?'),{title:'BPDF',kind:'warning'}))return;const d=docs.find(x=>x.id===id);if((d?.dirty||officePending(officeDrafts[id]))&&!await confirm(t('这个文档有未另存的修改，仍要关闭吗？','This document has unsaved changes. Close it?'),{title:'BPDF',kind:'warning'}))return;await api.close(id);docs=docs.filter(d=>d.id!==id);delete rooms[id];delete officeDrafts[id];delete navigation[id];if(activeId===id){activeId=docs.at(-1)?.id||'';if(!activeId)section='home';}}
 function switchDoc(id:string){searchGeneration++;searching=false;flushPosition();activeId=id;section='reader';editor=null;hits=[];const d=docs.find(d=>d.id===id);page=d?Math.min(d.pages-1,Math.max(0,Number(readSetting('bpdf-page:'+d.path,'0'))||0)):0;tick().then(()=>pageView?.jump(page));}
 let toolSourceName=$state('');let preparingTool=false;
 async function startReaderTool(tool:Tool) {
   if(editor||editing){notify(t('请先完成当前编辑。','Finish the current edit first.'));return;}
   if(!active||active.format!=='pdf'){
     if(!native){notify(t('请在桌面应用中选择 PDF。','Choose a PDF in the desktop app.'));return;}
     const path=await open({multiple:false,filters:[{name:'PDF',extensions:['pdf']}]});
     if(!path)return;
     await openPaths([path]);await tick();
     if(passwordPath===path){pendingReaderTool={path,tool};return;}
     if(active?.path!==path)return;
   }
   if(tool.id==='text')await menuAction('find');
   else{
     await menuAction(tool.id==='fields'?'mode-form':'mode-note');
     notify(tool.id==='fields'?t('点击可填写的表单字段。','Select a fillable form field.'):t('点击页面添加便签。','Click a point on the page to add a note.'));
   }
 }
 async function submitPassword(){
   const path=passwordPath;
   await openPaths([path],password);await tick();
   if(pendingReaderTool?.path===path&&active?.path===path&&!passwordPath){
     const tool=pendingReaderTool.tool;pendingReaderTool=null;await startReaderTool(tool);
   }
 }
 async function launchTool(tool:Tool,currentPage=false){
  if(preparingTool||selectedTool||opening)return;
  if(tool.group==='edit'){
   preparingTool=true;
   try{await startReaderTool(tool);}catch(e){notify(String(e));}finally{preparingTool=false;}
   return;
  }
  toolInputs=[];toolSourceName='';toolPages=(currentPage||tool.id==='blank_page'&&section==='reader')?String(page+1):'';
  if(active&&section==='reader'&&tool.input?.includes('pdf')){
   const {id,revision,name}=active;
   preparingTool=true;
   try{
    const path=await invoke<string>('prepare_tool_input',{id,revision});
    if(section!=='reader'||active?.id!==id||active.revision!==revision){
     await invoke('release_tool_input',{path});return;
    }
    toolInputs=[path];toolSourceName=name.replace(/\.[^.]+$/, '')+'.pdf';
   }catch(e){notify(String(e));return;}
   finally{preparingTool=false;}
  }
  selectedTool=tool;
 }
 function closeTool(){
  selectedTool=null;
  for(const path of toolInputs)void invoke('release_tool_input',{path}).catch(()=>{});
  toolInputs=[];toolSourceName='';
 }
 function go(p:number,record=true){if(!active||!Number.isFinite(p))return;const target=Math.max(0,Math.min(active.pages-1,Math.trunc(p)));if(record)navigation[active.id]=visit(navigation[active.id]||{back:[],forward:[]},page,target);page=target;const id=active.id;tick().then(()=>{if(active?.id===id)pageView?.jump(target);});}
 function navigate(direction:'back'|'forward'){if(!active)return;const result=retrace(navigation[active.id]||{back:[],forward:[]},page,direction);if(result){navigation[active.id]=result.state;go(result.page,false);}}
 let positionTimer:ReturnType<typeof setTimeout>|undefined;let pendingPosition:{path:string;page:number}|undefined;
 function flushPosition(){if(!recordRecent){pendingPosition=undefined;return;}if(pendingPosition){try{localStorage.setItem('bpdf-page:'+pendingPosition.path,String(pendingPosition.page));}catch{}pendingPosition=undefined;}}
 function visible(p:number){if(!active||view==='single'||page===p)return;page=p;if(!recordRecent||active.id===positionPausedFor)return;if(pendingPosition?.path!==active.path)flushPosition();pendingPosition={path:active.path,page:p};clearTimeout(positionTimer);positionTimer=setTimeout(flushPosition,250);}
 onDestroy(()=>{clearTimeout(positionTimer);flushPosition();});
 function zoom(delta:number){if(viewport){const r=viewport.getBoundingClientRect();void zoomAt((scale+delta)/scale,r.left+r.width/2,r.top+r.height/2);}}
 function fit(){if(!active||!viewport)return;const b=active.bounds[page];scale=Math.min(2.5,(viewport.clientWidth-80)/((b[2]-b[0])*(view==='spread'?2:1)));}
 function quitFocus(node:HTMLElement){const previous=document.activeElement as HTMLElement;node.querySelector<HTMLButtonElement>('button')?.focus();const trap=(e:KeyboardEvent)=>{if(e.key!=='Tab')return;const buttons=[...node.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];if(!buttons.length){e.preventDefault();return;}const index=buttons.indexOf(document.activeElement as HTMLButtonElement);e.preventDefault();buttons[(index+(e.shiftKey?-1:1)+buttons.length)%buttons.length].focus();};node.addEventListener('keydown',trap);return {destroy(){node.removeEventListener('keydown',trap);previous?.focus();}};}
 let showQuit=$state(false),quitBusy=$state(false),quitError=$state('');
 async function finishQuit(choice:'save'|'copy'|'discard'){
  if(quitBusy)return;quitBusy=true;quitError='';
  try{
   if(editing||roomSyncs.size||(running&&choice!=='discard'))throw Error(t('请等待当前编辑、转换或同步完成；也可以先在任务页取消转换。','Wait for editing, conversion or sync to finish, or cancel conversions in Tasks.'));
   if(choice==='discard'){
    for(const task of taskList.filter(t=>t.state==='queued'||t.state==='running'))await api.cancel(task.id);
    const deadline=Date.now()+30000;while(true){taskList=await api.tasks();if(!taskList.some(t=>t.state==='queued'||t.state==='running'))break;if(Date.now()>deadline)throw Error(t('任务尚未停止，请稍后重试。','Tasks are still stopping. Please try again shortly.'));await new Promise(resolve=>setTimeout(resolve,100));}
   }
   if(choice!=='discard'){
    if(editor&&active){const d=await api.edit(active.id,$state.snapshot(editor),editor.baseRevision??active.revision);await pendingInput?.discard();docs=docs.map(x=>x.id===d.id?d:x);editor=null;}
    for(const original of [...docs]){
     let d=docs.find(x=>x.id===original.id)!;const draft=officeDrafts[d.id];
     if(officePending(draft)){d=await invoke<DocumentSession>('edit_office',{id:d.id,item:draft.item.id,text:draft.text,kind:draft.kind,style:$state.snapshot(draft.style),revision:draft.revision});docs=docs.map(x=>x.id===d.id?d:x);delete officeDrafts[d.id];}
     if(!d.dirty)continue;
     if(choice==='copy'||!d.path.toLowerCase().endsWith('.'+(d.format||'pdf'))||rooms[d.id]){
      const output=await save({defaultPath:d.name.replace(/\.[^.]+$/,'')+'-edited.'+(d.format||'pdf'),filters:[{name:(d.format||'pdf').toUpperCase(),extensions:[d.format||'pdf']}]});
      if(!output)return;await api.save(d.id,output);
     }else await invoke('save_original_document',{id:d.id});
     docs=docs.map(x=>x.id===d.id?{...x,dirty:false}:x);
    }
   }
   if(choice==='discard')await pendingInput?.discard();
   if(choice==='discard')for(const d of docs)await invoke('close_document',{id:d.id});
   await invoke('quit_application');
  }catch(e){quitError=String(e);}finally{quitBusy=false;}
 }
 async function saveCopy(){if(!active||editing)return;if(officePending(officeDrafts[active.id])){notify(t('请先应用当前修改，再另存。','Apply the current change before saving.'));return;}const d=active;try{const out=await save({defaultPath:d.name.replace(/\.[^.]+$/,'')+'-edited.'+(d.format||'pdf'),filters:[{name:(d.format||'pdf').toUpperCase(),extensions:[d.format||'pdf']}]});if(out){await api.save(d.id,out);docs=docs.map(x=>x.id===d.id?{...x,dirty:false}:x);notify(t('已另存，原文件未修改。','Saved a copy. The original is unchanged.'));}}catch(e){notify(String(e));}}
 async function history(direction:string){if(!active||rooms[active.id]||editing)return;if(officePending(officeDrafts[active.id])){notify(t('请先应用或取消当前修改。','Apply or discard the current change first.'));return;}delete officeDrafts[active.id];try{const d=await api.history(active.id,direction);docs=docs.map(x=>x.id===d.id?d:x);editor=null;}catch(e){notify(String(e));}}
 async function selection(e:Record<string,any>){if(['highlight','ink','widget'].includes(e.kind)){await apply(e);}else editor={...e,originalText:e.text??"",baseRevision:active?.revision};}
 async function apply(edit:Record<string,unknown>){if(!active||editing)return;const id=active.id;const selected=editor;editing=true;try{const d=await api.edit(id,edit,typeof edit.baseRevision==='number'?edit.baseRevision:active.revision);docs=docs.map(x=>x.id===d.id?d:x);if(activeId===id&&editor===selected&&edit.kind===selected?.kind){await pendingInput?.discard().catch(()=>notify(t('草稿清理失败','Could not clear draft')));editor=null;}}catch(e){notify(String(e).includes('COLLAB_CONFLICT')?t('此页面已有其他修改。请保留草稿并重新选择内容，避免覆盖他人的修改。','This page changed. Keep your draft and reselect the content to avoid overwriting others.'):String(e).includes('FONT_SYNC')?t('原字体不包含新增字符，或该区域包含多种字体。请选择替代字体后重试。','The original font lacks a character or this area has mixed fonts. Choose a replacement font.'):String(e).includes('TEXT_OVERFLOW')?t('文字超出所选区域，请扩大高度或减小字号。','Text exceeds the selected area. Increase its height or reduce the font size.'):String(e));}finally{editing=false;}}
 async function replaceImage(){const p=await open({filters:[{name:'Images',extensions:['png','jpg','jpeg','webp','bmp']}],multiple:false});if(typeof p==='string'&&editor)editor={...editor,path:p};}
 function selectHit(index:number){
  if(!hits.length)return;
  searchIndex=(index+hits.length)%hits.length;
  go(hits[searchIndex].page);
  tick().then(()=>document.querySelector('.search-result[aria-current="true"]')?.scrollIntoView({block:'nearest'}));
 }
 function stopSearch() {
   searchGeneration++;
   searching=false;
   if(active) void api.cancelSearch(active.id);
 }

 async function doSearch() {
   if (!active || !searchQuery.trim() || searching) return;
   if (searched && hits.length) {
     selectHit(searchIndex + 1);
     return;
   }
   const {id, revision}=active;
   const query=searchQuery, approximate=fuzzy, generation=++searchGeneration;
   const current=()=>generation===searchGeneration && active?.id===id &&
     active?.revision===revision && searchQuery===query && approximate===fuzzy;
   searching=true;
   try {
     const result=await api.search(id, query, revision, approximate);
     if (!current()) return;
     hits=result;
     searched=true;
     selectHit(0);
   } catch(e) {
     if (current()) notify(String(e).includes('FUZZY_QUERY_TOO_LONG')
       ? t('模糊查找最多支持 63 个字符','Fuzzy search supports up to 63 characters')
       : String(e));
   } finally {
     if (generation===searchGeneration) searching=false;
   }
 }
 function flattenOutline(items:any[],depth=0):{title:string;page:number;depth:number}[]{return items.flatMap(x=>[{title:x.title,page:typeof x.page==='number'?x.page:typeof x.page?.page==='number'?x.page.page:0,depth},...flattenOutline(x.down||x.children||[],depth+1)]);}
 async function print(){if(!active)return;try{await api.print(active.id);notify(t('已打开系统 PDF 预览，请在预览中选择打印。','Opened the system PDF preview. Choose Print there.'));}catch(e){notify(String(e));}}
 let editPreview=$state(''),previewing=$state(false);
 const previewSignature=$derived(JSON.stringify([active?.id,active?.revision,editor]));
 $effect(()=>{previewSignature;const id=active?.id;editPreview='';return()=>{if(id)api.cancelPreview(id);};});
 async function previewEdit(){if(!active||!editor||previewing)return;const signature=previewSignature;previewing=true;try{const image=await api.previewEdit(active.id,$state.snapshot(editor),active.revision);if(signature===previewSignature)editPreview=image;}catch(e){if(signature===previewSignature)notify(String(e));}finally{previewing=false;}}
 function key(e:KeyboardEvent){
  if(guide||e.isComposing||document.querySelector('dialog.profile[open]'))return;
  if(showQuit){if(e.key==='Escape'&&!quitBusy){showQuit=false;e.preventDefault();}return;}if(e.defaultPrevented)return;if(e.key===' '&&e.target instanceof HTMLElement&&e.target.closest('button'))return;
  const el=e.target instanceof HTMLElement?e.target:null;const input=!!el&&(el.matches('input,textarea,select')||el.isContentEditable);
  if(e.key==='Escape'&&document.querySelector('dialog[open]'))return;
  if(e.key==='Escape'){if(showShortcuts){showShortcuts=false;return;}if(showSettings){showSettings=false;return;}if(selectedTool){closeTool();return;}if(showCollaboration){showCollaboration=false;return;}if(editor){editor=null;return;}if(fullscreen){void toggleFullscreen();return;}mode='read';return;}
  if(showShortcuts||showSettings||selectedTool||showCollaboration||passwordPath)return;
  if(native&&isMac&&e.metaKey&&!['+','tab'].includes(e.key.toLowerCase())&&!(e.ctrlKey&&e.key.toLowerCase()==='f'))return;
  const action=shortcut(e,input);if(action){e.preventDefault();menuAction(action);}
 }
 function joined(v:{document:DocumentSession;role:string;invitation?:string}){docs=[...docs,v.document];activeId=v.document.id;page=0;section='reader';editor=null;rooms[v.document.id]={role:v.role,invitation:v.invitation};}
 async function leaveRoom(){
   const id=active?.id;
   if(!id)return;
   await invoke('collaboration_leave',{id});
   delete rooms[id];
   if(active?.id===id)showCollaboration=false;
 }
 async function syncRooms(force=false) {
   if (editing || showQuit) return;
   await Promise.all(Object.keys(rooms).map(async id => {
     if (roomSyncs.has(id) || (!force && (rooms[id].nextRetry || 0)>performance.now())) return;
     const revision=docs.find(doc=>doc.id===id)?.revision;
     if (revision===undefined) return;
     roomSyncs.add(id);
     try {
       const result=await syncQueue.run(()=>{
         if(!rooms[id] || showQuit)return Promise.resolve(null);
         return invoke<DocumentSession|null>('collaboration_sync',{id,revision});
       });
       if (!rooms[id]) return;
       if (result) docs=docs.map(old=>old.id===id && old.revision<result.revision ? result : old);
       if (rooms[id].failures && id===activeId) notify(t('协作连接已恢复','Collaboration reconnected'));
       if (result || rooms[id].error || showCollaboration || force) {
         rooms[id]={...rooms[id],error:undefined,failures:0,nextRetry:0,lastSync:Date.now()};
       }
     } catch(e) {
       if (rooms[id]) {
         const conflict=String(e).includes('COLLAB_CONFLICT');
         const failures=conflict?0:Math.min(6,(rooms[id].failures||0)+1);
         const message=conflict
           ? t('草稿需要核对。请在协作面板查看待确认修改。','Review unconfirmed edits in the collaboration panel.')
           : t('同步未完成，保留本地文档并自动重试。','Sync interrupted. Keeping the local copy and retrying.');
         if(id===activeId && (conflict || failures===1))notify(message);
         const delay=conflict?0:Math.min(30000,1000*2**(failures-1));
         rooms[id]={...rooms[id],error:conflict?message:String(e),failures,nextRetry:performance.now()+delay};
       }
     } finally { roomSyncs.delete(id); }
   }));
 }
 // Refresh rapidly during active co-editing, then return to the idle cadence.
 // Depend on IDs and revisions only, so a status update cannot restart polling.
 const collaborationKey=$derived(docs.filter(d=>rooms[d.id]).map(d=>d.id+'@'+d.revision).join(','));
 $effect(()=>{
   if (!native || !collaborationKey) return;
   const until=performance.now()+3000;
   let timer:ReturnType<typeof setTimeout>;
   function poll(){
     if (!document.hidden) void syncRooms();
     timer=setTimeout(poll,!document.hidden && performance.now()<until ? 35 : 350);
   }
   timer=setTimeout(poll,35);
   return ()=>clearTimeout(timer);
 });
 function keepDraft(){if(editor&&active){if(typeof editor.text==='string')drafts[active.id]=editor.text;editor=null;}}

 function validGithub(value:string){try{const u=new URL(value);return u.protocol==='https:'&&u.hostname==='github.com'&&u.pathname.split('/').filter(Boolean).length>=2&&!u.username&&!u.password;}catch{return false;}}
 async function openGithub(){if(!validGithub(githubUrl)){showSettings=true;notify(t('请在设置中填写项目的 GitHub 仓库链接。','Set the project GitHub repository in Settings.'));return;}try{await openUrl(githubUrl);}catch(e){notify(String(e));}}
 $effect(()=>{if(validGithub(githubUrl))localStorage.setItem('bpdf-github',githubUrl);});
 async function menuAction(action:string){
  if(showQuit||guide||document.querySelector('dialog.profile[open]'))return;
  if(action==='shortcuts'){showShortcuts=true;return;}
  if(showShortcuts||showSettings||selectedTool||showCollaboration||passwordPath)return;
  if(action==='fullscreen'){await toggleFullscreen();return;}
  if(action==='next-pane'||action==='previous-pane'){const panes=[...document.querySelectorAll<HTMLElement>('.document-sidebar .side-tabs button:first-child,.page-viewport,.edit-inspector textarea,.reader-toolbar .toolbar-group:first-child button:first-child')].filter(e=>e.offsetParent!==null);const i=panes.indexOf(document.activeElement as HTMLElement);panes[(i+(action==='next-pane'?1:-1)+panes.length)%panes.length]?.focus();return;}
  if(action==='next-tab'||action==='previous-tab'){if(docs.length){const i=docs.findIndex(d=>d.id===activeId);switchDoc(docs[(i+(action==='next-tab'?1:-1)+docs.length)%docs.length].id);}return;}

  if(action==='settings'){showSettings=true;return;}if(action==='open'){await choosePDF();return;}
  if(action==='tools'){section='tools';category='all';query='';await tick();document.querySelector<HTMLInputElement>('.tool-search input')?.focus();return;}
  if(action==='tasks'){section='tasks';return;}if(action==='share'){showCollaboration=true;return;}if(action==='github'){await openGithub();return;}
  if(action==='undo'||action==='redo'){const el=document.activeElement;if(el instanceof HTMLElement&&(el.matches('input,textarea')||el.isContentEditable)){document.execCommand(action);return;}await history(action);return;}
  if(!active)return;
  const focused=document.activeElement;if(focused instanceof HTMLElement&&(focused.matches('input,textarea,select')||focused.isContentEditable)&&['first','last','previous','next'].includes(action))return;
  if(action==='close-tab'){await closeDoc(active.id);return;}if(action==='save'){await saveCopy();return;}if(action==='print'){await print();return;}
  section='reader';await tick();
  if(action==='find'&&active.format&&active.format!=='pdf'){const field=document.querySelector<HTMLInputElement>('[data-office-find]');field?.focus();field?.select();return;}
  if(action==='find'){sidebar=true;sideTab='search';await tick();document.querySelector<HTMLInputElement>('.doc-search input')?.focus();}
  if(action==='zoom-in')zoom(.1);if(action==='zoom-out')zoom(-.1);if(action==='fit')fit();if(action==='sidebar')sidebar=!sidebar;
  if(action==='back-location')navigate('back');if(action==='forward-location')navigate('forward');
  if(action==='previous')go(page-1);if(action==='next')go(page+1);
  if(action==='first')go(0);if(action==='last')go(active.pages-1);
  if(action==='go-page'){const field=document.querySelector<HTMLInputElement>('.page-number');field?.focus();field?.select();}
  if(action==='actual-size')scale=1;
  if(action==='fit-page'&&viewport){const b=active.bounds[page];scale=Math.max(.1,Math.min(2.5,(viewport.clientWidth-48)/((b[2]-b[0])*(view==='spread'?2:1)),(viewport.clientHeight-48)/(b[3]-b[1])));}
  if(action==='screen-up'||action==='screen-down'){const delta=action==='screen-up'?-1:1;if(view==='single')go(page+delta);else viewport?.scrollBy({top:delta*viewport.clientHeight*.9,behavior:'instant'});}
  if(action==='next-result'||action==='previous-result'){if(hits.length){selectHit(searchIndex+(action==='next-result'?1:-1));}else{sidebar=true;sideTab='search';}}
  if(action.startsWith('view-'))view=action.slice(5);
  if(action.startsWith('mode-')){if(active.format&&active.format!=='pdf'){notify(t('Office 内容请使用右侧兼容编辑面板。','Use the Office editor on the right.'));return;}mode=action.slice(5);editTools=true;editor=null;}

 }
 $effect(()=>{if(native&&isMac)invoke('update_native_menu',{language:lang,hasDocument:!!active}).catch(e=>notify(String(e)));});
 onMount(()=>{if(!native||!isMac)return;let ended=false;let stop:(()=>void)|undefined;listen<string>('menu-action',e=>{menuAction(e.payload).catch(e=>notify(String(e)));}).then(fn=>{if(ended)fn();else stop=fn;});return()=>{ended=true;stop?.();};});
 type Recovery={key:string;modified:number;bytes:number};
 let recovered=$state<Recovery[]>([]);
 async function restoreCopy(row:Recovery,discard=false){
  const ext=row.key.split('.').pop()!;
  try{
   if(discard){
    if(!await confirm(t('删除这份本机恢复副本？','Delete this recovery copy?')))return;
   }else{
    const output=await save({defaultPath:'BPDF-'+row.modified+'.'+ext,filters:[{name:ext.toUpperCase(),extensions:[ext]}]});
    if(!output)return;
    await invoke('recovery_export',{key:row.key,output});
    await openPaths([output]);
   }
   await invoke('recovery_remove',{key:row.key});
   recovered=recovered.filter(r=>r.key!==row.key);
  }catch(e){notify(String(e))}
 }
 onMount(()=>{
  if(!native)return;
  invoke<Recovery[]>('recovery_list').then(rows=>recovered=rows).catch(e=>notify(String(e)));
  const resume=()=>{if(!document.hidden)void syncRooms(true)};
  document.addEventListener('visibilitychange',resume);window.addEventListener('online',resume);
  return()=>{document.removeEventListener('visibilitychange',resume);window.removeEventListener('online',resume)};
 });
 const historyRows=new TaskHistory();
 let clearingHistory=$state(false);
 async function clearHistory(){
  const ids=taskList.filter(terminal).map(task=>task.id);
  if(!ids.length||clearingHistory)return;
  clearingHistory=true;
  try{
   await api.clearTaskHistory(ids);
   for(const id of ids){delete reviews[id];delete comparisons[id];}
   taskList=historyRows.clear(taskList,ids);
   notify(t('已清除任务历史，文件已保留。','Task history cleared. Files kept.'));
  }catch(e){notify(String(e));}finally{clearingHistory=false;}
 }
 async function refreshTasks(){try{const latest=await api.tasks();taskList=historyRows.merge(taskList,latest);}catch(e){notify(String(e));}}
 const taskLabels:Record<string,string>={
  'Queued':'等待运行','Processing locally':'正在本机处理','Preparing PDF':'正在准备 PDF','Compressing PDF':'正在压缩 PDF','Checking output':'正在检查输出文件',
  'Completed':'处理完成','CANCELLED':'任务已取消','Cancelled before starting':'已取消排队','Cancelling…':'正在取消…',
  'Recognizing text':'正在本机识别文字','Rebuilding editable content':'正在重建可编辑内容',
  'Lossy compression may change image quality, forms and annotations.':'有损压缩可能改变图片质量、表单和批注。',
  'This document could not be made smaller with the selected preset.':'当前压缩方式未能减小文件体积。'
 };
 const taskLabel=(message:string)=>{
  if(lang==='zh'){
   if(Object.hasOwn(taskLabels,message))return taskLabels[message];
   return message.replace(/^No reliable table was detected on pages ([0-9, ]+); these pages were not exported. Review the source before using this workbook\.$/,'第 $1 页未检测到可靠表格，未导出这些页面。请核对原件。');
  }
  return message
   .replace(/^已在本机自动识别 (\d+) 页。请核对文字、表格和扫描页插图。$/,'Local OCR ran on $1 page(s). Check the text, tables and scanned graphics.')
   .replace(/^(\d+) 页未识别到文字，已保留分页。$/,'No text recognized on $1 page(s). Page breaks were preserved.')
   .replace(/^(\d+) 页未识别到文字，请检查原图或空白页。$/,'No text recognized on $1 page(s). Check the original images or blank pages.')
   .replace('已按原页重建内容，请核对复杂排版、分栏和表格。','Review the reconstructed content, especially columns and tables.')
   .replace('自动识别后仍未找到文字。照片可转为 Word 或 PPT 图片对象，文字导出需要清晰的文字或表格。','No text found after local OCR. Use Word or PowerPoint to keep photos as images.')
   .replace('未找到可识别的多列表格。请确认原页包含对齐的行和列。','No aligned table was detected. Check that the source contains rows and columns.');
 };
 const sizeLabel=(bytes:number)=>bytes<1000000?(bytes/1000).toFixed(1)+' KB':(bytes/1000000).toFixed(2)+' MB';
 function reduction(input:number,output:number){
  if(output>=input)return t('未缩小，可尝试其他压缩方式','No reduction. Try another preset.');
  const pct=100*(1-output/input);
  return t('减少 ','Reduced by ')+(pct<0.1?'<0.1':pct.toFixed(1))+'%';
 }
 let cancelling=$state<string[]>([]);
 async function cancelJob(id:string){if(cancelling.includes(id))return;cancelling=[...cancelling,id];try{const task=await api.cancel(id);if(task)taskList=historyRows.merge(taskList,[task]);}catch(e){notify(String(e));}finally{await refreshTasks();cancelling=cancelling.filter(v=>v!==id);}}
 // Events give immediate progress; reconciliation also recovers a dropped terminal event.
 $effect(()=>{if(!native||!running)return;let busy=false;const timer=setInterval(async()=>{if(busy)return;busy=true;try{await refreshTasks();}finally{busy=false;}},1000);return()=>clearInterval(timer);});
 onMount(()=>{try{const list=JSON.parse(readSetting('bpdf-recent','[]'));if(Array.isArray(list))recent=list.filter(r=>r&&typeof r.path==='string'&&typeof r.name==='string'&&typeof r.date==='string').slice(0,12);}catch{}if(!native)return;const cleanups:(()=>void)[]=[];let ended=false;(async()=>{try{const offPair=await listen<{id:string;files:string[]}>('compression-images',e=>{
   comparisons={...Object.fromEntries(Object.entries(comparisons).slice(-7)),[e.payload.id]:e.payload.files};
 });cleanups.push(offPair);const offReview=await listen<{id:string;items:Readback[]}>('conversion-review',e=>{
   const entries=Object.entries(reviews).slice(-7);
   reviews={...Object.fromEntries(entries),[e.payload.id]:e.payload.items};
 });cleanups.push(offReview);const a=await listen<Task>('task-updated' ,e=>{taskList=historyRows.merge(taskList,[e.payload]);});cleanups.push(a);await refreshTasks();caps=await api.capabilities();const b=await listen<string[]>('open-files',e=>openPaths(e.payload));const c=await getCurrentWebviewWindow().onDragDropEvent(e=>{dropActive=e.payload.type==='enter'||e.payload.type==='over';if(e.payload.type==='drop'){dropActive=false;if(selectedTool){toolDialog?.acceptFiles(e.payload.paths);return;}openPaths(e.payload.paths.filter(p=>/\.(pdf|docx?|xlsx?|pptx?)$/i.test(p)));}});const close=await getCurrentWebviewWindow().onCloseRequested(async event=>{flushPosition();if(editor||docs.some(d=>d.dirty)||Object.values(officeDrafts).some(officePending)||editing||running||Object.keys(rooms).length){event.preventDefault();showQuit=true;quitError='';}});cleanups.push(b,c,close);if(ended)cleanups.forEach(c=>c());const launch=await invoke<string[]>('launch_files');if(launch.length)openPaths(launch);}catch(e){notify(String(e));}})();return()=>{ended=true;cleanups.forEach(c=>c());};});
</script>
<svelte:window onkeydown={key} onresize={()=>resizedWidth(paneWidth)}/>
<div class="app-shell" class:mac={isMac} class:reading={section==='reader'} class:fullscreen>
 {#if section!=='reader'}<div class="window-drag-handle" data-tauri-drag-region aria-hidden="true"></div>{/if}

 <Profile {lang} version={appVersion} {recent} tasks={taskList} defaults={defaultTools}
    bind:pinned={popular} bind:recording={recordRecent} bind:visible={showRecent}
    blocked={showQuit||guide||!!passwordPath||!!selectedTool||showCollaboration||showSettings||showShortcuts}
    navigate={profileAction} reopen={path=>openPaths([path])} clear={()=>{clearRecent();void clearHistory();}}/>
 <div class="workspace">
  {#if fullscreen}<div class="fullscreen-edge" aria-hidden="true"></div>{/if}
  <nav class="rail" aria-label={t('主导航','Main navigation')}><button class:active={section==='home'} class="rail-button" title={t('主页','Home')} onclick={()=>section='home'}><BookOpen size={21}/><span>{t('主页','Home')}</span></button><button class:active={section==='tools'} class="rail-button" title={t('全部工具','All tools')} onclick={()=>section='tools'}><Grid2X2 size={21}/><span>{t('工具','Tools')}</span></button><button class:active={section==='tasks'} class="rail-button" title={t('任务','Tasks')} onclick={()=>section='tasks'}><div class="badge-wrap"><Clock3 size={21}/>{#if running}<b>{running}</b>{/if}</div><span>{t('任务','Tasks')}</span></button>{#if docs.length||fullscreen}<div class="rail-separator"></div><button disabled={!docs.length} class:active={section==='reader'} class="rail-button" title={t('阅读','Read')} onclick={()=>section='reader'}><FileText size={21}/><span>{t('阅读','Read')}</span></button>{/if}<button class="rail-button" title={t('局域网协作','LAN collaboration')} onclick={()=>showCollaboration=true}><Users size={20}/><span>{t('协作','Share')}</span></button><div class="rail-bottom"><button class="rail-button" title={t('设置','Settings')} onclick={()=>showSettings=true}><Settings2 size={20}/><span>{t('设置','Settings')}</span></button></div></nav>
  <main use:motion={{key:section,kind:'page'}}>
   {#if section==='home'}
    <div class="home-page"><div class="home-heading"><h1>Better PDF</h1><p>Make PDF better</p></div>
     {#if recovered.length}
      <div class="section-heading"><h2>{t('自动保存的本机副本','Autosaved on this device')}</h2></div>
      {#each recovered as row (row.key)}
       <div class="section-heading"><span>{row.key.split('.').pop()?.toUpperCase()} · {new Date(row.modified*1000).toLocaleString()} · {Math.ceil(row.bytes/1024)} KB</span>
       <button class="text-button" onclick={()=>restoreCopy(row)}>{t('恢复并另存','Recover a copy')}</button>
       <button class="text-button subdued" onclick={()=>restoreCopy(row,true)}>{t('删除','Delete')}</button></div>
      {/each}
     {/if}
     <button class="open-zone" onclick={choosePDF}><div class="paper-art"><div class="paper-back"></div><div class="paper-front"><span class="paper-corner"></span><span class="paper-label">PDF</span><i></i><i></i><i></i></div><span class="paper-plus"><Plus size={21}/></span></div><div class="open-copy"><strong>{t('打开文档','Open a document')}</strong><span>{t('PDF、Word、Excel、PowerPoint','PDF, Word, Excel, PowerPoint')}</span><small>{t('默认本地处理，协作由你开启','Local by default. Share only when you choose.')}</small></div><span class="open-button"><FolderOpen size={17}/>{t('选择文件','Choose a file')}<kbd>⌘ O</kbd></span></button>
     <div class="section-heading"><h2>{t('常用工具','Everyday essentials')}</h2><button class="text-button" onclick={()=>section='tools'}>{t(`查看全部 ${tools.length} 个工具`,`Explore all ${tools.length} tools`)}<ArrowRight size={15}/></button></div>
     <div class="quick-grid" use:motion={{kind:'item'}}>{#each popular as id}{@const tool=toolById(id)}<button class="quick-card" onclick={()=>launchTool(tool)}><span class="tool-icon {toolColor(id)}"><svg width="22" height="22" viewBox="0 0 24 24" stroke="currentColor" fill="none" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" aria-hidden="true"><path d={glyph(id)}/></svg></span><strong>{tool[lang==='zh'?'zh':'en']}</strong><span>{tool[lang==='zh'?'desc':'descEn']}</span><ArrowUpRight size={15} class="card-arrow"/></button>{/each}</div>
     {#if showRecent}
     <div class="section-heading recent-heading"><h2>{t('最近打开','Recently opened')}</h2>{#if recent.length}<button class="text-button subdued" onclick={clearRecent}>{t('清空记录','Clear history')}</button>{/if}</div>
     {#if recent.length}<div class="recent-list">{#each recent as file}<button onclick={()=>openPaths([file.path])}><span class="recent-file-icon"><FileText size={19}/></span><span class="recent-name"><strong>{file.name}</strong><small>{file.path}</small></span><time>{new Date(file.date).toLocaleDateString(lang==='zh'?'zh-CN':'en-US',{month:'short',day:'numeric'})}</time><ChevronRight size={16}/></button>{/each}</div>{:else}<div class="recent-empty" use:motion={{kind:'feedback'}}><Clock3 size={18}/><span>{t('打开过的文档会出现在这里','Your recently opened documents will appear here')}</span></div>{/if}
     {/if}
     <footer class="home-footer"><button class="text-button" onclick={()=>guide=true}><BookOpen size={15}/>{t('新手教程','Quick tour')}</button><button class="text-button" onclick={openGithub}><Github size={15}/> GitHub</button><small>BPDF · {appVersion}</small></footer>
    </div>
   {:else if section==='tools'}
    <div class="tools-page"><div class="page-heading"><div><span class="eyebrow">BETTER PDF</span><h1>{t('所有工具','All tools')}</h1><p>{t('按用途或格式搜索，按回车打开首个结果。','Search by task or format. Press Enter for the first match.')}</p></div><div class="tool-search"><Search size={17}/><input type="search" maxlength="96" aria-label={t('搜索工具','Search tools')} bind:value={query} onkeydown={searchKey} oninput={()=>category='all'} placeholder={t('搜索工具、格式或用途','Find a tool, format or task')}/><kbd>{isMac?'⌘ K':'Ctrl K'}</kbd></div></div><div class="filter-chips"><button class:chosen={category==='all'} onclick={()=>category='all'}>{t('全部','All')} <small>{tools.length}</small></button>{#each groups as g}<button class:chosen={category===g.id} onclick={()=>category=g.id}>{g[lang==='zh'?'zh':'en']}</button>{/each}</div>
     <div class="tool-results" use:motion={{key:category,kind:'item',initial:false}}>
     {#each sections as group (group.id)}{@const items=group.items}{#if items.length}<section class="tool-group"><h2><span class="group-dot {group.color}"></span>{group.title}<small>{items.length}</small></h2><div class="tools-grid">{#each items as tool (tool.id)}<button class="tool-card" data-tool={tool.id} onclick={()=>launchTool(tool)}><span class="tool-icon {toolColor(tool.id)}"><svg width="22" height="22" viewBox="0 0 24 24" stroke="currentColor" fill="none" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" aria-hidden="true"><path d={glyph(tool.id)}/></svg></span><div><strong>{tool[lang==='zh'?'zh':'en']}</strong><p>{tool[lang==='zh'?'desc':'descEn']}</p></div><ChevronRight size={15}/></button>{/each}</div></section>{/if}{/each}{#if !filteredTools.length}<div class="empty-state" use:motion={{kind:'feedback'}}><Search size={35}/><h2>{t('没有找到匹配的工具','No matching tools')}</h2><button class="text-button" onclick={()=>{query='';category='all';}}>{t('清除筛选','Clear filters')}</button></div>{/if}
     </div>
    </div>
   {:else if section==='tasks'}
    <div class="tasks-page"><div class="page-heading"><div><span class="eyebrow">WORKING QUIETLY, LOCALLY</span><h1>{t('处理任务','Your tasks')}</h1><p>{t('转换在后台进行，你可以继续阅读。','Conversions run in the background while you keep reading.')}</p></div>
     {#if taskList.some(terminal)}
      <button class="text-button clear-history" disabled={clearingHistory} title={t('只移除已结束的任务记录，保留所有文件','Remove finished tasks only. All files are kept.')} onclick={clearHistory}><Trash2 size={14}/>{t('清除历史','Clear history')}</button>
     {/if}
    </div>{#if !taskList.length}<div class="empty-state" use:motion={{kind:'feedback'}}><Clock3 size={40} strokeWidth={1.2}/><h2>{t('这里还很安静','Nothing in the queue')}</h2><p>{t('从工具中开始一个任务，进度和结果会出现在这里。','Start with a tool. Progress and results will appear here.')}</p><button class="primary" onclick={()=>section='tools'}>{t('浏览工具','Explore tools')}<ArrowRight size={16}/></button></div>{/if}
    <div class="task-list">{#each [...taskList].reverse() as task (task.id)}<article class="task-card" use:motion={{key:task.state,kind:'feedback'}}><div class="task-state" class:success={task.state==='completed'} class:failure={task.state==='failed'}>{#if task.state==='completed'}<CheckCircle2 size={24}/>{:else if task.state==='failed'}<XCircle size={24}/>{:else if task.state==='cancelled'}<X size={24}/>{:else}<LoaderCircle size={24} class="spin"/>{/if}</div><div class="task-body"><div class="task-heading"><strong>{toolById(task.tool)?.[lang==='zh'?'zh':'en']||task.tool}</strong><span>{t(({completed:'已完成',failed:'失败',cancelled:'已取消',running:'处理中',queued:'等待中'}as Record<string,string>)[task.state],task.state)}</span></div>{#if task.state==='running'||task.state==='queued'}<div class="progress-track"><div style:width="{Math.max(2,task.progress*100)}%"></div></div>{/if}<p class:task-error={task.state==='failed'}>{taskLabel(task.message)}</p>{#if task.inputBytes&&task.outputBytes!==undefined}<p>{sizeLabel(task.inputBytes)} → {sizeLabel(task.outputBytes)} · {reduction(task.inputBytes,task.outputBytes)}</p>{/if}{#each task.warnings as warning}<p class="task-warning">{taskLabel(warning)}</p>{/each}{#if comparisons[task.id]?.length}<button class="text-button" onclick={()=>comparing=task.id}>{t('放大对比导出文件','Compare actual output')}</button>{/if}{#if reviews[task.id]?.length}<button class="text-button" onclick={()=>reviewing=task.id}>{t('核对问题页','Review flagged pages')} · {reviews[task.id].length}</button>{/if}{#each task.outputs as path}<button class="text-button output-link" title={path} onclick={()=>revealItemInDir(path)}><FolderOpen size={15}/>{path.split(/[\\/]/).pop()}<ArrowUpRight size={14}/></button>{/each}</div>{#if task.state==='running'||task.state==='queued'}<button class="secondary" disabled={cancelling.includes(task.id)||task.message==='Cancelling…'} onclick={()=>cancelJob(task.id)}>{t(cancelling.includes(task.id)||task.message==='Cancelling…'?'正在取消…':'取消',cancelling.includes(task.id)||task.message==='Cancelling…'?'Cancelling…':'Cancel')}</button>{/if}</article>{/each}</div></div>
   {:else if section==='reader'&&active}
    <div class="reader-shell"><div class="tabs-row"><div class="document-tabs" data-tauri-drag-region>{#each docs as doc}<div class:current={doc.id===activeId} class="document-tab"><button onclick={()=>switchDoc(doc.id)}><FileText size={15}/><span>{doc.name}</span>{#if doc.dirty}<b class="dirty-dot"></b>{/if}</button><button title={t('关闭文档','Close document')} onclick={()=>closeDoc(doc.id)}><X size={13}/></button></div>{/each}<button class="icon-button" title={t('打开文档','Open document')} onclick={choosePDF}><Plus size={17}/></button></div></div>
     <div class="reader-content">
      {#if sidebar}<aside class="document-sidebar" style:width="{paneWidth}px" style:min-width="{paneWidth}px" in:surfaceTransition={{kind:'panel'}} out:surfaceTransition={{kind:'panel',exit:true}}><div class="side-tabs"><button class:chosen={sideTab==='pages'} title={t('页面','Pages')} onclick={()=>sideTab='pages'}><Layers size={17}/></button><button class:chosen={sideTab==='outline'} title={t('目录','Outline')} onclick={()=>sideTab='outline'}><List size={17}/></button><button class:chosen={sideTab==='bookmarks'} title={t('本地书签','Local bookmarks')} onclick={()=>sideTab='bookmarks'}><Bookmark size={17}/></button><button class:chosen={sideTab==='search'} title={t('搜索','Search')} onclick={()=>sideTab='search'}><Search size={17}/></button></div><div class="side-scroll" use:motion={{key:sideTab,kind:'panel'}}>{#if sideTab==='pages'}{#key active.id}<ThumbnailPages doc={active} width={paneWidth-42} {page} onselect={go}/>{/key}{:else if sideTab==='outline'}{#each flattenOutline(active.outline) as item}<button class="outline-item" style:padding-left="{14+item.depth*12}px" onclick={()=>go(item.page)}>{item.title}</button>{:else}<p class="side-empty">{t('文档没有目录','No document outline')}</p>{/each}{:else if sideTab==='bookmarks'}{#key active.id}<Bookmarks path={active.path} pages={active.pages} {page} {lang} onselect={go} onerror={notify}/>{/key}{:else}
       <SearchPanel {lang} bind:query={searchQuery} bind:fuzzy {hits} {searching} {searched}
        index={searchIndex} onfind={doSearch} onstop={stopSearch} onselect={selectHit}/>
      {/if}</div><!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions --><div role="separator" tabindex="0" aria-label={t('调整分页栏宽度','Resize page pane')} aria-orientation="vertical" aria-valuemin="150" aria-valuemax="420" aria-valuenow={Math.round(paneWidth)} class="pane-resizer" onpointerdown={resizePane} onkeydown={e=>{if(e.key==='ArrowLeft'||e.key==='ArrowRight'){e.preventDefault();resizedWidth(paneWidth+(e.key==='ArrowRight'?10:-10));}}}></div></aside>{/if}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="page-viewport" tabindex="0" role="region" aria-label={t('文档工作区','Document workspace')} use:pinchZoom={zoomAt} bind:this={viewport} use:motion={{key:active.id+':'+view+':'+fullscreen,kind:'document'}}>{#key active.id}<ReaderPages bind:this={pageView} doc={active} {scale} mode={active.format&&active.format!=='pdf'?'read':mode} {view} {page} {viewport} onselect={selection} onvisible={visible} onerror={notify}/>{/key}</div>
      {#if active.format&&active.format!=='pdf'}{#key active.id}<OfficeEditor doc={active} {lang} drafts={officeDrafts} onchange={d=>{docs=docs.map(old=>old.id===d.id?d:old);page=Math.min(page,d.pages-1);}} onbusy={v=>editing=v} onerror={notify}/>{/key}{/if}
      {#if editor&&(!active.format||active.format==='pdf')}<aside class="edit-inspector" in:surfaceTransition={{kind:'panel'}} out:surfaceTransition={{kind:'panel',exit:true}}><div class="field-heading"><strong>{t(editor.kind==='text'?'编辑文字':editor.kind==='image'?'编辑图片':'添加批注',editor.kind==='text'?'Edit text':editor.kind==='image'?'Edit image':'Add note')}</strong><button class="icon-button" onclick={()=>{void pendingInput?.discard().catch(()=>notify(t("草稿清理失败","Could not clear draft")));editor=null}}><X size={16}/></button></div>{#if rooms[active.id]&&editor.baseRevision!==active.revision}<p class="hint">{t('共享文档有新修改。同页内容可能需要重新选择；其他页修改不影响提交。','The shared document has changed. Reselect if this page changed; other pages do not block your edit.')}</p><button class="secondary" onclick={keepDraft}>{t('保留草稿并重新选择','Keep draft and reselect')}</button>{/if}{#if editor.kind!=='image'&&drafts[active.id]!==undefined}<button class="text-button" onclick={()=>{if(editor)editor.text=drafts[active.id];delete drafts[active.id];}}>{t('恢复保留的文字草稿','Restore saved text draft')}</button>{/if}{#if editor.kind!=='image'}<label>{t('内容','Content')}<textarea rows="6" bind:value={editor.text}></textarea></label>
        {#if !rooms[active.id]}
          {#key JSON.stringify([active.id,editor.page,editor.kind,editor.rect,editor.point,editor.baseRevision])}
           <InputDraft bind:this={pendingInput} {lang} id={active.id} revision={editor.baseRevision??active.revision}
            location={JSON.stringify([editor.kind,editor.page,editor.kind==='note'?null:editor.rect])}
            original={editor.originalText??''} value={editor.text??''} restore={text=>{if(editor)editor.text=text}}/>
          {/key}
        {/if}{/if}{#if editor.kind==='text'}<label>{t('字体','Font')}<select bind:value={editor.font}>{#if editor.sourceFont}<option value="__original__">{t('同步原字体','Match original')} · {editor.sourceFont}</option>{/if}<option value="zh-Hans">{t('内置中文字体','Bundled Chinese font')}</option><option value="Helvetica">Helvetica</option><option value="Times-Roman">Times Roman</option><option value="Courier">Courier</option></select></label><label>{t('字号','Font size')}<input type="number" min="4" max="200" bind:value={editor.size}/></label><label>{t('颜色','Color')}<input type="color" value={'#'+(editor.color||[0,0,0]).map((c:number)=>Math.round(c*255).toString(16).padStart(2,'0')).join('')} onchange={e=>{const c=e.currentTarget.value;editor={...editor,color:[parseInt(c.slice(1,3),16)/255,parseInt(c.slice(3,5),16)/255,parseInt(c.slice(5,7),16)/255]};}}/></label><p class="hint">{t('默认同步原字体、字号与颜色。原字体缺字时会提示选择替代字体。','Matches the original font, size and color. Missing glyphs require choosing a replacement font.')}</p>{/if}{#if editor.kind==='image'}<button class="secondary" onclick={replaceImage}><Image size={16}/>{t('选择替换图片','Choose replacement')}</button>{#if editor.path}<p class="hint">{editor.path.split(/[\\/]/).pop()}</p>{/if}{/if}{#if editor.targetRect}<div class="option-grid">{#each ['X','Y',t('右边界','Right'),t('下边界','Bottom')] as label,i}<label>{label}<input type="number" step="1" bind:value={editor.targetRect[i]}/></label>{/each}</div>{/if}<button class="secondary" disabled={editing||previewing} onclick={previewEdit}>{previewing?t('正在生成预览…','Generating preview…'):t('预览修改','Preview changes')}</button>{#if editPreview}<figure class="edit-preview" use:motion={{key:editPreview,kind:'item'}}><img src={editPreview} alt={t('修改后页面预览','Edited page preview')}/><figcaption>{t('预览不更改文档，确认后应用修改。','Preview only. Apply to update the document.')}</figcaption></figure>{/if}<button class="primary" disabled={editing} onclick={()=>editor&&apply($state.snapshot(editor))}>{#if editing}<LoaderCircle size={15} class="spin"/>{:else}<Check size={15}/>{/if}{t('应用修改','Apply changes')}</button>{#if editor.kind==='image'}<button class="text-button danger" disabled={editing} onclick={()=>editor&&apply({...$state.snapshot(editor),remove:true})}>{t('删除这张图片','Delete this image')}</button>{/if}</aside>{/if}
     </div>     <div class="reader-toolbar"><div class="toolbar-group"><button class:pressed={sidebar} class="icon-button" aria-pressed={sidebar} title={t('显示／隐藏分页栏 (F4)','Show / hide page pane (F4)')} onclick={()=>sidebar=!sidebar}><PanelLeft size={18}/></button><button class="icon-button" title={t('返回上一位置 (Alt ←)','Previous location (Alt ←)')} disabled={!navigation[active.id]?.back.length} onclick={()=>navigate('back')}><Undo2 size={16}/></button><button class="icon-button" title={t('前进 (Alt →)','Next location (Alt →)')} disabled={!navigation[active.id]?.forward.length} onclick={()=>navigate('forward')}><Redo2 size={16}/></button><button class="icon-button" title={t('上一页','Previous page')} disabled={page===0} onclick={()=>go(page-1)}><ChevronLeft size={18}/></button><input class="page-number" aria-label={t('页码','Page number')} type="number" min="1" max={active.pages} value={page+1} onchange={e=>go(Number(e.currentTarget.value)-1)}/><span class="page-count">/ {active.pages}</span><button class="icon-button" title={t('下一页','Next page')} disabled={page===active.pages-1} onclick={()=>go(page+1)}><ChevronRight size={18}/></button></div><div class="toolbar-group zoom-group"><button class="icon-button" title={t('缩小','Zoom out')} onclick={()=>zoom(-.1)}><ZoomOut size={17}/></button><button class="zoom-label" title={t('适合宽度','Fit width')} onclick={fit}>{Math.round(scale*100)}%</button><button class="icon-button" title={t('放大','Zoom in')} onclick={()=>zoom(.1)}><ZoomIn size={17}/></button><select class="view-select" aria-label={t('阅读模式','View mode')} bind:value={view}><option value="continuous">{t('连续','Continuous')}</option><option value="single">{t('单页','Single page')}</option><option value="spread">{t('双页','Two pages')}</option></select></div><div class="toolbar-group toolbar-right">{#if active.format==='pdf'}<select class="view-select" aria-label={t('当前页快捷工具','Current page tools')} value="" onchange={e=>{const tool=toolById(e.currentTarget.value);e.currentTarget.value='';if(tool)launchTool(tool,true);}}><option value="">{t('当前页…','This page…')}</option><option value="rotate">{t('旋转','Rotate')}</option><option value="extract">{t('提取','Extract')}</option><option value="crop">{t('裁剪','Crop')}</option></select>{/if}<button class="icon-button" aria-pressed={fullscreen} disabled={fullscreenBusy} title={t(fullscreen?'退出全屏 (Esc)':'全屏 (⌘/Ctrl L)',fullscreen?'Exit full screen (Esc)':'Full screen (⌘/Ctrl L)')} onclick={toggleFullscreen}>{#if fullscreen}<Minimize2 size={18}/>{:else}<Maximize size={18}/>{/if}</button>{#if rooms[active.id]}<button class="text-button" title={rooms[active.id].error||t('协作已连接','Connected')} onclick={()=>showCollaboration=true}><Users size={15}/>{rooms[active.id].error?t('连接中断','Offline'):t('协作中','Shared')}</button>{/if}{#if !active.format||active.format==='pdf'}<button class="text-button" class:pressed={editTools} onclick={()=>{editTools=!editTools;if(!editTools){mode='read';editor=null;}}}><PenLine size={16}/>{t('编辑','Edit')}</button>{/if}<button class="icon-button" title={t('撤销','Undo')} disabled={!active.canUndo||editing||!!rooms[active.id]} onclick={()=>history('undo')}><Undo2 size={17}/></button><button class="icon-button" title={t('重做','Redo')} disabled={!active.canRedo||editing||!!rooms[active.id]} onclick={()=>history('redo')}><Redo2 size={17}/></button><span class="toolbar-divider"></span><button class="icon-button" title={t('系统打印预览','System print preview')} onclick={print}><Printer size={17}/></button><button class="primary small" onclick={saveCopy}><Download size={15}/>{t('另存为','Save a copy')}</button></div></div>
     {#if editTools&&(!active.format||active.format==='pdf')}<div class="edit-toolbar" in:surfaceTransition={{kind:'item'}} out:surfaceTransition={{kind:'item',exit:true}}><div class="mode-buttons">{#each [{id:'read',zh:'阅读',en:'Read',icon:MousePointer2},{id:'text',zh:'编辑文字',en:'Text',icon:Type},{id:'image',zh:'图片',en:'Images',icon:Image},{id:'highlight',zh:'高亮',en:'Highlight',icon:Highlighter},{id:'note',zh:'批注',en:'Notes',icon:MessageSquare},{id:'ink',zh:'手绘',en:'Draw',icon:PenLine},{id:'form',zh:'表单',en:'Forms',icon:SquareCheck}] as item}{@const Icon=item.icon}<button class:chosen={mode===item.id} onclick={()=>{mode=item.id;editor=null;}}><Icon size={15}/>{item[lang==='zh'?'zh':'en']}</button>{/each}</div><button class="text-button" onclick={()=>section='tools'}><Grid2X2 size={15}/>{t('全部工具','All tools')}</button></div>{/if}
<footer class="reader-status"><span>{active.name}</span><span>{mode==='text'?t('点击文字编辑；双击空白处添加文字','Click text to edit; double-click blank space to add text'):mode==='image'?t('点击图片进行替换或删除','Click an image to replace or delete'):mode==='highlight'?t('拖动选择需要高亮的文字','Drag to select text to highlight'):mode==='ink'?t('在页面上拖动绘制','Drag on the page to draw'):t('原文件未修改','Original file unchanged')}</span><span>{active.pages} {t('页','pages')}</span></footer>
    </div>
   {/if}
  </main>
 </div>
</div>
{#if selectedTool}<ToolDialog bind:this={toolDialog} tool={selectedTool} {lang} initial={toolInputs} sourceName={toolSourceName} initialPages={toolPages} onclose={closeTool} onsubmit={()=>{section='tasks';void refreshTasks();}} onerror={notify}/>{/if}
{#if toast}<div class="toast" role="status" in:surfaceTransition={{kind:'feedback'}} out:surfaceTransition={{kind:'feedback',exit:true}}><span>{toast}</span><button class="icon-button" onclick={()=>toast=''}><X size={15}/></button></div>{/if}
{#if opening}<div class="opening-indicator" in:surfaceTransition={{kind:'feedback'}} out:surfaceTransition={{kind:'feedback',exit:true}}><LoaderCircle size={17} class="spin"/>{t('正在打开文档…','Opening document…')}</div>{/if}
{#if dropActive}<div class="drop-overlay" in:surfaceTransition={{kind:'backdrop'}} out:surfaceTransition={{kind:'backdrop',exit:true}}><FileText size={48}/><h2>{selectedTool?t('放开，将文件添加到工具','Drop to add files to this tool'):t('放开，开始阅读','Drop to start reading')}</h2></div>{/if}
{#if passwordPath}<div class="modal-backdrop" use:motion={{kind:'backdrop'}}><form class="compact-dialog" in:surfaceTransition={{kind:'dialog'}} out:surfaceTransition={{kind:'dialog',exit:true}} onsubmit={e=>{e.preventDefault();if(!opening)void submitPassword();}}><h2>{t('打开受保护的文档','Open a protected document')}</h2><p>{passwordPath.split(/[\\/]/).pop()}</p><label>{t('打开密码','Opening password')}<input type="password" bind:value={password} autocomplete="off"/></label>{#if passwordError}<p class="error-message">{passwordError}</p>{/if}<div class="button-row"><button type="button" class="secondary" onclick={()=>{pendingReaderTool=null;passwordPath='';}}>{t('取消','Cancel')}</button><button class="primary" type="submit">{t('打开','Open')}</button></div></form></div>{/if}
{#if showSettings}<div class="modal-backdrop" use:motion={{kind:'backdrop'}}><div class="compact-dialog settings-dialog" in:surfaceTransition={{kind:'dialog'}} out:surfaceTransition={{kind:'dialog',exit:true}} role="dialog" aria-modal="true" aria-label={t('设置','Settings')}><div class="field-heading"><h2>{t('偏好设置','Preferences')}</h2><button class="icon-button" onclick={()=>showSettings=false}><X size={18}/></button></div><ThemePicker {lang} bind:theme bind:phase bind:accent {night}/><button class="text-button" onclick={()=>{showSettings=false;guide=true;}}><BookOpen size={16}/>{t('重新查看新手教程','Replay quick tour')}</button><label>{t('界面语言','Interface language')}<select bind:value={lang}><option value="zh">简体中文</option><option value="en">English</option></select></label><div class="settings-note"><ShieldCheck size={20}/><p>{t('文档在本地处理。仅开启协作时，与持有邀请码的局域网成员共享当前副本。','Documents are processed locally. Sharing sends the selected copy only to invited LAN peers.')}</p></div><div class="runtime-status"><strong>{t('内置处理组件','Bundled components')}</strong>{#each Object.entries(caps) as [name,ready]}<div><span>{name}</span><small class:ready>{ready?t('就绪','Ready'):t('未安装','Missing')}</small></div>{/each}</div><label>GitHub<input type="url" bind:value={githubUrl} placeholder="https://github.com/owner/repository"/></label><p class="settings-version">BPDF {appVersion} · AGPL-3.0</p></div></div>{/if}

{#if showCollaboration}<CollaborationDialog {lang} draft={collaborationDraft} document={active} room={active?rooms[active.id]:undefined} onclose={()=>showCollaboration=false} onjoined={joined} onleave={leaveRoom} onretry={()=>syncRooms(true)}/>{/if}

{#if showShortcuts}<div class="modal-backdrop" use:motion={{kind:'backdrop'}}><div class="compact-dialog" in:surfaceTransition={{kind:'dialog'}} out:surfaceTransition={{kind:'dialog',exit:true}} role="dialog" aria-modal="true" aria-label={t('快捷键','Keyboard shortcuts')}><div class="field-heading"><h2>{t('快捷键','Keyboard shortcuts')}</h2><button class="icon-button" onclick={()=>showShortcuts=false}><X size={18}/></button></div>{#each [
 [t('放大 / 缩小','Zoom in / out'),'+ / −'],[t('全屏','Full screen'),'L'],[t('分页栏','Page pane'),'Shift + L'],[t('打开 / 另存 / 查找','Open / Save copy / Find'),'O / S / F'],[t('打印 / 关闭文档','Print / Close document'),'P / W'],[t('适合页面 / 实际大小 / 适合宽度','Fit page / Actual size / Fit width'),'0 / 1 / 2'],[t('跳转页码','Go to page'),'Shift + N'],[t('下一个 / 上一个查找结果','Next / Previous search result'),'G / Shift + G'],[t('撤销 / 重做','Undo / Redo'),'Z / Shift + Z']
 ] as row}<p class="shortcut-row"><span>{row[0]}</span><kbd>{isMac?'⌘':'Ctrl'} + {row[1]}</kbd></p>{/each}<p class="shortcut-row"><span>{t('切换文档标签','Switch document tab')}</span><kbd>Ctrl + Tab / Shift + Tab</kbd></p><p class="shortcut-row"><span>{t('首页 / 末页','First / Last page')}</span><kbd>Home / End</kbd></p><p class="shortcut-row"><span>{t('上一屏 / 下一屏','Previous / Next screen')}</span><kbd>Page Up / Page Down · Shift + Space / Space</kbd></p><p class="shortcut-row"><span>{t('分页栏 / 退出全屏','Page pane / Exit full screen')}</span><kbd>F4 / Esc</kbd></p><p class="hint">{t('双指捏合缩放，双指平移滚动。','Pinch to zoom; two-finger pan to scroll.')}</p><p class="hint">{t('输入文字时保留常规编辑按键。Office 编辑中使用 ⌘/Ctrl + Enter 应用当前修改。','Typing keeps normal editing keys. Use ⌘/Ctrl + Enter to apply the current Office edit.')}</p></div></div>{/if}

{#if showQuit}<div class="modal-backdrop" style="z-index:1000" use:motion={{kind:'backdrop'}}><div class="compact-dialog" role="alertdialog" aria-modal="true" aria-labelledby="quit-title" tabindex="-1" use:quitFocus in:surfaceTransition={{kind:'dialog'}}><h2 id="quit-title">{t('保存修改后退出？','Save changes before quitting?')}</h2><p>{t('保存将更新原文件；另存为可选择新位置。所有文档保存成功后才会退出。','Save updates original files; Save As lets you choose new locations. Quit only after all documents save successfully.')}</p>{#if running||editing}<p class="hint">{t('当前仍有处理中的任务，请等待完成或取消任务后再退出。','Processing is still active. Wait for completion or cancel tasks before quitting.')}</p>{/if}{#if Object.keys(rooms).length}<p class="hint">{t('协作文档将另存为本地副本；退出后结束连接。','Shared documents are saved as local copies; quitting ends connections.')}</p>{/if}{#if quitError}<p class="error-message" role="alert">{quitError}</p>{/if}<div class="quit-actions"><button class="primary" disabled={quitBusy} onclick={()=>finishQuit('save')}>{t('保存并退出','Save and Quit')}</button><button class="secondary" disabled={quitBusy} onclick={()=>finishQuit('copy')}>{t('另存为并退出','Save As and Quit')}</button><button class="secondary" disabled={quitBusy} onclick={()=>finishQuit('discard')}>{t('放弃并退出','Discard and Quit')}</button><button class="secondary" disabled={quitBusy} onclick={()=>showQuit=false}>{t('取消','Cancel')}</button></div></div></div>{/if}
<style>.quit-actions{display:grid;gap:8px;margin-top:20px}.quit-actions .primary{background:#3979ed;color:#fff}</style>

{#if guide&&!showQuit&&!passwordPath}<Welcome {lang} finish={finishGuide}/>{/if}

{#if reviewing && reviews[reviewing]}<ConversionReview {lang} items={reviews[reviewing]} close={()=>reviewing=''}/>{/if}

{#if comparing && comparisons[comparing]}<OutputComparison {lang} files={comparisons[comparing]} close={()=>comparing=''}/>{/if}
