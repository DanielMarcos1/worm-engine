// Run the actual release WebAssembly binary with no browser APIs or JS solver.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
(async () => {
 const {instance:{exports:w}} = await WebAssembly.instantiate(fs.readFileSync(path.join(__dirname,'web/worm_playground.wasm')), {});
 function bodies(){ const ptr=w.lab_frame(); return [...new Float32Array(w.memory.buffer,ptr,w.lab_count()*8)]; }
 assert.equal(w.lab_reset(1),1);
 assert.equal(w.lab_count(),2); assert.equal(w.lab_tick(),0);
 assert.equal(w.lab_step(),1);
 const s=bodies();
 assert.ok(Math.abs(s[0]+7)<.001); assert.ok(Math.abs(s[4]+600)<.001);
 assert.equal(w.lab_impacts(),1); assert.ok(Math.abs(w.lab_last_impact()-4/600)<1e-7);
 assert.equal(w.lab_reset(2),1);
 assert.equal(w.lab_spawn(0,3,0,.5,0,0,0),0);
 assert.equal(w.lab_spawn(0,3,2,.5,0,0,0),1);
 assert.equal(w.lab_count(),4);
 assert.equal(w.lab_gravity(0),1); assert.equal(w.lab_gravity(NaN),0);
 assert.equal(w.lab_restitution(.25),1); assert.equal(w.lab_restitution(1.1),0);
 assert.equal(w.lab_spawn(0,9,0,.5,0,0,0),1);
 let before=bodies()[4*8+1]; assert.equal(w.lab_step(),1);
 assert.equal(bodies()[4*8+1],before);
 assert.equal(w.lab_gravity(9.81),1);
 assert.equal(w.lab_step(),1); assert.ok(bodies()[4*8+1]<before);
 assert.equal(w.lab_reset(0),1);assert.equal(w.lab_count(),5);
 for(let i=0;i<240;i++) assert.equal(w.lab_step(),1);
 assert.equal(w.lab_tick(),240);assert.ok(w.lab_impacts()>0);
 assert.ok(bodies().every(Number.isFinite));
 console.log('WASM regression: exact preset rebound, depth/overlap, validation, gravity controls, reset, 240 arena ticks PASS');
})().catch(err=>{ console.error(err);process.exitCode=1; });
