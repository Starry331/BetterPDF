import {spawnSync} from 'node:child_process';
import {copyFileSync,mkdirSync,writeFileSync,readFileSync,existsSync,readdirSync,statSync,openSync,closeSync,writeSync} from 'node:fs';
import {resolve,join} from 'node:path';import assert from 'node:assert/strict';import {createHash} from 'node:crypto';
const root=resolve(import.meta.dirname,'..'),run=join(root,'work','integration-'+Date.now());mkdirSync(run,{recursive:true});
const cli=process.env.BPDF_TEST_CLI||join(root,'src-tauri/target/debug/bpdf-cli'+(process.platform==='win32'?'.exe':'')),mutool=join(process.env.BPDF_RESOURCES||join(root,'src-tauri/resources'),'runtime/bin/mutool'+(process.platform==='win32'?'.exe':''));let seq=0;const results=[];
function request(req){const f=join(run,'request-'+seq+++'.json');writeFileSync(f,JSON.stringify(req));const start=performance.now();const p=spawnSync(cli,[f],{encoding:'utf8',timeout:180000,cwd:root});let parsed;try{parsed=JSON.parse(p.stdout.trim());}catch{throw Error(p.stderr||p.error||p.stdout)}if(!parsed.ok)throw Error(parsed.error);return {data:parsed.result,ms:performance.now()-start};}
const successfulJobs=new Map();
function job(tool,inputs,options={},suffix='pdf'){const output=join(run,tool+'-'+seq+(suffix?'.'+suffix:''));const result=request({mode:'job',tool,inputs,output,options});if(!successfulJobs.has(tool))successfulJobs.set(tool,{tool,inputs,options,output});return {...result,output};}
function info(path,password=''){return request({action:'info',input:path,password}).data;}
function page(path,p=0){return request({action:'page',input:path,page:p}).data;}
function test(name,fn){if(process.env.BPDF_TEST_FILTER&&!name.includes(process.env.BPDF_TEST_FILTER))return;const start=performance.now();try{fn();results.push({name,ok:true,ms:Math.round(performance.now()-start)});console.log('PASS',name);}catch(e){results.push({name,ok:false,error:String(e)});console.log('FAIL',name,String(e));}}
const sample=join(run,'sample.pdf');assert.equal(spawnSync(mutool,['run',join(root,'tests/fixtures.js'),sample]).status,0);const originalHash=createHash('sha256').update(readFileSync(sample)).digest('hex');
const simple=join(run,'simple.pdf');request({action:'fixture',output:simple,pages:3});
let png=join(run,'sample.png');request({action:'render',input:sample,page:0,scale:1,output:png});let docx,pptx,xlsx,epub,protectedFile,watermarked;
test('native rendering and text extraction',()=>{assert(statSync(png).size>1000);assert(page(sample).lines.some(l=>l.text.includes('Original editable sentence')));});
test('ordinary reading omits glyph coordinates but preserves editable lines and widgets',()=>{
 const full=page(sample),light=request({action:'page',input:sample,page:0,includeChars:false}).data;
 assert(full.lines.some(l=>l.chars?.length));assert(light.lines.every(l=>!('chars' in l)));
 assert.deepEqual(light.lines,full.lines.map(({chars,...line})=>line));assert.deepEqual(light.widgets,full.widgets);assert.deepEqual(light.images,full.images);
 const detailed=Buffer.byteLength(JSON.stringify(full)),ordinary=Buffer.byteLength(JSON.stringify(light));assert(ordinary<detailed*.6);writeFileSync(join(run,'reading-payload.json'),JSON.stringify({detailed,ordinary,reduction:1-ordinary/detailed},null,2));
});
test('merge',()=>assert.equal(info(job('merge',[sample,simple]).output).pages,6));
test('merge preserves annotations and independent fields with the same original name',()=>{
 const fill=(input,name,value)=>{
  const output=join(run,name+'.pdf');
  request({action:'edit',input,output,edit:{kind:'widget',page:0,widget:0,value}});
  return output;
 };
 const filled=fill(sample,'second-form','Bob'),marked=join(run,'annotated-form.pdf');
 const quads=page(filled).lines.find(l=>l.text.includes('Original editable')).chars.slice(0,8).map(c=>c.quad);
 request({action:'edit',input:filled,output:marked,edit:{kind:'highlight',page:0,quads}});
 const merged=job('merge',[sample,marked]).output;
 const [a,b]=[0,3].map(index=>page(merged,index).widgets[0]);
 assert.equal(a.value,'Alice');assert.equal(b.value,'Bob');assert.notEqual(a.name,b.name);
 const render=(input,index,name)=>{
  const output=join(run,name+'.png');
  request({action:'render',input,page:index,scale:1,output});
  return readFileSync(output);
 };
 const expected=render(marked,0,'before-merge');
 assert.notDeepEqual(expected,render(filled,0,'no-highlight'));
 assert.deepEqual(render(merged,3,'after-merge'),expected);
 const edited=fill(merged,'edited-merge','Charlie');
 assert.equal(page(edited).widgets[0].value,'Charlie');
 assert.equal(page(edited,3).widgets[0].value,'Bob');
 assert.deepEqual(render(edited,3,'after-edit'),expected);
});
test('merge checks passwords on later inputs before publishing',()=>{
 const password='merge-pass',encrypted=job('protect',[sample],{newPassword:password}).output;
 const output=join(run,'failed-merge.pdf');
 assert.throws(()=>request({mode:'job',tool:'merge',inputs:[simple,encrypted],options:{password:'wrong'},output}),/password/i);
 assert(!existsSync(output));
 const merged=job('merge',[simple,encrypted],{password}).output;
 assert.equal(info(merged).pages,6);assert.equal(page(merged,3).widgets[0].value,'Alice');
});
test('merge preview counts all files and rejects unreadable later inputs',()=>{
 const cache=join(run,'merge-preview');mkdirSync(cache);
 const preview=inputs=>request({mode:'preview',tool:'merge',inputs,options:{},cache}).data;
 assert.equal(preview([sample,simple]).pages,6);
 const broken=join(run,'broken-second.pdf');writeFileSync(broken,'not a valid PDF');
 assert.throws(()=>preview([sample,broken]));
 assert.equal(readdirSync(cache).length,1);
});
test('split',()=>{const r=job('split',[sample],{chunk:2},'');assert.equal(readdirSync(r.output).length,2);});
test('rotate',()=>{const r=job('rotate',[sample],{pages:'2',angle:90});assert.equal(info(r.output).bounds[1][2],842);});
test('delete',()=>assert.equal(info(job('delete',[sample],{pages:'2'}).output).pages,2));
for(const [mode,order] of Object.entries({odd:[1,3],even:[2],duplex:[1,3,2],reverse:[3,2,1]})){
 for(const tool of ['extract','reorder'])test('scan preset '+tool+' '+mode,()=>{
  const output=job(tool,[sample],{pages:order.join(',')}).output;
  assert.equal(info(output).pages,order.length);
  order.forEach((n,i)=>assert.ok(page(output,i).lines.some(line=>line.text==='Page '+n)));
 });
}
test('extract and descending ranges',()=>assert.equal(info(job('extract',[sample],{pages:'3-1'}).output).pages,3));
test('reorder with duplicates',()=>assert.equal(info(job('reorder',[sample],{pages:'3,1,1,2'}).output).pages,4));
for(const tool of ['reorder','extract'])test(tool+' creates independent copies of repeated form pages',()=>{
 const {output}=job(tool,[sample],{pages:'3-1,1'});
 const edited=join(run,tool+'-edited.pdf');
 request({action:'edit',input:output,output:edited,edit:{kind:'widget',page:2,widget:0,value:'Charlie'}});
 const pages=[0,1,2,3].map(i=>page(edited,i));
 assert.deepEqual(pages.map(p=>p.lines.find(l=>l.text.startsWith('Page ')).text),['Page 3','Page 2','Page 1','Page 1']);
 assert.equal(pages[2].widgets[0].value,'Charlie');
 assert.equal(pages[3].widgets[0].value,'Alice');
});
test('resize',()=>assert.equal(info(job('resize',[simple],{width:420,height:595}).output).bounds[0][2],420));
test('crop',()=>assert.equal(info(job('crop',[sample],{left:10,right:10,top:20,bottom:20}).output).bounds[0][2],575));
let conversions;
function conversionSamples(){
 if(!conversions){
  const chart=join(run,'chart.png');
  request({action:'render',input:sample,page:0,scale:2.5,output:chart});
  const generated=spawnSync(mutool,['run',join(root,'tests/conversion-fixtures.js'),run,chart],{encoding:'utf8'});
  assert.equal(generated.status,0,generated.stderr);
  conversions=Object.fromEntries(['mixed','scanned','photo'].map(k=>[k,join(run,k+'.pdf')]));
  assert.equal(page(conversions.scanned).lines.length,0);
 }
 return conversions;
}
for(const kind of ['docx','pptx','xlsx','md','txt','epub'])for(const example of ['scanned','mixed','photo']){
 test('conversion matrix '+example+' to '+kind,()=>{
  const source=conversionSamples()[example];
  const before=createHash('sha256').update(readFileSync(source)).digest('hex');
  if(example==='photo'&&['xlsx','txt'].includes(kind)){
   assert.throws(()=>job('to_'+kind,[source],{},kind),/未找到文字/);
  }else{
   const r=job('to_'+kind,[source],{},kind);
   assert(r.data.warnings.some(w=>w.includes('识别')));
   const inspected=spawnSync(process.env.BPDF_TEST_PYTHON||(process.platform==='win32'?'python':'python3'),[join(root,'tests/check-conversion.py'),r.output,example],{encoding:'utf8'});
   assert.equal(inspected.status,0,inspected.stderr);
   if(example==='mixed' && kind==='docx'){
    const back=job('word_pdf',[r.output]).output;
    assert.equal(info(back).pages,3);
    const first=page(back);
    assert(first.lines.some(l=>l.text.includes('Chapter One')));
    assert(first.images.some(i=>i.rect.every((v,k)=>Math.abs(v-[68,140,228,240][k])<3)));
    assert(page(back,1).lines.some(l=>l.text.includes('Notebook')));
    assert.equal(page(back,2).images.length,1);
   }
  }
  assert.equal(createHash('sha256').update(readFileSync(source)).digest('hex'),before);
 });
}
test('conversion matrix five output sizes open and never enlarge the source',()=>{
 const source=conversionSamples().scanned;
 const sizes={};
 for(const quality of ['lossless','standard','balanced','compact','screen']){
  console.log('Checking compression preset',quality);
  const {output}=job('compress',[source],{quality});
  assert.equal(info(output).pages,1);
  sizes[quality]=statSync(output).size;
  assert(sizes[quality]<=statSync(source).size,quality);
 }
 assert(sizes.screen < sizes.standard);
 writeFileSync(join(run,'five-sizes.json'),JSON.stringify(sizes));
});
test('conversion matrix rejects invalid model before recognition',()=>{
 assert.throws(()=>job('to_txt',[conversionSamples().scanned],{language:'unknown'},'txt'),/Unsupported OCR language/);
});
test('conversion matrix cancellation leaves no partial Word file',()=>{
 const target=join(run,'cancel-scan.docx');
 assert.throws(()=>request({mode:'job',tool:'to_docx',inputs:[conversionSamples().mixed],output:target,options:{},cancelAfterMs:20}),/cancel/i);
 assert.equal(existsSync(target),false);
});
test('PDF to DOCX',()=>{docx=job('to_docx',[sample],{},'docx').output;assert(statSync(docx).size>1000);});
test('PDF to PPTX',()=>{pptx=job('to_pptx',[sample],{},'pptx').output;assert(statSync(pptx).size>1000);});
test('PDF to XLSX',()=>{xlsx=job('to_xlsx',[sample],{},'xlsx').output;assert(statSync(xlsx).size>1000);});
test('PDF to images',()=>{const r=job('to_images',[sample],{pages:'2-3',dpi:72},'');assert.equal(readdirSync(r.output).length,2);});
test('image export preserves requested order and duplicates without changing ordinary names',()=>{
 const images=pages=>{const {output}=job('to_images',[sample],{pages,dpi:72},'');return readdirSync(output).sort().map(name=>[name,readFileSync(join(output,name))]);};
 const original=images('1,3');assert.deepEqual(original.map(x=>x[0]),['page-00001.png','page-00003.png']);
 const result=images('3,1,1');assert.equal(result.length,3);
 for(const [index,source] of [1,0,0].entries())assert(result[index][1].equals(original[source][1]));
});
test('overlapping ranges modify each page only once',()=>{
 const rotated=job('rotate',[sample],{pages:'1-2, 2',angle:90});
 assert.deepEqual(info(rotated.output).bounds.map(b=>b[2]),[842,842,595]);
 const cropped=job('crop',[sample],{pages:'1,1',left:10,right:10});
 assert.equal(info(cropped.output).bounds[0][2],575);
});
test('delete preview shows first retained page and rejects empty results',()=>{
 const cache=join(run,'delete-preview');mkdirSync(cache);
 const preview=pages=>request({mode:'preview',tool:'delete',inputs:[sample],options:{pages},cache}).data;
 for(const pages of ['','1-3','3-1,1']){assert.throws(()=>preview(pages));assert.throws(()=>job('delete',[sample],{pages}));}
 const result=preview('1,1,3');assert.equal(result.selected,2);assert.deepEqual(result.remaining,[1,2]);
 const expected=join(run,'retained.png');request({action:'render',input:sample,page:1,scale:0.65,output:expected});
 assert(readFileSync(expected).equals(readFileSync(result.image)));
 assert.equal(info(job('delete',[sample],{pages:'1,1,3'}).output).pages,1);
});
test('invalid inputs are rejected before preview and processing',()=>{
 for(const [tool,options] of [['merge',{}],['protect',{}],['protect',{newPassword:'a,b'}],['rotate',{pages:'+1'}],['extract',{pages:'1 2'}]]){
  assert.throws(()=>request({mode:'preview',tool,inputs:[sample],options,cache:run}));
  assert.throws(()=>job(tool,[sample],options));
 }
});
test('PDF/A-2b generation',()=>assert.equal(info(job('to_pdfa',[sample]).output).pages,3));
test('PDF to TXT',()=>assert(readFileSync(job('to_txt',[sample],{},'txt').output,'utf8').includes('Notebook')));
test('PDF to Markdown',()=>assert(readFileSync(job('to_md',[sample],{},'md').output,'utf8').includes('Notebook')));
test('PDF to EPUB',()=>{epub=job('to_epub',[sample],{},'epub').output;assert(statSync(epub).size>1000);});
test('Word to PDF roundtrip',()=>{assert(docx);const r=job('word_pdf',[docx]);assert.equal(info(r.output).pages,3);
 const actual=page(r.output).lines;
 assert(actual.some(l=>l.text.includes('Alice')),'visible form text');
 for(const text of ['Original editable sentence','Notebook','Quantity','Price','Page 1']){
  const line=actual.find(l=>l.text.includes(text)), original=page(sample).lines.find(l=>l.text.includes(text));
  assert(line && original,text);
  assert(Math.abs(line.rect[0]-original.rect[0])<4 && Math.abs(line.rect[1]-original.rect[1])<5,text);
 }
});
test('PowerPoint to PDF roundtrip',()=>{assert(pptx);const r=job('ppt_pdf',[pptx]);assert.equal(info(r.output).pages,3);assert(page(r.output).lines.some(l=>l.text.includes('Notebook')));});
test('Excel to PDF roundtrip',()=>{assert(xlsx);const r=job('excel_pdf',[xlsx]);assert(info(r.output).pages>=1);});
for(const [tool,ext,source] of [['word_pdf','docx',docx],['ppt_pdf','pptx',pptx],['excel_pdf','xlsx',xlsx],['file_pdf','docx',docx],['file_images','pptx',pptx]]){
 test(tool+' handles Chinese filenames with multiple dots',()=>{
  assert(source);const named=join(run,tool+' 文档.第2版.2026.'+ext);copyFileSync(source,named);
  if(tool==='file_images')assert.equal(readdirSync(job(tool,[named],{dpi:72},'').output).length,3);
  else assert(info(job(tool,[named]).output).pages>=1);
  assert(readFileSync(source).equals(readFileSync(named)));
 });
}
// Tiny generated RGBA WebP and two-frame TIFF, with different page orientations.
test('WebP and every TIFF page survive all image tools and mixed ordering',()=>{
 const webp=join(run,'透明.v2.WEBP'),tiff=join(run,'扫描.tiff');
 writeFileSync(webp,Buffer.from('UklGRh4AAABXRUJQVlA4TBEAAAAvL8AFEAdQsrJUpoCBiOh/AAA=','base64'));
 writeFileSync(tiff,Buffer.from('SUkqACYAAACAP8AACBQSBwWEQeFQaGQmGwuHRGIROHxWJQyAgAAKAAABAwABAAAACAAAAAEBAwABAAAABAAAAAIBAwADAAAApAAAAAMBAwABAAAABQAAAAYBAwABAAAAAgAAABEBBAABAAAACAAAABUBAwABAAAAAwAAABYBAwABAAAABAAAABcBBAABAAAAHQAAABwBAwABAAAAAQAAANYAAAAIAAgACAAAAAAAAABJSSoAJgAAAIAAAA/4FBIHBYRB4VBoZCYbC4dEYhE4fFYlDICAAAoAAAEDAAEAAAAEAAAAAQEDAAEAAAAIAAAAAgEDAAMAAABUAQAAAwEDAAEAAAAFAAAABgEDAAEAAAACAAAAEQEEAAEAAAC4AAAAFQEDAAEAAAADAAAAFgEDAAEAAAAIAAAAFwEEAAEAAAAdAAAAHAEDAAEAAAABAAAAAAAAAAgACAAIAAAAAAAAAA==','base64'));
 for(const [file,count] of [[webp,1],[tiff,2]]){
  for(const tool of ['images_pdf','file_pdf'])assert.equal(info(job(tool,[file]).output).pages,count);
  assert.equal(readdirSync(job('file_images',[file],{dpi:72},'').output).length,count);
 }
 const {output}=job('images_pdf',[webp,tiff,png]);
 const bounds=info(output).bounds;
 assert.equal(bounds.length,4);assert.equal(bounds[0][2],48);
 assert(bounds[1][2]>bounds[1][3]&&bounds[2][2]<bounds[2][3]);
 const rect=page(output,3).images[0].rect;
 const edited=join(run,'webp-replacement.pdf');
 request({action:'edit',input:output,output:edited,edit:{kind:'image',page:3,rect,path:webp,targetRect:[10,10,106,58]}});
 assert.deepEqual(page(edited,3).images[0].rect,[10,10,106,58]);
 const broken=join(run,'bad.webp');writeFileSync(broken,'invalid');
 assert.throws(()=>job('images_pdf',[webp,broken]),/WebP/);
});
test('images to PDF',()=>assert.equal(info(job('images_pdf',[png,png]).output).pages,2));
test('EPUB to PDF',()=>{assert(epub);assert(info(job('epub_pdf',[epub]).output).pages>=1);});
test('CAJ recovery',()=>{const pdf=readFileSync(simple);const header=Buffer.alloc(512);header.write('CAJ');header.writeUInt32LE(3,0x10);header.writeUInt32LE(0x20,0x14);header.writeUInt32LE(512,0x20);const caj=join(run,'test.caj');writeFileSync(caj,Buffer.concat([header,pdf]));assert.equal(info(job('caj_pdf',[caj]).output).pages,3);});
test('HN seek-based multi-page variants and large sparse input',()=>{
 const jpeg=join(run,'hn-stream-page.jpg'),script=join(run,'hn-stream-fixture.js');writeFileSync(script,`new Image(${JSON.stringify(png)}).toPixmap().saveAsJPEG(${JSON.stringify(jpeg)},90);`);assert.equal(spawnSync(mutool,['run',script]).status,0);const image=readFileSync(jpeg);
 for(const variant of ['c8','legacy','toc']){
  const header=Buffer.alloc(1024),table=variant==='c8'?0x50:variant==='legacy'?0xd8:0x15c;
  if(variant==='c8'){header[0]=0xc8;header.writeUInt32LE(2,8);}else{header.write('HN');header.writeUInt32LE(2,0x90);if(variant==='legacy')header[4]=0xc8;}
  const start=variant==='c8'?129*1024*1024:1024;
  for(let i=0;i<2;i++){header.writeUInt32LE(start+i*(12+image.length),table+i*20);header.writeUInt16LE(1,table+i*20+8);}
  const input=join(run,`hn-stream-${variant}.caj`),fd=openSync(input,'w');try{writeSync(fd,header,0,header.length,0);for(let i=0;i<2;i++){const at=start+i*(12+image.length),h=Buffer.alloc(12);h.writeUInt32LE(1,0);h.writeUInt32LE(at+12,4);h.writeUInt32LE(image.length,8);writeSync(fd,h,0,12,at);writeSync(fd,image,0,image.length,at+12);}}finally{closeSync(fd);}
  const output=job('caj_pdf',[input]).output;assert.equal(info(output).pages,2);assert.equal(page(output,0).images.length,1);assert.equal(page(output,1).images.length,1);assert.deepEqual(page(output,0).images.map(x=>x.rect),page(output,1).images.map(x=>x.rect));
  // A late malformed page must reject the whole conversion, not publish its first page.
  const patch=Buffer.alloc(4);patch.writeUInt32LE(3);const edit=openSync(input,'r+');try{writeSync(edit,patch,0,4,start+12+image.length);}finally{closeSync(edit);}
  const rejected=join(run,`hn-rejected-${variant}.pdf`);assert.throws(()=>request({mode:'job',tool:'caj_pdf',inputs:[input],output:rejected,options:{}}),/encoding is not supported/);assert(!existsSync(rejected));
 }
});
test('HN single JPEG page and malformed image rejection',()=>{const jpeg=join(run,'hn-page.jpg'),script=join(run,'hn-fixture.js');writeFileSync(script,`new Image(${JSON.stringify(png)}).toPixmap().saveAsJPEG(${JSON.stringify(jpeg)},90);`);assert.equal(spawnSync(mutool,['run',script]).status,0);const image=readFileSync(jpeg),bytes=Buffer.alloc(0x70+image.length);bytes[0]=0xc8;bytes.writeUInt32LE(1,8);bytes.writeUInt32LE(0x64,0x50);bytes.writeUInt16LE(1,0x58);bytes.writeUInt32LE(1,0x64);bytes.writeUInt32LE(0x70,0x68);bytes.writeUInt32LE(image.length,0x6c);image.copy(bytes,0x70);const input=join(run,'single-page.caj');writeFileSync(input,bytes);const output=job('caj_pdf',[input]).output;assert.equal(info(output).pages,1);assert.equal(page(output).images.length,1);const truncated=join(run,'truncated-hn.caj');writeFileSync(truncated,bytes.subarray(0,bytes.length-20));assert.throws(()=>job('caj_pdf',[truncated]),/Truncated HN image/);const multiple=join(run,'unsupported-hn.caj');bytes.writeUInt16LE(2,0x58);writeFileSync(multiple,bytes);assert.throws(()=>job('caj_pdf',[multiple]),/multiple image fragments/);});
test('HN inverted JPEG orientation preserves pixels without recompression',()=>{
 const ppm=join(run,'hn-colors.ppm'),jpeg=join(run,'hn-colors.jpg'),script=join(run,'hn-colors.js');
 const pixels=Buffer.alloc(16*20*3);for(let y=0;y<20;y++)for(let x=0;x<16;x++)pixels[(y*16+x)*3+(y<10?0:2)]=255;
 writeFileSync(ppm,Buffer.concat([Buffer.from('P6\n16 20\n255\n'),pixels]));
 writeFileSync(script,`new Image(${JSON.stringify(ppm)}).toPixmap().saveAsJPEG(${JSON.stringify(jpeg)},100);`);
 assert.equal(spawnSync(mutool,['run',script]).status,0);
 const image=readFileSync(jpeg),rendered=[];
 for(const kind of [1,2]){
  const bytes=Buffer.alloc(0x70+image.length);bytes[0]=0xc8;bytes.writeUInt32LE(1,8);bytes.writeUInt32LE(0x64,0x50);bytes.writeUInt16LE(1,0x58);bytes.writeUInt32LE(kind,0x64);bytes.writeUInt32LE(0x70,0x68);bytes.writeUInt32LE(image.length,0x6c);image.copy(bytes,0x70);
  const input=join(run,`hn-orientation-${kind}.caj`);writeFileSync(input,bytes);const output=job('caj_pdf',[input]).output;
  const render=join(run,`hn-orientation-${kind}.ppm`);const draw=spawnSync(mutool,['draw','-q','-r','72','-c','rgb','-F','ppm','-o',render,output]);assert.equal(draw.status,0,String(draw.stderr));
  assert.deepEqual(info(output).bounds[0],[0,0,16,20]);rendered.push(readFileSync(render).subarray(-pixels.length));
 }
 assert(rendered[0][0]>240 && rendered[0][2]<15);assert(rendered[1][0]<15 && rendered[1][2]>240);
 for(let y=0;y<20;y++)assert.deepEqual(rendered[0].subarray(y*48,(y+1)*48),rendered[1].subarray((19-y)*48,(20-y)*48));
});
test('generic file to PDF',()=>{const file=join(run,'hello.txt');writeFileSync(file,'Hello BPDF\nLocal text document.');assert(info(job('file_pdf',[file]).output).pages>=1);});
test('HTML local image resources survive conversion without running scripts',()=>{const input=join(run,'local.html');writeFileSync(input,'<html><body><h1>Local resources</h1><img src="sample.png" width="120" height="160"/><script>document.write("SCRIPT_EXECUTED")</script></body></html>');const output=job('file_pdf',[input]).output;assert(page(output).images.length>0);assert(page(output).lines.some(l=>l.text.includes('Local resources')));assert(!page(output).lines.some(l=>l.text.includes('SCRIPT_EXECUTED')));});
test('balanced compression shrinks an image-heavy PDF and keeps preview and cancellation transactional',()=>{
 const large=job('rasterize',[sample],{dpi:288}).output;
 const digest=()=>createHash('sha256').update(readFileSync(large)).digest('hex');
 const initial=digest(),cache=join(run,'compression-preview');mkdirSync(cache);
 const preview=request({mode:'preview',tool:'compress',inputs:[large],options:{quality:'balanced'},cache}).data;
 assert.equal(preview.sampleSizes.length,2);assert(preview.sampleSizes[0]>preview.sampleSizes[1]);assert.match(preview.message,/after processing/);assert(statSync(preview.image).size>1000);
 assert(statSync(preview.original).size>1000);
 assert.deepEqual(readdirSync(cache).sort(),[preview.original,preview.image].map(file=>file.split(/[\\/]/).pop()).sort());
 const output=join(cache,'cancelled.pdf');
 const start=performance.now();
 assert.throws(()=>request({mode:'job',tool:'compress',inputs:[large],output,options:{},cancelAfterMs:40}),/CANCELLED/);
 const elapsed=performance.now()-start;
 console.log(`Compression cancellation including CLI startup: ${elapsed.toFixed(1)} ms`);
 assert(elapsed<2000,`Compression cancellation took ${elapsed.toFixed(1)} ms`);assert(!existsSync(output));assert.equal(readdirSync(cache).length,2);
 assert.throws(()=>job('compress',[large],{quality:'bad'}),/Invalid compression preset/);
 const result=job('compress',[large],{quality:'balanced'});
 assert.equal(info(result.output).pages,3);
 const before=statSync(large).size,after=statSync(result.output).size;
 assert(after<before,`Expected balanced preset to shrink a raster PDF: ${before} -> ${after}`);
 const fit=job('compress',[large],{quality:'screen',targetBytes:before});
 assert.equal(statSync(fit.output).size,before);
 const miss=job('compress',[large],{quality:'balanced',targetBytes:1});
 assert.equal(info(miss.output).pages,3);
 // Ghostscript writes per-run timestamps, stream lengths and identifiers.
 // Compare actual rendered content, then verify the exact byte count from
 // this transaction instead of assuming identical metadata across processes.
 const missedBytes=statSync(miss.output).size;
 assert(missedBytes<before, `Compression failed: ${before} -> ${missedBytes}`);
 assert(miss.data.warnings.some(w=>w.endsWith(` · ${missedBytes} / 1 B`)));
 if (missedBytes>after) {
   const digestPage=(input,page,label)=>{
     const output=join(cache,`${label}-${page}.png`);
     request({action:'render',input,page,scale:1.5,output});
     return createHash('sha256').update(readFileSync(output)).digest('hex');
   };
   for(let i=0;i<3;i++) assert.equal(digestPage(miss.output,i,'target'),digestPage(result.output,i,'balanced'));
   // A different timestamp or ID may change metadata, not embed an extra image.
   assert(missedBytes-after<=1024, `Unexpected extra payload: ${after} -> ${missedBytes}`);
 }
 assert.match(JSON.stringify(miss.data),/Target missed/);
 assert.equal(digest(),initial);
});
test('compression preserves opening password and counts final protected bytes',()=>{
 const raster=job('rasterize',[sample],{dpi:288}).output;
 const password='test-only-pass';
 const locked=job('protect',[raster],{newPassword:password}).output;
 const original=readFileSync(locked);
 assert.throws(()=>job('compress',[locked],{password:'wrong',quality:'balanced'}),/PASSWORD_REQUIRED/);
 const result=job('compress',[locked],{password,quality:'balanced',targetBytes:1});
 assert.equal(info(result.output,password).pages,3);
 assert.throws(()=>info(result.output),/PASSWORD_REQUIRED/);
 assert.throws(()=>info(result.output,'wrong'),/PASSWORD_REQUIRED/);
 assert(statSync(result.output).size<original.length);
 assert(JSON.stringify(result.data).includes('Target missed'));
 assert(readFileSync(locked).equals(original));
});
test('lossless compression',()=>assert.equal(info(job('compress',[sample],{quality:'lossless'}).output).pages,3));
for(const quality of ['light','fine','print','standard','balanced','compact','screen'])test(`${quality} compression preserves pages and editable text`,()=>{
 const result=job('compress',[sample],{quality});
 assert.equal(info(result.output).pages,3);
 assert(page(result.output).lines.some(line=>line.text.includes('Original editable sentence')));
 assert.equal(createHash('sha256').update(readFileSync(sample)).digest('hex'),originalHash);
 const warnings=result.data[1]??result.data.warnings;
 if(readFileSync(sample).equals(readFileSync(result.output))){
   assert(warnings.some(w=>w.includes('could not be made smaller')));
 }else{
   assert(statSync(result.output).size<statSync(sample).size);
   assert(warnings.some(w=>w.includes('Lossy')));
 }
});
test('repair',()=>assert.equal(info(job('repair',[sample]).output).pages,3));
test('OCR accepts a standalone image and preserves the original',()=>{
 const original=readFileSync(png);
 const {output}=job('ocr',[png],{dpi:144,language:'eng',autoRotate:false});
 assert.equal(info(output).pages,1);
 assert(page(output).lines.some(line=>line.text.includes('Notebook')));
 assert.deepEqual(readFileSync(png),original);
 const bad=join(run,'bad-ocr.png');
 writeFileSync(bad,'not an image');
 assert.throws(()=>job('ocr',[bad],{language:'eng'}));
});
test('OCR reads JPEG text without an existing PDF layer',()=>{
 const jpeg=join(run,'recognize.jpg');
 const js=join(run,'jpeg.js');
 writeFileSync(js,"new Image(scriptArgs[0]).toPixmap().saveAsJPEG(scriptArgs[1],95);");
 assert.equal(spawnSync(mutool,['run',js,png,jpeg]).status,0);
 const {output}=job('ocr',[jpeg],{dpi:144,language:'eng',autoRotate:false});
 assert(page(output).lines.some(line=>line.text.includes('Notebook')));
});
test('OCR with bundled English model',()=>{const r=job('ocr',[simple],{dpi:144,language:'eng'});assert.equal(info(r.output).pages,3);assert(page(r.output).lines.some(l=>l.text.toLowerCase().includes('bpdf')));});
test('OCR corrects a rotated scanned page',()=>{const rotated=join(run,'orientation.pdf');assert.equal(spawnSync(mutool,['run',join(root,'tests/orientation-fixture.js'),rotated]).status,0);assert(info(rotated).bounds[0][2]>info(rotated).bounds[0][3]);const scan=job('rasterize',[rotated],{dpi:144}).output;assert.equal(page(scan).lines.length,0);const r=job('ocr',[scan],{dpi:144,language:'eng',autoRotate:true});const b=info(r.output).bounds[0];assert(b[2]<b[3],'Corrected output should be portrait');assert(page(r.output).lines.some(l=>l.text.includes('document')));});
for(const [label,language,text,phrase] of [['Simplified Chinese','chi_sim+eng','中文文字识别测试\n本地处理保护文档内容\n阅读编辑转换提高工作效率','中文文字识别'],['Traditional Chinese','chi_tra+eng','繁體中文文字識別測試\n本地處理保護文件內容\n閱讀編輯轉換提高工作效率','繁體中文']])test('OCR '+label+' scanned page',()=>{const edited=join(run,language+'-source.pdf');request({action:'edit',input:simple,output:edited,edit:{kind:'text',insert:true,page:0,rect:[50,150,550,320],size:24,font:language.startsWith('chi_tra')?'zh-Hant':'zh-Hans',text}});const scan=job('rasterize',[edited],{pages:'1',dpi:200}).output;assert.equal(page(scan).lines.length,0);const result=job('ocr',[scan],{dpi:200,language,autoRotate:false}).output;const recognized=page(result).lines.map(l=>l.text).join('').replace(/\s/g,'');assert(recognized.includes(phrase),recognized);
 const plain=readFileSync(job('to_txt',[scan],{language},'txt').output,'utf8');
 assert(plain.includes(text.split('\n')[0]),plain);
 const office=job('to_docx',[scan],{language},'docx').output;
 const content=request({mode:'office',input:office}).data.before.items;
 assert(content.some(i=>i.editable && i.text.includes(phrase)));
});
test('grayscale',()=>assert.equal(info(job('grayscale',[sample],{dpi:72,colorMode:'gray'}).output).pages,3));
test('monochrome conversion',()=>{const r=job('grayscale',[simple],{dpi:72,colorMode:'mono'});assert.equal(info(r.output).pages,3);assert(page(r.output).images.length>0);});
test('add watermark',()=>{watermarked=job('watermark',[sample],{text:'WATERMARK',size:24}).output;assert(page(watermarked).lines.some(l=>l.text.includes('WATERMARK')));});
test('remove independent watermark',()=>{assert(watermarked);const r=job('remove_watermark',[watermarked],{watermarkText:'WATERMARK'});assert(!page(r.output).lines.some(l=>l.text.includes('WATERMARK')));assert(page(r.output).lines.some(l=>l.text.includes('Notebook')));});
const imageWatermarked=join(run,'image-watermark.pdf');const imageFixture=join(run,'image-watermark.js');writeFileSync(imageFixture,`var d=new PDFDocument(${JSON.stringify(sample.replaceAll('\\','/'))});var image=d.addImage(new Image(${JSON.stringify(png.replaceAll('\\','/'))}));for(var i=0;i<2;i++){var p=d.findPage(i);p.get('Resources').put('XObject',{WM:image});var old=p.get('Contents');p.put('Contents',[old,d.addStream('q 60 0 0 80 450 650 cm /WM Do Q',{})]);}d.save(${JSON.stringify(imageWatermarked.replaceAll('\\','/'))},'compress,garbage=4');`);assert.equal(spawnSync(mutool,['run',imageFixture]).status,0);
test('remove selected independent image watermark while keeping other pages and text',()=>{const candidates=request({action:'watermark_candidates',input:imageWatermarked,page:0}).data.candidates;assert(candidates.length);const originalPage=page(imageWatermarked,0),other=page(imageWatermarked,1);const output=job('remove_watermark',[imageWatermarked],{pages:'1',watermarkImageHash:candidates[0].hash}).output;assert.equal(page(output,0).images.length,originalPage.images.length-1);assert.equal(page(output,1).images.length,other.images.length);assert.deepEqual(page(output,0).lines.map(l=>l.text),originalPage.lines.map(l=>l.text));});
test('watermark preview reports matching pages and rejects unknown image',()=>{const hash=request({action:'watermark_candidates',input:imageWatermarked,page:0}).data.candidates[0].hash;const cache=join(run,'watermark-previews');mkdirSync(cache);const p=request({mode:'preview',tool:'remove_watermark',inputs:[imageWatermarked],options:{pages:'1',watermarkImageHash:hash},cache}).data;assert.equal(p.affected,1);assert.equal(p.instances,1);
 const [before,after]=[p.original,p.image].map(path=>readFileSync(path));
 assert.deepEqual(before.subarray(16,24),after.subarray(16,24));
 assert(before.readUInt32BE(16)>0 && before.readUInt32BE(20)>0);
 assert(!before.equals(after));assert(!p.sampleSizes);
 assert.throws(()=>job('remove_watermark',[imageWatermarked],{watermarkImageHash:'unknown'}),/No matching/);});
test('monochrome respects selected pages',()=>{const r=job('grayscale',[simple],{pages:'2',dpi:72,colorMode:'mono'});assert.equal(info(r.output).pages,1);});
test('empty or invisible watermarks never alter the document',()=>{
 for(const options of [{},{text:''},{text:' 　\t'},{text:'Review',opacity:0}]){
  assert.throws(()=>request({mode:'preview',tool:'watermark',inputs:[sample],options,cache:run}),/watermark/i);
  assert.throws(()=>job('watermark',[sample],options),/watermark/i);
 }
 const marked=job('watermark',[simple],{pages:'2,2',text:'中文验收'}).output;
 assert.equal(page(marked,1).lines.filter(l=>l.text.includes('中文验收')).length,1);
 const clean=job('remove_watermark',[marked],{pages:'2,2',watermarkText:'中文验收'}).output;
 assert.deepEqual(page(clean,1).lines.map(l=>l.text),page(simple,1).lines.map(l=>l.text));
});
test('protection rejects passwords that would be truncated and accepts 127 UTF-8 bytes',()=>{
 for(const newPassword of ['x'.repeat(128),'中'.repeat(43),'abc\0x']){
  const options={newPassword};
  assert.throws(()=>request({mode:'preview',tool:'protect',inputs:[sample],options,cache:run}),/password/i);
  assert.throws(()=>job('protect',[sample],options),/password/i);
 }
 const prefix='中'.repeat(42),newPassword=prefix+'A';
 const result=job('protect',[sample],{newPassword});
 assert.equal(info(result.output,newPassword).pages,3);
 assert.throws(()=>info(result.output,prefix+'B'),/PASSWORD_REQUIRED/);
});
test('AES-256 protection',()=>{protectedFile=job('protect',[sample],{newPassword:'local-pass-123'}).output;assert.throws(()=>info(protectedFile),/PASSWORD_REQUIRED/);assert.equal(info(protectedFile,'local-pass-123').pages,3);});
test('unlock',()=>{assert(protectedFile);assert.equal(info(job('unlock',[protectedFile],{password:'local-pass-123'}).output).pages,3);});
test('paged raster and grayscale preserve selected order and duplicate pages',()=>{for(const tool of ['rasterize','grayscale']){const r=job(tool,[sample],{pages:'3,1,3',dpi:72});assert.equal(info(r.output).pages,3);for(let i=0;i<3;i++){assert.equal(page(r.output,i).lines.length,0);assert.equal(page(r.output,i).images.length,1);}const a=join(run,tool+'-first.png'),b=join(run,tool+'-last.png');request({action:'render',input:r.output,page:0,scale:1,output:a});request({action:'render',input:r.output,page:2,scale:1,output:b});assert.deepEqual(readFileSync(a),readFileSync(b));}});
test('rasterize',()=>{const r=job('rasterize',[sample],{dpi:72});assert.equal(info(r.output).pages,3);assert.equal(page(r.output).lines.length,0);});
test('flatten fields',()=>{const r=job('flatten',[sample]);assert.equal(page(r.output).widgets.length,0);assert(page(r.output).lines.some(l=>l.text.includes('Alice')));});
test('generic file to images',()=>{assert(docx);const r=job('file_images',[docx],{dpi:72},'');assert(readdirSync(r.output).length>=3);});
test('real text edit removes original glyphs',()=>{const l=page(sample).lines.find(l=>l.text.includes('Original editable'));const output=join(run,'edited.pdf');request({action:'edit',input:sample,output,edit:{kind:'text',page:0,rect:l.rect,targetRect:[50,94,450,125],size:12,text:'Replaced text, not covered.'}});const lines=page(output).lines;assert(!lines.some(l=>l.text.includes('Original editable')));assert(lines.some(l=>l.text.includes('Replaced text')));assert(page(output,1).lines.some(l=>l.text.includes('Original editable')));});
test('text edit normalizes newlines and rejects single-glyph overflow',()=>{const output=join(run,'newline-edit.pdf');request({action:'edit',input:simple,output,edit:{kind:'text',insert:true,page:0,rect:[20,100,400,200],size:12,text:'A\r\nB\rC'}});const lines=page(output).lines;for(const text of ['A','B','C'])assert(lines.some(l=>l.text===text));assert.throws(()=>request({action:'edit',input:simple,output:join(run,'overflow-edit.pdf'),edit:{kind:'text',insert:true,page:0,rect:[20,100,21,200],size:12,text:'W'}}),/TEXT_OVERFLOW/);});
test('image edit rejects a stale selection',()=>{assert.throws(()=>request({action:'edit',input:simple,output:join(run,'stale-image.pdf'),edit:{kind:'image',page:0,rect:[20,100,400,200],remove:true}}),/Selected image no longer exists/);});
test('Chinese font edit and extraction',()=>{const output=join(run,'chinese.pdf');request({action:'edit',input:simple,output,edit:{kind:'text',insert:true,page:0,rect:[50,150,500,200],size:20,font:'zh-Hans',text:'轻量 PDF 工具 · 本地处理'}});assert(page(output).lines.some(l=>l.text.includes('本地处理')));});
test('form field value roundtrip',()=>{const output=join(run,'form-filled.pdf');request({action:'edit',input:sample,output,edit:{kind:'widget',page:0,widget:0,value:'Bob'}});assert.equal(page(output).widgets[0].value,'Bob');});
test('character selection highlights only selected glyph quads',()=>{const line=page(sample).lines.find(l=>l.text.includes('Original editable'));assert.equal(line.chars.map(c=>c.text).join(''),line.text);const quads=line.chars.slice(0,8).map(c=>c.quad);const output=join(run,'partial-highlight.pdf');request({action:'edit',input:sample,output,edit:{kind:'highlight',page:0,quads}});const script=join(run,'inspect-highlight.js');writeFileSync(script,`var d=new PDFDocument(scriptArgs[0]);print(JSON.stringify(d.loadPage(0).getAnnotations().filter(function(a){return a.getType()==='Highlight';})[0].getQuadPoints()));`);const result=spawnSync(mutool,['run',script,output],{encoding:'utf8'});assert.equal(result.status,0,result.stderr);const saved=JSON.parse(result.stdout);assert.equal(saved.length,1);assert(saved.at(-1)[2]<line.rect[2]);assert(page(output).lines.some(l=>l.text===line.text));});
test('watermark matching tolerates spacing but refuses overlapping body text',()=>{
 const spaced=join(run,'spaced-watermark.pdf');request({action:'edit',input:sample,output:spaced,edit:{kind:'text',insert:true,page:0,rect:[50,500,500,550],size:24,text:'W A T E R M A R K'}});
 const cleaned=job('remove_watermark',[spaced],{watermarkText:'WATERMARK'}).output;assert(!page(cleaned).lines.some(l=>l.text.includes('W A T E R')));assert(page(cleaned).lines.some(l=>l.text.includes('Original editable')));
 const overlap=join(run,'overlapping-watermark.pdf');request({action:'edit',input:sample,output:overlap,edit:{kind:'text',insert:true,page:0,rect:[50,92,400,130],size:24,text:'WATERMARK'}});
 assert.throws(()=>job('remove_watermark',[overlap],{watermarkText:'WATERMARK'}),/overlaps other text/);
});
test('smart watermark candidates respect position and preserve same text elsewhere',()=>{const source=job('watermark',[simple],{text:'CONFIDENTIAL',size:28}).output;const extra=join(run,'same-text-body.pdf');request({action:'edit',input:source,output:extra,edit:{kind:'text',insert:true,page:0,rect:[50,150,500,210],size:12,text:'CONFIDENTIAL'}});const result=request({action:'watermark_suggestions',input:extra}).data;assert.equal(result.sampled,3);assert(!result.candidates.some(c=>c.text==='Local documents. Real editable text.'));const candidate=result.candidates.find(c=>c.text==='CONFIDENTIAL'&&c.pages.length===3);assert(candidate);const removed=job('remove_watermark',[extra],{watermarkText:candidate.text,watermarkRegion:candidate.region}).output;assert.equal(page(removed).lines.filter(l=>l.text==='CONFIDENTIAL').length,1);assert.equal(page(removed,1).lines.filter(l=>l.text==='CONFIDENTIAL').length,0);});
test('smart watermark analysis samples at most twelve pages',()=>{const input=join(run,'watermark-many-pages.pdf');request({action:'fixture',output:input,pages:30});const result=request({action:'watermark_suggestions',input}).data;assert.equal(result.total,30);assert.equal(result.sampled,12);assert(result.candidates.every(c=>c.pages.length<=12));});
test('smart watermark candidates identify repeated images',()=>{const result=request({action:'watermark_suggestions',input:imageWatermarked}).data;assert(result.candidates.some(c=>c.kind==='image'&&c.pages.length===2));});
test('highlight repeat and overlap render identically to a single selection',()=>{
 const chars=page(sample).lines.find(l=>l.text.includes('Original editable')).chars;
 const apply=(input,name,start,end)=>{const output=join(run,name+'.pdf');request({action:'edit',input,output,edit:{kind:'highlight',page:0,quads:chars.slice(start,end).map(c=>c.quad)}});return output;};
 const first=apply(sample,'highlight-first',0,8),repeat=apply(first,'highlight-repeat',0,8);
 const overlap=apply(repeat,'highlight-overlap',4,16),single=apply(sample,'highlight-single',0,16);
 const render=(input,name)=>{const output=join(run,name+'.png');request({action:'render',input,output,page:0,scale:2});return readFileSync(output);};
 assert.deepEqual(render(first,'highlight-first'),render(repeat,'highlight-repeat'));
 assert.deepEqual(render(overlap,'highlight-overlap'),render(single,'highlight-single'));
 const legacy=join(run,'highlight-legacy.pdf'),legacyScript=join(run,'legacy-highlight.js');
 writeFileSync(legacyScript,`var d=new PDFDocument(scriptArgs[0]),p=d.loadPage(0);for(var i=0;i<2;i++){var a=p.createAnnotation('Highlight');a.setQuadPoints(${JSON.stringify(chars.slice(0,8).map(c=>c.quad))});a.setColor([1,.82,.2]);a.setOpacity(.45);a.update();}d.save(scriptArgs[1]);`);
 assert.equal(spawnSync(mutool,['run',legacyScript,sample,legacy]).status,0);
 const repaired=apply(legacy,'highlight-repaired',4,16);
 assert.deepEqual(render(repaired,'highlight-repaired'),render(single,'highlight-expected'));

 const script=join(run,'inspect-highlight-count.js');writeFileSync(script,`var d=new PDFDocument(scriptArgs[0]);var a=d.loadPage(0).getAnnotations().filter(function(a){return a.getType()==='Highlight';});print(JSON.stringify({count:a.length,quads:a[0].getQuadPoints().length}));`);
 assert.deepEqual(JSON.parse(spawnSync(mutool,['run',script,overlap],{encoding:'utf8'}).stdout),{count:1,quads:1});
});
test('highlight / note / ink annotations',()=>{for(const e of [{kind:'highlight',page:0,rect:[50,94,192,111]},{kind:'note',page:0,rect:[400,100,424,124],text:'Review this'},{kind:'ink',page:0,points:[[50,400],[70,420],[100,405]]}]){const output=join(run,e.kind+'.pdf');request({action:'edit',input:sample,output,edit:e});assert.equal(info(output).pages,3);}});
test('reject invalid ranges, unknown CAJ and clobber',()=>{assert.throws(()=>job('delete',[sample],{pages:'0'}));assert.throws(()=>request({mode:'job',tool:'rotate',inputs:[sample],output:sample,options:{angle:90}}),/already exists/);const unknown=join(run,'unknown.caj');writeFileSync(unknown,'not a supported document');assert.throws(()=>job('caj_pdf',[unknown]),/Unsupported/);});
test('image move, replacement and deletion preserve other pages',()=>{const input=job('images_pdf',[png,png]).output;const before=page(input).images[0];const moved=join(run,'image-moved.pdf');request({action:'edit',input,output:moved,edit:{kind:'image',page:0,rect:before.rect,targetRect:[20,30,220,330]}});assert.deepEqual(page(moved).images[0].rect,[20,30,220,330]);assert.deepEqual(page(moved,1).images[0].rect,before.rect);const replaced=join(run,'image-replaced.pdf');request({action:'edit',input:moved,output:replaced,edit:{kind:'image',page:0,rect:[20,30,220,330],path:png,targetRect:[40,50,240,350]}});assert.deepEqual(page(replaced).images[0].rect,[40,50,240,350]);const deleted=join(run,'image-deleted.pdf');request({action:'edit',input:replaced,output:deleted,edit:{kind:'image',page:0,rect:[40,50,240,350],remove:true}});assert.equal(page(deleted).images.length,0);assert.equal(page(deleted,1).images.length,1);});
test('font synchronization preserves font, size and color',()=>{const input=join(run,'font-source.pdf');assert.equal(spawnSync(mutool,['run',join(root,'tests/font-fixture.js'),input]).status,0);const l=page(input).lines[0],output=join(run,'font-synced.pdf');const color=l.color;request({action:'edit',input,output,edit:{kind:'text',page:0,rect:l.rect,targetRect:[50,120,500,170],text:'Styled text edited',font:'__original__',size:l.size,color}});const next=page(output).lines[0];assert.equal(next.text,'Styled text edited');assert.equal(next.font.replace(/^[A-Z]{6}\+/,''),'NimbusRoman-BoldItalic');assert.equal(next.size,l.size);assert.deepEqual(next.color,l.color);assert.throws(()=>request({action:'edit',input,output:join(run,'unsupported-font.pdf'),edit:{kind:'text',page:0,rect:l.rect,targetRect:[50,120,500,170],text:'中文',font:'__original__',size:l.size}}),/FONT_SYNC/);});
test('page finishing: numbered copies, matching blank sheet and scoped review cleanup',()=>{
 const inspect=join(run,'inspect-marks.js');
 writeFileSync(inspect,`var d=new PDFDocument(scriptArgs[0]),out=[];
 for(var i=0;i<d.countPages();i++)out.push(d.loadPage(i).getAnnotations().map(function(a){return [a.getType(),a.getContents()];}));
 print(JSON.stringify(out));`);
 const marks=file=>JSON.parse(spawnSync(mutool,['run',inspect,file],{encoding:'utf8'}).stdout);
 const turned=job('rotate',[simple],{pages:'2',angle:90}).output;
 const inserted=job('blank_page',[turned],{pages:'2'}).output;
 assert.equal(info(inserted).pages,4);
 assert.deepEqual(info(inserted).bounds[2],info(turned).bounds[1]);
 assert.equal(page(inserted,2).lines.length,0);
 assert(page(inserted,3).lines[0].text.includes('BPDF Test 3'));
 assert.throws(()=>job('blank_page',[simple],{pages:'1,2'}));
 const numbered=job('page_numbers',[inserted]).output;
 const again=job('page_numbers',[numbered]).output;
 assert.deepEqual(marks(again),['1','2','3','4'].map(n=>[['FreeText',n]]));
 let input=again;
 for(const edit of [{kind:'note',page:1,rect:[50,100,74,124],text:'Review'},{kind:'highlight',page:1,rect:[50,94,192,111]},{kind:'ink',page:1,points:[[50,400],[70,420],[100,405]]},{kind:'note',page:3,rect:[50,100,74,124],text:'Keep'}]){
  const output=join(run,'review-'+seq+'.pdf');request({action:'edit',input,output,edit});input=output;
 }
 const cache=join(run,'review-preview');mkdirSync(cache);
 const preview=request({mode:'preview',tool:'clear_reviews',inputs:[input],cache,options:{pages:'1-2'}}).data;
 assert.equal(preview.affected,1);assert.equal(preview.instances,2);assert(statSync(preview.image).size>0);
 const clean=job('clear_reviews',[input],{pages:'1-2'}).output;
 assert.deepEqual(marks(clean)[1].map(a=>a[0]).sort(),['FreeText','Ink']);
 assert.deepEqual(marks(clean)[3],marks(input)[3]);
 assert.throws(()=>job('clear_reviews',[clean],{pages:'1-2'}));
});
if(!process.env.BPDF_TEST_FILTER){
 const catalog=readFileSync(join(root,'src/lib/catalog.ts'),'utf8');
 const ids=[...catalog.matchAll(/^ \['(\w+)',/gm)].map(m=>m[1]);
 test('each tool in the UI has a successful execution',()=>{
  assert.equal(ids.length,37);
  assert.deepEqual([...successfulJobs.keys()].sort(),[...ids].sort());
 });
 for(const id of ids)test(id+': preview, cancellation, cleanup and existing destination',()=>{
  const r=successfulJobs.get(id);assert(r);
  const cache=join(run,'审查 '+id);mkdirSync(cache);
  const preview=request({...r,mode:'preview',cache}).data;
  if(r.inputs[0].endsWith('.pdf'))assert(statSync(preview.image).size>0);
  else assert(preview.selected>0);
  const before=readdirSync(cache);
  if(r.inputs[0].endsWith('.pdf')){
   assert.throws(()=>request({...r,mode:'preview',cache,cancelAfterMs:1}),/CANCELLED/);
   assert.deepEqual(readdirSync(cache),before);
  }
  const output=join(cache,'取消 '+r.output.split(/[\\/]/).pop());
  assert.throws(()=>request({...r,mode:'job',output,cancelAfterMs:1}),/CANCELLED/);
  assert.deepEqual(readdirSync(cache),before);
  assert.throws(()=>request({...r,mode:'job'}),/already exists/);
 });
}
test('all 37 tools reject missing and unsupported inputs without output',()=>{
 const source=readFileSync(join(root,'src-tauri/src/jobs.rs'),'utf8');const tools=source.match(/pub const TOOLS:&\[&str\]=&\[(.*?)\];/)[1].match(/"([^"]+)"/g).map(s=>JSON.parse(s));assert.equal(tools.length,37);
 const unknown=join(run,'unsupported.xyz');writeFileSync(unknown,'not a document');
 for(const tool of tools){const output=join(run,'rejected-'+tool);assert.throws(()=>request({mode:'job',tool,inputs:[join(run,'missing.pdf')],output,options:{}}),/missing/);assert.throws(()=>request({mode:'job',tool,inputs:[unknown],output,options:{}}),/Unsupported/);assert(!existsSync(output));}
});
test('uniform numeric checks reject invalid options before processing',()=>{for(const [tool,options]of [['rotate',{angle:12}],['split',{chunk:1.5}],['grayscale',{dpi:900}],['to_images',{dpi:-1}],['ocr',{dpi:600}],['resize',{width:0}],['crop',{left:-1}],['watermark',{opacity:2}]])assert.throws(()=>job(tool,[simple],options));});
test('visual preview processes only the first selected page and cleans intermediate PDFs',()=>{const cache=join(run,'previews');mkdirSync(cache);for(const [tool,options]of [['rotate',{pages:'2-3',angle:90}],['rasterize',{pages:'2-3',dpi:72}],['grayscale',{colorMode:'mono',dpi:72}]]){const r=request({mode:'preview',tool,inputs:[simple],options,cache}).data;assert.equal(r.pages,3);assert(statSync(r.image).size>100);assert(readdirSync(cache).every(p=>p.startsWith('preview-image-')&&p.endsWith('.png')));}});
test('preview cache retains at most eight images',()=>{const cache=join(run,'preview-limit');mkdirSync(cache);for(let i=0;i<10;i++)request({mode:'preview',tool:'extract',inputs:[simple],options:{pages:'1'},cache});assert.equal(readdirSync(cache).length,8);});
test('batch failure leaves no partial results',()=>{const bad=join(run,'broken.pdf');writeFileSync(bad,'%PDF-1.7\nmissing objects');const output=join(run,'failed-batch');assert.throws(()=>request({mode:'job',tool:'rotate',inputs:[simple,bad],output,options:{angle:90}}));assert(!existsSync(output));});
test('generic PDF conversion accepts supplied opening password',()=>{const r=job('file_pdf',[protectedFile],{password:'local-pass-123'});assert.equal(info(r.output).pages,3);});
test('original is byte-for-byte unchanged',()=>assert.equal(createHash('sha256').update(readFileSync(sample)).digest('hex'),originalHash));
writeFileSync(join(root,'work/integration-results.json'),JSON.stringify({run,results,passed:results.filter(r=>r.ok).length,total:results.length},null,2));console.log(`\n${results.filter(r=>r.ok).length}/${results.length} passed; artifacts: ${run}`);process.exitCode=results.some(r=>!r.ok)?1:0;
