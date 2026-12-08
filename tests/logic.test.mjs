import test from 'node:test';import assert from 'node:assert/strict';import {bytes,sum,eligibleSelection,ratio} from '../src/logic.mjs';
test('binary storage formatting',()=>{assert.equal(bytes(1073741824),'1.0 GiB');assert.equal(bytes(0),'0 B');assert.equal(bytes(-1),'—');});
test('never selects read-only items or counts duplicate IDs',()=>{const items=[{id:'a',bytes:10,cleanable:true},{id:'b',bytes:90,cleanable:false}];assert.equal(sum(eligibleSelection(items,['a','a','b','unknown'])),10);});
test('percent limits',()=>{assert.equal(ratio(9,0),0);assert.equal(ratio(150,100),100);});
