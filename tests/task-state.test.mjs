import {test} from 'node:test';import assert from 'node:assert/strict';import ts from 'typescript';import {readFileSync} from 'node:fs';
const js=ts.transpileModule(readFileSync(new URL('../src/lib/task-state.ts',import.meta.url),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ES2022}}).outputText;
const {mergeTasks,TaskHistory,terminal}=await import('data:text/javascript;base64,'+Buffer.from(js).toString('base64'));
const task=(state,revision,progress=0)=>({id:'compress',tool:'compress',state,revision,progress,message:state,outputs:[],warnings:[]});
test('a delayed queued snapshot cannot undo completion or failure events',()=>{
 for(const state of ['completed','failed','cancelled'])assert.equal(mergeTasks([task(state,3)],[task('queued',0)])[0].state,state);
});
test('late progress cannot revive a cancelled queued task',()=>{
 assert.equal(mergeTasks([task('cancelled',2)],[task('running',1,.1)])[0].state,'cancelled');
});
test('reconciliation recovers missing terminal events and keeps submission order',()=>{
 const current=[task('running',1,.2),{...task('queued',0),id:'next'}];
 const merged=mergeTasks(current,[task('completed',2,1)]);assert.deepEqual(merged.map(t=>t.id),['compress','next']);assert.equal(merged[0].state,'completed');
});
test('older clients without revisions cannot regress terminal or progress state',()=>{
 assert.equal(mergeTasks([task('completed',undefined)],[task('queued',undefined)])[0].state,'completed');
 assert.equal(mergeTasks([task('running',undefined,.8)],[task('running',undefined,.2)])[0].progress,.8);
});

test('clear history keeps pending work and ignores delayed events for cleared rows',()=>{
 const rows=new TaskHistory();
 const list=['queued','running','completed','failed','cancelled'].map((state,i)=>({...task(state,2),id:String(i)}));
 const ids=list.filter(terminal).map(t=>t.id);
 assert.deepEqual(ids,['2','3','4']);
 const done={...list[1],state:'completed',revision:3};
 const cleared=rows.clear(rows.merge(list,[done]),ids);
 assert.deepEqual(cleared.map(t=>t.state),['queued','completed']);
 assert.deepEqual(rows.merge(cleared,list),cleared);
 assert.deepEqual(rows.merge(cleared,[{...list[2],state:'running'}]),cleared);
 assert.equal(rows.merge(cleared,[{...list[0],id:'new'}]).length,3);
});
