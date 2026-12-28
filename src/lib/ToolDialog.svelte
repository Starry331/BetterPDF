<script lang="ts">
 import {pageOrder} from "./page-order";
 import {pageRange,selectInputs} from './tool-input';
 import {compressionPresets,safePreset} from './tool-presets';
 import {motion,surfaceTransition} from './motion';
 import {untrack,onDestroy} from 'svelte';
 import {invoke} from '@tauri-apps/api/core';import {imageUrl} from './api';
 import {open,save} from '@tauri-apps/plugin-dialog';
 import {X,Plus,ArrowUp,ArrowDown,FileText,Eye,ArrowRight,FolderOpen,LockKeyhole,LoaderCircle} from 'lucide-svelte';
 import type {Tool,Language} from './types';import {api,native} from './api';
 let {tool,lang,initial=[],sourceName='',initialPages='',onclose,onsubmit,onerror}:{tool:Tool;lang:Language;initial?:string[];sourceName?:string;initialPages?:string;onclose:()=>void;onsubmit:()=>void;onerror:(s:string)=>void}=$props();
 const t=(zh:string,en:string)=>lang==='zh'?zh:en;
 let files=$state<string[]>(untrack(()=>[...initial]));let options=$state<Record<string,any>>({pages:untrack(()=>tool.id==='page_numbers'?'':initialPages|| (tool.id==='blank_page'?'1':'')),angle:90,width:595,height:842,left:20,top:20,right:20,bottom:20,chunk:1,dpi:144,text:'',watermarkText:'',size:32,opacity:.25,password:'',newPassword:'',quality:'balanced',language:'chi_sim+chi_tra+eng',colorMode:'gray',autoRotate:true});
 let presetSaved=$state(false);
 const presetKey=untrack(()=>'bpdf-tool-preset:'+tool.id);
 untrack(()=>{try{const saved=localStorage.getItem(presetKey);if(saved){options={...options,...safePreset(JSON.parse(saved))};presetSaved=true;}}catch{}});
 function savePreset(){try{localStorage.setItem(presetKey,JSON.stringify(safePreset(options)));presetSaved=true;}catch{onerror(t('未能保存常用参数。','Could not save preset.'));}}
 function forgetPreset(){try{localStorage.removeItem(presetKey);presetSaved=false;}catch{onerror(t('未能删除常用参数。','Could not remove preset.'));}}
 let imagePage=$state(1),watermarkKind=$state('text');let imageSelection=$state<{bounds:number[];image:string;candidates:{id:number;rect:number[];hash:string}[]}|null>(null);
 let busy=$state(false);let preview=$state<{pages:number;selected:number;message:string;original?:string;image?:string;affected?:number;instances?:number;remaining?:[number,number]|null;sampleSizes?:[number,number]|null}|null>(null);let previewError=$state('');let localError=$state('');let folderName=$state(untrack(()=>'BPDF-'+tool.id));let showPassword=$state(false);
 let targetMB=$state<number|undefined>();
 function modal(el:HTMLDialogElement){el.showModal()}
 let compare=$state(false),original=$state(false),zoom=$state(2);
 const invalidTarget=$derived(targetMB!==undefined&&(!Number.isFinite(targetMB)||targetMB<0.01||targetMB>2048));
 const signature=$derived(JSON.stringify([tool.id,files,options,targetMB]));let generation=0;
 let inspecting=$state<AbortController|null>(null);
 function cancelInspection(){inspecting?.abort();}
 function filename(path:string){return sourceName&&path===initial[0]?sourceName:path.split(/[\\/]/).pop()||'document';}
 $effect(()=>{signature;untrack(()=>{cancelInspection();preview=null;previewError='';localError='';generation++;});});
 onDestroy(()=>{cancelInspection();generation++;});
 const compression=$derived(compressionPresets.find(level=>level.id===options.quality)??compressionPresets[2]);
 const compressionLabel=$derived(t(compression.zh,compression.en));
 const autoOCR=$derived(['to_docx','to_pptx','to_xlsx','to_md','to_epub','to_txt'].includes(tool.id));
 const fields=$derived(autoOCR?['language']:(tool.fields||[]));const folderOutput=$derived(tool.ext==='folder'||(files.length>1&&!['merge','images_pdf'].includes(tool.id)));
 const sourceSignature=$derived(JSON.stringify([files,options.password,imagePage]));
 $effect(()=>{sourceSignature;untrack(()=>{imageSelection=null;options.watermarkImageHash='';});});
 let suggestions=$state<{candidates:{kind:string;text:string;hash:string;region:number[];page:number;pages:number[]}[];sampled:number;total:number;warnings:string[]}|null>(null);
 async function detectWatermarks(){if(!files.length||busy)return;busy=true;localError='';const key=sourceSignature;try{const result=await invoke<NonNullable<typeof suggestions>>('watermark_suggestions',{input:files[0],password:options.password||''});if(key===sourceSignature)suggestions=result;}catch(e){localError=String(e)==='Output already exists. Choose a new name.'?t('目标已存在，请换一个文件名或文件夹名。','Output already exists. Choose a new name.'):String(e);}finally{busy=false;}}
 function selectSuggestion(c:NonNullable<typeof suggestions>['candidates'][number]){watermarkKind=c.kind;options.watermarkText=c.text;options.watermarkImageHash=c.hash;options.watermarkRegion=c.region;preview=null;}
 $effect(()=>{sourceSignature;untrack(()=>{suggestions=null;options.watermarkRegion=null;});});
 async function findImages(){if(!files.length||busy)return;busy=true;localError='';const signature=sourceSignature;try{const result=await invoke<{bounds:number[];image:string;candidates:{id:number;rect:number[];hash:string}[]}>('watermark_candidates',{input:files[0],password:options.password||'',page:imagePage-1});if(signature===sourceSignature)imageSelection={...result,image:imageUrl(result.image)};}catch(e){localError=String(e)==='Output already exists. Choose a new name.'?t('目标已存在，请换一个文件名或文件夹名。','Output already exists. Choose a new name.'):String(e);}finally{busy=false;}}
 const multiple=$derived(!!tool.multiple||tool.id==='merge');
 const inputHint=$derived.by(()=>{
  if(tool.id==='blank_page'&&!/^[1-9][0-9]{0,4}$/.test(pageRange(options.pages)))return t('请填写单个有效页码。','Enter one page number.');
  if(tool.id==='merge'&&files.length<2)return t('请选择至少两个 PDF 文件。','Choose at least two PDF files.');
  if(tool.id==='delete'&&['','all'].includes(pageRange(options.pages)))return t('请填写要删除的页码，至少保留一页。','Specify pages to remove. Keep at least one page.');
  if(tool.id==='watermark'){
   if(!options.text.trim())return t('请输入水印文字。','Enter watermark text.');
   if(!(options.opacity>0&&options.opacity<=1))return t('水印不透明度应大于 0，且不超过 1。','Watermark opacity must be greater than 0 and at most 1.');
  }
  if(tool.id==='protect'){
   if(!options.newPassword)return t('请输入新打开密码。','Enter a new opening password.');
   if(new TextEncoder().encode(options.newPassword).byteLength>127)return t('新密码过长，请缩短至 127 个 UTF-8 字节以内。','Shorten the new password to at most 127 UTF-8 bytes.');
   if(options.newPassword.includes('\0'))return t('密码不能包含空字符。','Passwords cannot contain a null character.');
   if(/[,\r\n]/.test(options.newPassword))return t('密码不能包含英文逗号或换行。','Passwords cannot contain commas or line breaks.');
  }
  return '';
 });
 const needsPreview=$derived((tool.id==='clear_reviews'||tool.id==='delete'||tool.id==='remove_watermark')&&!preview);
 const cannotStart=$derived(invalidTarget||!files.length||busy||!!inputHint||needsPreview);
 function parameters(){return {...$state.snapshot(options),...(targetMB?{targetBytes:Math.floor(targetMB*1000000)}:{}),pages:pageRange(options.pages)};}
 export function acceptFiles(paths:string[]){
  if(busy){onerror(t('请等待当前操作完成。','Wait for the current action to finish.'));return;}
  const result=selectInputs(files,paths,tool.input||['pdf'],multiple);
  if(result==='unsupported'){localError=t('文件未添加，请检查格式。支持 ','No files added. Supported formats include ')+(tool.input||['pdf']).join(', ');return;}
  if(result==='single'){localError=t('此工具一次处理一个文件。','Choose one file at a time for this tool.');return;}
  files=result;localError='';preview=null;
 }
 async function choose(){
  if(!native){localError=t('请在桌面应用中打开本地文件。','Open local files in the desktop application.');return;}
  try{
   const result=await open({multiple,filters:[{name:t('支持的文件','Supported files'),extensions:tool.input||['pdf']}]});
   if(result)acceptFiles(Array.isArray(result)?result:[result]);
  }catch(e){localError=String(e);}
 }
 function move(i:number,d:number){const a=[...files];[a[i],a[i+d]]=[a[i+d],a[i]];files=a;preview=null;}
 async function pagePreset(kind:'odd'|'even'|'duplex'|'reverse'){
  if(busy||files.length!==1)return;
  busy=true;localError='';
  const key=sourceSignature,controller=new AbortController();
  inspecting=controller;
  try{
   const {pages}=await api.preview('extract',[...files],{...parameters(),pages:'1'},controller.signal);
   if(controller.signal.aborted||key!==sourceSignature)return;
   if(!Number.isInteger(pages)||pages<1||pages>20000)throw Error(t('页数超出范围','Invalid page count'));
   if(kind==='even'&&pages<2)throw Error(t('没有偶数页','No even pages'));
   options.pages=pageOrder(pages,kind).join(',');
  }catch(e){if(!controller.signal.aborted)localError=String(e)}
  finally{inspecting=null;busy=false}
 }
 async function inspect(){
  if(busy||inputHint)return;
  busy=true;previewError='';preview=null;
  const key=signature,request=++generation,controller=new AbortController();
  inspecting=controller;
  try{
   const result=await api.preview(tool.id,[...files],parameters(),controller.signal);
   if(!controller.signal.aborted&&request===generation&&key===signature)preview=result;
  }catch(e){
   if(!controller.signal.aborted&&request===generation&&key===signature)previewError=String(e)==='Cannot delete every page'?t('无法删除所有页面，请至少保留一页。','Keep at least one page.'):String(e);
  }finally{inspecting=null;busy=false;}
 }
 async function execute(){localError='';if(cannotStart)return;busy=true;try{let output:string|null=null;if(folderOutput){const dir=await open({directory:true,multiple:false});if(typeof dir==='string'){if(!folderName.trim()||/[\\/:]/.test(folderName))throw new Error(t('请输入有效的结果文件夹名称。','Enter a valid result folder name.'));output=dir+'/'+folderName;}}else{const stem=filename(files[0]).replace(/\.[^.]+$/,'')||'document';output=await save({defaultPath:stem+'-'+(tool.id==='compress'?t('压缩','Compressed')+'-'+compressionLabel:tool.id)+'.'+tool.ext,filters:[{name:tool.ext.toUpperCase(),extensions:[tool.ext]}]});}if(output){await api.submit(tool.id,files,output,parameters());onsubmit();onclose();}}catch(e){localError=String(e)==='Output already exists. Choose a new name.'?t('目标已存在，请换一个文件名或文件夹名。','Output already exists. Choose a new name.'):String(e);}finally{busy=false;}}
 const labels:Record<string,[string,string]>={pages:['页面范围','Page range'],width:['页面宽度（pt）','Width (pt)'],height:['页面高度（pt）','Height (pt)'],left:['左边距（pt）','Left (pt)'],top:['上边距（pt）','Top (pt)'],right:['右边距（pt）','Right (pt)'],bottom:['下边距（pt）','Bottom (pt)'],chunk:['每个文件的页数','Pages per file'],dpi:['分辨率（DPI）','Resolution (DPI)'],size:['字号（pt）','Font size (pt)'],opacity:['不透明度','Opacity']};
</script>
<div class="modal-backdrop" use:motion={{kind:'backdrop'}} role="presentation">
 <div class="tool-dialog" in:surfaceTransition={{kind:'dialog'}} out:surfaceTransition={{kind:'dialog',exit:true}} role="dialog" aria-modal="true" aria-label={tool[lang==='zh'?'zh':'en']}>
  <header class="dialog-head"><div><span class="eyebrow">BPDF / {t('本地工具','LOCAL TOOL')}</span><h2>{tool[lang==='zh'?'zh':'en']}</h2><p>{tool[lang==='zh'?'desc':'descEn']}</p></div><button class="icon-button" title={t('关闭','Close')} onclick={onclose}><X size={20}/></button></header>
  <div class="dialog-body"><div class="tool-options">{#if tool.id!=='compress' && fields.length}<div class="field-heading"><button class="text-button" disabled={busy} onclick={savePreset}>{t('保存当前参数为常用','Save settings as default')}</button>{#if presetSaved}<button class="text-button" disabled={busy} onclick={forgetPreset}>{t('取消记忆','Forget default')}</button>{/if}</div><p class="hint">{t('仅记住处理参数，不保存密码、文件路径、页码或水印文字。','Remembers processing settings only, excluding passwords, paths, page ranges and watermark text.')}</p>{/if}
   <div class="field-heading"><span>{t('输入文件','Input files')} <small>{files.length||''}</small></span><button class="text-button" disabled={busy} onclick={choose}><Plus size={15}/>{t('选择文件','Add files')}</button></div>
   {#if files.length}<div class="input-files" use:motion={{key:files.join('\n'),kind:'item'}}>{#each files as file,i}<div class="input-file"><FileText size={17}/><span title={file===initial[0]&&sourceName?sourceName:file}>{filename(file)}</span>{#if files.length>1}<button class="icon-button tiny" disabled={i===0} title={t('上移','Move up')} onclick={()=>move(i,-1)}><ArrowUp size={13}/></button><button class="icon-button tiny" disabled={i===files.length-1} title={t('下移','Move down')} onclick={()=>move(i,1)}><ArrowDown size={13}/></button>{/if}<button class="icon-button tiny" title={t('移除','Remove')} onclick={()=>{files=files.filter((_,j)=>j!==i);preview=null;}}><X size={13}/></button></div>{/each}</div>{:else}<button class="empty-input" onclick={choose}><Plus size={23}/><span>{t('选择要处理的文件','Choose files to get started')}</span><small>{tool.input?.map(e=>e.toUpperCase()).join(' · ')}</small></button>{/if}
   {#if tool.id==='remove_watermark'}<button class="secondary" disabled={busy||!files.length} onclick={detectWatermarks}>{t('智能查找疑似水印','Find likely watermarks')}</button>{#if suggestions}<p class="hint">{t('已抽查','Sampled')} {suggestions.sampled} / {suggestions.total} {t('页。重复内容也可能是页眉或标志，请选择并核对预览。','pages. Repeated content may be a header or logo; select and review the preview.')}</p><div class="watermark-suggestions">{#each suggestions.candidates as c}<button class="secondary" onclick={()=>selectSuggestion(c)}><span>{c.kind==='text'?c.text:t('重复图片','Repeated image')}</span><small>{c.pages.length} / {suggestions.sampled} {t('页','pages')}</small></button>{:else}<p class="hint">{t('没有可靠候选，可使用下方精确文字或图片选取。','No reliable candidates. Use exact text or select an image below.')}</p>{/each}</div>{#each suggestions.warnings as warning}<p class="hint">{warning}</p>{/each}{/if}{#if options.watermarkRegion}<p class="hint">{t('仅移除同一位置的匹配内容，避免误删正文中的同名文字。','Matches are restricted to the selected position.')}</p><button class="text-button" onclick={()=>options.watermarkRegion=null}>{t('取消位置限制','Remove position restriction')}</button>{/if}<label>{t('水印类型','Watermark type')}<select bind:value={watermarkKind} onchange={()=>{options.watermarkImageHash='';options.watermarkText='';options.watermarkRegion=null;imageSelection=null;}}><option value="text">{t('独立文字','Independent text')}</option><option value="image">{t('独立图片','Independent image')}</option></select></label>{#if watermarkKind==='image'}<label>{t('选取图片所在页','Page containing the image')}<input type="number" min="1" step="1" bind:value={imagePage}/></label><button class="secondary" disabled={busy||!files.length} onclick={findImages}>{t('查找本页图片','Find images on this page')}</button>{#if imageSelection}<div class="watermark-picker"><img src={imageSelection.image} alt={t('点击框选图片','Select an outlined image')}/>{#each imageSelection.candidates as candidate}<button class:selected={options.watermarkImageHash===candidate.hash} style:left="{100*(candidate.rect[0]-imageSelection.bounds[0])/(imageSelection.bounds[2]-imageSelection.bounds[0])}%" style:top="{100*(candidate.rect[1]-imageSelection.bounds[1])/(imageSelection.bounds[3]-imageSelection.bounds[1])}%" style:width="{100*(candidate.rect[2]-candidate.rect[0])/(imageSelection.bounds[2]-imageSelection.bounds[0])}%" style:height="{100*(candidate.rect[3]-candidate.rect[1])/(imageSelection.bounds[3]-imageSelection.bounds[1])}%" title={t('选择图片','Select image')+' '+(candidate.id+1)} onclick={()=>{options.watermarkImageHash=candidate.hash;options.watermarkRegion=null;}}><span>{candidate.id+1}</span></button>{/each}</div>{#if !imageSelection.candidates.length}<p class="hint">{t('本页没有可识别的独立图片。','No independent images were found on this page.')}</p>{/if}{/if}{/if}{/if}
   <div class="option-grid">
    {#each fields as field}
     {#if field==='anchor'}<label class="wide">{t('插入到第几页之后','Insert after page')}<input inputmode="numeric" bind:value={options.pages} oninput={()=>preview=null}/></label>
     {:else if field==='pages'}<label class="wide">{t(...labels.pages)}<input bind:value={options.pages} placeholder={tool.id==='delete'?t('要删除的页码，如 2,4-6','Pages to delete, e.g. 2,4-6'):t('全部页面，或 1-5,8,12-10','All pages, or 1-5,8,12-10')} oninput={()=>preview=null}/></label>
     {#if ['extract','reorder'].includes(tool.id)&&files.length===1}
      <div class="wide page-presets">
       <button type="button" class="secondary" disabled={busy} onclick={()=>pagePreset('odd')}>{t('提取奇数页','Odd pages')}</button>
       <button type="button" class="secondary" disabled={busy} onclick={()=>pagePreset('even')}>{t('提取偶数页','Even pages')}</button>
       <button type="button" class="secondary" disabled={busy} onclick={()=>pagePreset('reverse')}>{t('倒序','Reverse')}</button>
       <button type="button" class="secondary" disabled={busy} onclick={()=>pagePreset('duplex')}>{t('双面扫描交错','Interleave scans')}</button>
       <small>{t('交错适用于先扫全部正面，再逆序扫背面的文件。','Interleave when fronts come first and backs are scanned in reverse.')}</small>
      </div>
     {/if}
     {:else if ['width','height','left','top','right','bottom','chunk','dpi','size','opacity'].includes(field)}<label>{t(...labels[field])}<input type="number" min={field==='opacity'?0.05:field==='chunk'?1:0} max={field==='opacity'?1:field==='dpi'?(tool.id==='ocr'?288:600):14400} step={field==='opacity'?0.05:1} bind:value={options[field]} oninput={()=>{preview=null;if(field==='watermarkText')options.watermarkRegion=null;}}/></label>
     {:else if field==='autoRotate'}<label class="wide"><span><input type="checkbox" bind:checked={options.autoRotate}/> {t('自动纠正扫描页方向','Auto-correct scanned page orientation')}</span><small>{t('无法可靠判断时保留原方向并提示。','Keeps the original direction and reports uncertain pages.')}</small></label>
     {:else if field==='angle'}<label class="wide">{t('旋转角度','Rotation')}<select bind:value={options.angle}><option value={90}>90° ↻</option><option value={180}>180°</option><option value={270}>90° ↺</option></select></label>
     {:else if field==='text'||(field==='watermarkText'&&watermarkKind==='text')}<label class="wide">{t(field==='text'?'水印文字':'精确匹配的独立水印文字',field==='text'?'Watermark text':'Exact independent watermark text')}<input bind:value={options[field]} oninput={()=>{preview=null;if(field==='watermarkText')options.watermarkRegion=null;}}/></label>
     {:else if field==='newPassword'}<label class="wide">{t('新打开密码','New opening password')}<input type="password" bind:value={options.newPassword} autocomplete="new-password"/></label>
     {:else if field==='quality'}<div class="wide">
      <div class="field-heading"><span>{t('输出大小','Output size')}</span>
       {#if presetSaved}<button type="button" class="text-button" disabled={busy} onclick={forgetPreset}>{t('取消记忆','Forget default')}</button>{:else}<button type="button" class="text-button" disabled={busy} onclick={savePreset}>{t('设为默认','Set as default')}</button>{/if}
      </div>
      <div class="sizes" role="group" aria-label={t('输出大小','Output size')}>
       {#each compressionPresets as level}<button type="button" aria-pressed={level.id===options.quality} disabled={busy && !inspecting} onclick={()=>{if(options.quality!==level.id){options.quality=level.id;presetSaved=false}}}>{t(level.zh,level.en)}</button>{/each}
      </div>
      <p class="hint" aria-live="polite">{t(compression.hint,compression.hintEn)}</p>
      <details><summary>{t('按大小压缩（可选）','Target size (optional)')}</summary>
       <div class="sizes">
        {#each [2,5,10] as mb}<button type="button" aria-pressed={targetMB===mb} onclick={()=>targetMB=mb}>{mb} MB</button>{/each}
        <button type="button" onclick={()=>targetMB=undefined}>{t('清除','Reset')}</button>
       </div>
       <label>{t('每份文件上限（MB）','Limit per file (MB)')}<input type="number" min="0.01" step="0.01" max="2048" bind:value={targetMB}/></label>
       {#if invalidTarget}<p class="error-message">0.01 – 2048 MB</p>{/if}
      </details>
      {#if targetMB}<p class="hint">{t('从无损尝试至当前档位，未达标会提示。预览展示当前档位的样张。','Tries lossless through the selected level. Reports misses. Preview shows this level only.')} · {targetMB} MB</p>{/if}
     </div>
     {:else if field==='language'}<label class="wide">{autoOCR?t('扫描页识别','Scanned pages'):t('识别语言','OCR languages')}<select bind:value={options.language}><option value="chi_sim+chi_tra+eng">{autoOCR?t('自动','Automatic'):t('简体中文 + 繁体中文 + 英文','Simplified + Traditional Chinese + English')}</option><option value="chi_sim+eng">{t('简体中文 + 英文','Simplified Chinese + English')}</option><option value="chi_tra+eng">{t('繁体中文 + 英文','Traditional Chinese + English')}</option><option value="eng">English</option></select></label>
     {:else if field==='colorMode'}<label class="wide">{t('颜色模式','Color mode')}<select bind:value={options.colorMode}><option value="gray">{t('灰度','Grayscale')}</option><option value="mono">{t('纯黑白','Monochrome')}</option></select></label>{/if}
    {/each}
   </div>
   <button class="text-button password-toggle" onclick={()=>showPassword=!showPassword}><LockKeyhole size={14}/>{t('原文档有密码？','Is the source password protected?')}</button>
   {#if showPassword}<label>{t('原文档打开密码','Source opening password')}<input type="password" bind:value={options.password} autocomplete="off"/></label>{/if}
   {#if folderOutput}<label>{t('结果文件夹名称','Result folder name')}<input bind:value={folderName}/></label>{/if}
   {#if autoOCR}<p class="hint">{t('无文字的页面会自动在本机识别。请核对识别结果和复杂排版。','Pages without text are recognized automatically on this device. Check OCR and complex layouts.')}</p>{/if}
   {#if tool.id==='remove_watermark'}<p class="hint">{t('移除精确匹配的文字或所选相同图片。请核对页码和预览范围；扫描图内的水印不能无损移除。','Removes exact text or identical selected images. Review page range and preview; watermarks baked into scans cannot be removed losslessly.')}</p>{/if}
   {#if tool.id==='page_numbers'}<p class="hint">{t('从 1 开始，居中添加可打印的页码批注。请确认页脚留有空白。','Adds printable page labels from 1. Leave space at the bottom of each page.')}</p>{/if}
   {#if tool.id==='clear_reviews'}<p class="hint">{t('只清除独立便签和高亮。已压平的标记不会改变，不能用作隐私脱敏。','Only sticky notes and highlights are removed. Flattened marks remain. This is not redaction.')}</p>{/if}
   {#if tool.id==='compress' && options.quality!=='lossless'}<p class="hint">{t('有损压缩可能改变表单和批注。','Lossy compression can affect forms and annotations.')}</p>{/if}
   {#if tool.id==='caj_pdf'}<p class="hint">{t('支持标准 CAJ 的 PDF 数据恢复及单页 JPEG 型 HN。其他编码会明确报错。','Supports standard CAJ PDF recovery and single-JPEG-page HN. Other encodings are rejected explicitly.')}</p>{/if}
   {#if inputHint}<p class="hint">{inputHint}</p>{:else if needsPreview&&files.length&&!inspecting&&!previewError}<p class="hint">{t('请先生成预览，确认移除范围。','Preview and confirm the removal scope first.')}</p>{/if}{#if localError}<p class="error-message">{localError}</p>{/if}
  </div><div class="preview-panel"><div class="field-heading"><span>{t('预览','Preview')}</span>{#if inspecting}<button class="text-button" onclick={cancelInspection}><X size={15}/>{t('取消预览','Cancel preview')}</button>{:else}<button class="text-button" disabled={!files.length||busy||!!inputHint} onclick={inspect}><Eye size={15}/>{t('生成预览','Preview')}</button>{/if}</div>{#if preview?.image}
    {#if preview.original}<button class="text-button" onclick={()=>{original=false;compare=true}}>{t('放大对比原件','Compare zoomed sample')}</button>{/if}
    <img use:motion={{key:preview.image,kind:'item'}} src={preview.image} alt={t('处理预览','Processing preview')}/>{#if preview.remaining}<p>{t('删除后保留','Remaining pages')} {preview.remaining[0]}{t(' 页','')} · {t('首张保留页为原第','First retained source page')} {preview.remaining[1]}{t(' 页','')}</p>{:else}<p>{preview.message.startsWith('First selected')?t('处理后预览 · 首个选中页','Processed preview · first selected page'):t('原文件预览','Source preview')}</p>{/if}{#if tool.id==='merge'}<p>{files.length} {t('个文件，合并后共','files →')} {preview.pages} {t('页','pages')}</p>
   {:else if tool.id==='blank_page'}<p>{t(`在第 ${options.pages} 页后插入空白页，共 ${preview.pages+1} 页`,`Blank sheet after page ${options.pages} · ${preview.pages+1} pages total`)}</p>
   {:else if tool.id==='clear_reviews'}<p>{t(`将从 ${preview.affected} 页中清除 ${preview.instances} 处标记`,`Remove ${preview.instances} marks on ${preview.affected} pages`)}</p>
   {:else if tool.id==='split'}<p>{preview.pages} {t('页，拆分为','pages →')} {Math.ceil(preview.pages/options.chunk)} {t('个文件','files')}</p>
   {:else if ['reorder','extract','to_images'].includes(tool.id)}<p>{t('原文档','Source')} {preview.pages} {t('页，输出','pages →')} {preview.selected} {tool.id==='to_images'?t('张图片','images'):t('页','pages')}</p>
   {:else}<p>{t('选定','Selected')} {preview.selected} / {preview.pages} {t('页','pages')}</p>{/if}{#if preview.sampleSizes}<p>{t('仅预览页','Sample page only')} · {(preview.sampleSizes[0]/1000).toFixed(1)} KB → {(preview.sampleSizes[1]/1000).toFixed(1)} KB
    {#if preview.sampleSizes[0] > preview.sampleSizes[1]}<strong class="saving">{t('减少 ','Saved ')}{((1-preview.sampleSizes[1]/preview.sampleSizes[0])*100).toFixed(1)}%</strong>{:else}<strong class="saving">{t('未缩小','No reduction')}</strong>{/if}</p>{/if}{#if preview.affected}<p>{t('影响','Affects')} {preview.affected} {t('页，共','pages,')} {preview.instances} {t('处匹配','matches')}</p>{/if}{:else}<div class="preview-empty"><FileText size={44} strokeWidth={1}/><p>{inspecting?t('正在生成预览…','Generating preview…'):preview?t('已检查输入格式，转换后可查看结果。','Input format checked. Review the result after conversion.'):t('先选文件，再查看预览','Choose files, then preview')}</p><small>{t('原文件始终保留','Your originals stay intact')}</small></div>{/if}{#if previewError}<p class="error-message">{previewError}</p>{/if}</div></div>
  <footer class="dialog-footer"><span><LockKeyhole size={13}/>{t('全部在这台电脑上完成','Processed entirely on this computer')}</span><button class="primary" disabled={cannotStart} onclick={execute}>{#if busy}<LoaderCircle size={16} class="spin"/>{:else}<FolderOpen size={16}/>{/if}{tool.id==='compress'?t('压缩并另存','Compress & save as'):t('选择保存位置并开始','Choose destination & start')}<ArrowRight size={16}/></button></footer>
 </div>
</div>

<style>.watermark-suggestions{display:grid;gap:6px;max-height:190px;overflow:auto}.watermark-suggestions button{display:flex;justify-content:space-between;gap:12px;text-align:left}.watermark-suggestions span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.watermark-suggestions small{white-space:nowrap}.watermark-picker{position:relative;width:100%;border:1px solid var(--line)}.watermark-picker>img{display:block;width:100%}.watermark-picker>button{position:absolute;border:2px solid var(--blue);background:#5279d612}.watermark-picker>button.selected{background:#5279d64a;outline:2px solid var(--blue)}.watermark-picker>button>span{position:absolute;left:0;top:0;background:var(--blue);color:white;padding:2px 4px;font-size:10px}
.sizes { display:grid;grid-template-columns:repeat(5,1fr);gap:3px;padding:3px;border-radius:10px;background:color-mix(in srgb,currentColor 7%,transparent);margin-top:6px }
.sizes button { padding:8px 2px;font-size:12px;border-radius:7px;min-height:36px;justify-content:center }
.sizes button[aria-pressed=true] { color:white;background:#3466d8;font-weight:600 }
.sizes + .hint { margin-top: 8px; }
.saving {display:block;font-variant-numeric:tabular-nums;margin-top:4px}
.page-presets{display:flex;flex-wrap:wrap;gap:6px}.page-presets small{width:100%;color:var(--muted)}
.compare{width:min(94vw,920px);border:1px solid var(--line);background:var(--surface);color:var(--text);border-radius:16px}
.compare::backdrop{background:#10152099}
.compare header{display:flex;align-items:center;gap:12px;margin-bottom:10px}
.compare div{height:72vh;overflow:auto}.compare img{max-width:none}
.compare button[aria-pressed=true]{color:var(--blue);background:var(--blue-soft)}
</style>


{#if compare && preview?.original && preview.image}
 <dialog class="compare" use:modal onclose={()=>compare=false} aria-label={t('画质对比','Quality comparison')}>
  <header>{#each [true,false] as before}<button class="secondary" aria-pressed={original===before} onclick={()=>original=before}>{before?t('原件','Before'):t('压缩样张','Sample')}</button>{/each}
   <input type="range" min="1" max="5" step=".25" bind:value={zoom} aria-label={t('缩放','Zoom')}/><button class="text-button" onclick={()=>compare=false}>{t('关闭','Close')}</button></header>
  <div><img src={original?preview.original:preview.image} style:width={zoom*100+'%'} alt={t('同位置画质对比','Aligned comparison')}/></div>
 </dialog>
{/if}
