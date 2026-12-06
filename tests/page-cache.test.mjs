import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import vm from 'node:vm';
import {randomUUID} from 'node:crypto';
const compile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText.replace(/^import .*?;\s*/gm,'').replace(/export /g,'');
const queue=compile(readFileSync(new URL('../src/lib/work-queue.ts',import.meta.url),'utf8'));
const shared=compile(readFileSync(new URL('../src/lib/shared-work.ts',import.meta.url),'utf8'));
const api=compile(readFileSync(new URL('../src/lib/api.ts',import.meta.url),'utf8'));
function harness(invoke){const context={window:{},invoke,convertFileSrc:x=>x,DOMException,AbortController,crypto:{randomUUID}};vm.createContext(context);vm.runInContext(queue+'\n'+shared+'\n'+api+'\nglobalThis.testApi=api;',context);return context.testApi;}
test('light and glyph page data have separate cache entries',async()=>{const calls=[];const a=harness(async(_,args)=>{calls.push(args.includeChars);return {detail:args.includeChars}});assert.equal((await a.page('d',0,0,undefined,false)).detail,false);assert.equal((await a.page('d',0,0,undefined,true)).detail,true);await a.page('d',0,0,undefined,false);assert.deepEqual(calls,[false,true]);});
test('late results from an unmounted page do not refill its cache',async()=>{
 let resolve;let calls=0,cancels=0;
 const a=harness((command)=>{if(command==='cancel_request'){cancels++;return Promise.resolve();}calls++;return new Promise(r=>resolve=r);});
 const controller=new AbortController();const pending=a.page('d',0,0,controller.signal);const rejected=assert.rejects(pending,{name:'AbortError'});
 await new Promise(setImmediate);controller.abort();resolve({old:true});await rejected;await new Promise(setImmediate);
 const next=a.page('d',0);await new Promise(setImmediate);assert.equal(calls,2);assert.equal(cancels,1);resolve({old:false});assert.equal((await next).old,false);
});
test('closing a document cancels native work and prevents late cache refill',async()=>{
 let finish,calls=0;const a=harness(command=>{if(command==='close_document'||command==='cancel_request')return Promise.resolve();calls++;return new Promise(r=>finish=r);});
 const old=a.page('a',0);const rejected=assert.rejects(old,{name:'AbortError'});await new Promise(setImmediate);
 await a.close('a');finish({stale:true});await rejected;await new Promise(setImmediate);
 const fresh=a.page('a',0);await new Promise(setImmediate);assert.equal(calls,2);finish({stale:false});assert.equal((await fresh).stale,false);
});
