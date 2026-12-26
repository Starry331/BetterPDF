import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
const source=readFileSync(new URL('../src/lib/page-order.ts',import.meta.url),'utf8');
const {pageOrder}=await import('data:text/javascript;base64,'+Buffer.from(ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.ESNext}}).outputText).toString('base64'));
test('scan order preserves every front and back, including an unpaired final front',()=>{
 assert.deepEqual(pageOrder(5,'duplex'),[1,5,2,4,3]);
 assert.deepEqual(pageOrder(6,'duplex'),[1,6,2,5,3,4]);
 assert.deepEqual(pageOrder(4,'odd'),[1,3]);
 assert.deepEqual(pageOrder(4,'even'),[2,4]);
 assert.deepEqual(pageOrder(3,'reverse'),[3,2,1]);
 assert.throws(()=>pageOrder(20001,'reverse'));
});
