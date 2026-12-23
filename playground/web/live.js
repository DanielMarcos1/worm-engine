'use strict';
(() => {
  const $ = id => document.getElementById(id);
  let wasm, running=false, last=0, accumulator=0, frames=[];
  const fixed=1/60;
  let rate=1;
  const canvas=$('world'), inset=$('topView');
  const params=['gravity','bounce','rate','speed','angle','radius','depth'];
  const fmt={gravity:v=>v.toFixed(2)+' m/s²',bounce:v=>v.toFixed(2),rate:v=>v+'×',speed:v=>v+' m/s',angle:v=>v+'°',radius:v=>v.toFixed(2)+' m',depth:v=>v.toFixed(2)+' m'};
  function val(id){return Number($(id).value);}
  function setupCanvas(el) {
    const rect=el.getBoundingClientRect(), dpr=Math.min(2,window.devicePixelRatio||1);
    const w=Math.max(1,Math.round(rect.width*dpr)), h=Math.max(1,Math.round(rect.height*dpr));
    if(el.width!==w||el.height!==h){el.width=w;el.height=h;}
    return {ctx:el.getContext('2d'),w,h};
  }
  function project(a,b,w,h,top){return [(a+10)*w/20,top?(3-b)*h/6:(12-b)*h/12];}
  function read() {
    const n=wasm.lab_count(), ptr=wasm.lab_frame();
    if(n===0)return [];
    // Copy immediately from linear memory: any subsequent Rust call may grow it.
    const data=new Float32Array(wasm.memory.buffer,ptr,n*8).slice();
    return Array.from({length:n},(_,i)=>Array.from(data.subarray(i*8,i*8+8)));
  }
  function draw(el,top=false) {
    const {ctx:c,w,h}=setupCanvas(el);
    c.clearRect(0,0,w,h);c.fillStyle='#0b1614';c.fillRect(0,0,w,h);
    c.strokeStyle='#233b34';c.lineWidth=1;
    for(let x=-10;x<=10;x+=2){const [px]=project(x,0,w,h,top);c.beginPath();c.moveTo(px,0);c.lineTo(px,h);c.stroke();}
    for(let y=top?-3:0;y<=(top?3:12);y+=top?1:2){const [,py]=project(0,y,w,h,top);c.beginPath();c.moveTo(0,py);c.lineTo(w,py);c.stroke();}
    c.strokeStyle='#86aa85';c.lineWidth=2;c.strokeRect(1,1,w-2,h-2);
    const sorted=[...frames].sort((a,b)=>top?a[1]-b[1]:a[2]-b[2]);
    for(const [x,y,z,r,vx,vy,vz,stat] of sorted){
      const [px,py]=project(x,top?z:y,w,h,top), rad=r*w/20;
      const [dx,dy]=[vx,top?vz:vy], len=Math.hypot(dx,dy);
      if(!stat&&len>0.01){const arrow=Math.min(42*w/800,len*w/90);c.strokeStyle='#9bc7a4aa';c.lineWidth=Math.max(1,w/700);c.beginPath();c.moveTo(px,py);c.lineTo(px+dx/len*arrow,py-dy/len*arrow);c.stroke();}
      const hue=stat?'185':String(Math.round(85+(2-z)*22));
      const g=c.createRadialGradient(px-rad*.3,py-rad*.3,rad*.08,px,py,rad);
      g.addColorStop(0,stat?'#c7d8dc':`hsl(${hue},85%,80%)`);
      g.addColorStop(1,stat?'#48565b':`hsl(${hue},58%,38%)`);
      c.fillStyle=g;c.strokeStyle=stat?'#a9c0c2':`hsl(${hue},75%,70%)`;c.lineWidth=Math.max(1,w/900);
      c.beginPath();c.arc(px,py,rad,0,Math.PI*2);c.fill();c.stroke();
    }
    if(!top){c.font=`600 ${Math.max(10,w/72)}px monospace`;c.fillStyle='#8ba59a';c.fillText('−10 m',8,h-10);c.textAlign='right';c.fillText('+10 m',w-8,h-10);c.textAlign='left';}
  }
  function render() {
    if(!wasm)return;frames=read();draw(canvas);draw(inset,true);
    const t=wasm.lab_tick(), impact=wasm.lab_last_impact();
    $('tick').textContent=String(t);$('elapsed').textContent=(t/60).toFixed(2)+' s';
    $('bodies').textContent=String(frames.length);$('impacts').textContent=String(wasm.lab_impacts());
    $('energy').textContent=wasm.lab_energy().toLocaleString('en',{maximumFractionDigits:1})+' J';
    $('impactTime').textContent=impact<0?'—':(impact*1000).toFixed(2)+' ms';
  }
  function status(message){$('hint').textContent=message;}
  function play(v){running=v;last=0;accumulator=0;$('play').textContent=v?'Pause':'Play';$('step').disabled=v||!wasm;}
  function step(){if(wasm.lab_step()===0){play(false);status('Solver stopped safely: strict tick rejected. Reset or change the scene.');return false;}return true;}
  function animate(now){if(wasm&&running){if(last){accumulator+=Math.min((now-last)/1000,.1)*rate;let count=0;while(accumulator>=fixed&&count++<12&&running){if(!step())break;accumulator-=fixed;}if(count>0)render();}last=now;}requestAnimationFrame(animate);}
  function updateParam(id){$(id+'Out').textContent=fmt[id](val(id));}
  function reset() {
    play(false);
    if(!wasm.lab_reset(val('scene'))){status('Could not initialize scene.');return;}
    const ccd=val('scene')===1;
    $('gravity').value=ccd?'0':'9.81';$('bounce').value=ccd?'1':'.8';
    params.forEach(updateParam);
    status(ccd?'Ready: press Step to inspect the 600 m/s impact, or Play to continue.':'Tap anywhere in the arena to launch a sphere. Press Play to simulate.');
    render();
  }
  function launch(x,y) {
    const speed=val('speed'),angle=val('angle')*Math.PI/180,r=val('radius'),z=val('depth');
    if(wasm.lab_spawn(x,y,z,r,speed*Math.cos(angle),speed*Math.sin(angle),0)){status('Sphere launched at '+speed+' m/s · Z '+z.toFixed(2)+' m.');render();}
    else status('Spawn rejected: overlap, wall clearance or 96-body limit. Try another location.');
  }
  function wire() {
    for(const id of params){
      $(id).disabled=false;
      $(id).addEventListener('input',()=>{updateParam(id);if(id==='gravity')wasm.lab_gravity(val(id));if(id==='bounce')wasm.lab_restitution(val(id));if(id==='rate')rate=val(id);});
    }
    for(const id of ['play','step','reset','launch'])$(id).disabled=false;
    $('scene').addEventListener('change',reset);$('reset').addEventListener('click',reset);
    $('play').addEventListener('click',()=>play(!running));$('step').addEventListener('click',()=>{step();render();});
    $('launch').addEventListener('click',()=>launch(-8,6));
    canvas.addEventListener('click',e=>{const r=canvas.getBoundingClientRect();launch(-10+20*(e.clientX-r.left)/r.width,12-12*(e.clientY-r.top)/r.height);});
    new ResizeObserver(()=>render()).observe(canvas);
    reset();requestAnimationFrame(animate);
  }
  async function main(){
    try{
      const response=await fetch('worm_playground.wasm');
      if(!response.ok)throw Error('WebAssembly HTTP '+response.status);
      const result=await WebAssembly.instantiate(await response.arrayBuffer(),{});
      wasm=result.instance.exports;
      $('runtime').textContent='● RUST / WASM ONLINE';
      wire();
    }catch(e){$('runtime').textContent='WASM UNAVAILABLE';status('Could not start the Rust engine. Reload the page in a WebAssembly-capable browser.');console.error(e);}
  }
  main();
})();
