import {test} from 'node:test';
import assert from 'node:assert/strict';
import ts from 'typescript';
import {readFileSync} from 'node:fs';
const js=ts.transpileModule(readFileSync(new URL('../src/lib/shared-work.ts',import.meta.url),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText;
const {SharedWork,retainedBytes}=await import('data:text/javascript;base64,'+Buffer.from(js).toString('base64'));
test('shared work survives one subscriber leaving and cancels when the last leaves',async()=>{
 const pool=new SharedWork();let finish,signal,starts=0;
 const work=s=>{starts++;signal=s;return new Promise(r=>finish=r);};
 const a=new AbortController(),b=new AbortController();
 const first=pool.run('doc:page',work,a.signal),second=pool.run('doc:page',work,b.signal);
 const firstRejected=assert.rejects(first,{name:'AbortError'});await Promise.resolve();a.abort();await firstRejected;
 assert.equal(starts,1);assert.equal(signal.aborted,false);finish(42);assert.equal(await second,42);
 const c=new AbortController();const third=pool.run('doc:other',work,c.signal);const rejected=assert.rejects(third,{name:'AbortError'});
 await Promise.resolve();c.abort();await rejected;assert.equal(signal.aborted,true);finish(0);
});
test('closing a document aborts only its work and cannot remove a replacement request',async()=>{
 const pool=new SharedWork();let oldFinish,newFinish,oldSignal,otherSignal;
 const old=pool.run('a:0',s=>{oldSignal=s;return new Promise(r=>oldFinish=r);});
 const oldRejected=assert.rejects(old,{name:'AbortError'});
 const other=pool.run('b:0',async s=>{otherSignal=s;return 7;});await Promise.resolve();pool.cancelPrefix('a:');
 assert.equal(oldSignal.aborted,true);assert.equal(otherSignal.aborted,false);
 const replacement=pool.run('a:0',()=>new Promise(r=>newFinish=r));await Promise.resolve();oldFinish(1);await oldRejected;
 let duplicated=false;const shared=pool.run('a:0',async()=>{duplicated=true;return 9;});newFinish(2);
 assert.deepEqual(await Promise.all([replacement,shared,other]),[2,2,7]);assert.equal(duplicated,false);
});
test('retained-size estimate includes object and string storage without serializing',()=>{
 const value={text:'中文'.repeat(100),rect:[1,2,3,4]};
 assert.ok(retainedBytes(value)>value.text.length*2);assert.ok(retainedBytes([value,value])>retainedBytes(value)*2);
});
