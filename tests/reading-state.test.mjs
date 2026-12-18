import {test} from 'node:test';import assert from 'node:assert/strict';import ts from 'typescript';import {readFileSync} from 'node:fs';
async function load(name){const js=ts.transpileModule(readFileSync(new URL('../src/lib/'+name+'.ts',import.meta.url),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText;return import('data:text/javascript;base64,'+Buffer.from(js).toString('base64'));}
const {readBookmarks,visit,retrace}=await load('reading-state');const {safePreset,compressionPresets}=await load('tool-presets');const {scaledRowAt,scaledVisibleRange,rowAt,visibleRange}=await load('viewport');
test('bookmarks reject corrupt data, duplicates and pages outside current document',()=>{assert.deepEqual(readBookmarks('broken',10),[]);assert.deepEqual(readBookmarks(JSON.stringify([{page:3,title:'A'},{page:3,title:'B'},{page:15,title:'C'},{page:-1,title:'D'},{page:1,title:'E'}]),10),[{page:1,title:'E'},{page:3,title:'A'}]);assert.equal(readBookmarks(JSON.stringify(Array.from({length:300},(_,page)=>({page,title:'X'}))),300).length,200);});
test('navigation returns to actual prior location and new branch discards forward history',()=>{let state=visit({back:[],forward:[]},2,90);let back=retrace(state,94,'back');assert.equal(back.page,2);let forward=retrace(back.state,3,'forward');assert.equal(forward.page,94);state=visit(back.state,2,40);assert.deepEqual(state.forward,[]);for(let i=0;i<200;i++)state=visit(state,i,i+1);assert.equal(state.back.length,100);});
test('presets never persist document paths, credentials or content',()=>{assert.deepEqual(safePreset({dpi:144,password:'secret',newPassword:'other',pages:'1-10',text:'private',watermarkText:'secret',path:'/private/file',quality:'balanced',autoRotate:true}),{dpi:144,quality:'balanced',autoRotate:true});assert.deepEqual(safePreset({dpi:Infinity,quality:'evil',language:'../../file'}),{});});
test('unscaled layout matches full layout through zoom and large jumps',()=>{let y=0;const base=Array.from({length:20000},(_,i)=>{const r={y,height:400+i%17*31};y+=r.height;return r;});for(const scale of [.25,.9,1,2,4]){const expanded=base.map((r,i)=>({y:r.y*scale+i*16,height:r.height*scale}));for(const top of [0,50,10000,expanded.at(-1).y,expanded.at(-1).y+300]){assert.equal(scaledRowAt(base,top,scale),rowAt(expanded,top));assert.deepEqual(scaledVisibleRange(base,top,900,900,scale),visibleRange(expanded,top,900,900));}}});

test('compression presets keep five sizes and migrate older choices across sessions',()=>{
 assert.deepEqual(compressionPresets.map(p=>p.dpi),[0,240,150,110,72]);
 assert.deepEqual(compressionPresets.map(p=>p.zh),['无损','大','中','小','极小']);
 for(const quality of ['light','fine','print'])assert.deepEqual(safePreset({quality}),{quality:'standard'});
 for(const {id} of compressionPresets)assert.deepEqual(safePreset({quality:id}),{quality:id});
 assert.deepEqual(safePreset({quality:'unknown'}),{});
});
const {pageRange,selectInputs}=await load('tool-input');
test('file pickers and tool drops reject unsupported mixes and preserve selection order',()=>{
 const a='C:\\文档\\示例.PDF',b='/Users/local/报告.v2.pdf';
 assert.deepEqual(selectInputs([a],[b,a],['pdf'],true),[a,b]);
 assert.deepEqual(selectInputs([a],[b],['pdf'],false),[b]);
 assert.equal(selectInputs([],[a,b],['pdf'],false),'single');
 assert.equal(selectInputs([a],[b,'/tmp/no.ext'],['pdf'],true),'unsupported');
 assert.equal(selectInputs([],['/tmp/pdf'],['pdf'],true),'unsupported');
});
test('Chinese and English page ranges use identical syntax without silently combining numbers',()=>{
 assert.equal(pageRange(' ３－１，１、５–６ '),'3-1,1,5-6');
 assert.equal(pageRange('1 2'),'1 2');
});
test('OCR presets round-trip every language combination in the tool dialog',()=>{
 for(const language of ['eng','chi_sim+eng','chi_tra+eng','chi_sim+chi_tra+eng'])assert.deepEqual(safePreset({language}),{language});
});
