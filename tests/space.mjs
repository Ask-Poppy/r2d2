import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const source=readFileSync(new URL('../web/space.js',import.meta.url),'utf8');
const {PADS,AXES,PLANES,axisRail,railValue,project,unproject,unitPoint,valuesAt,freshPad,validPad,renderRequest,wavShape}=await import(`data:text/javascript;base64,${Buffer.from(source).toString('base64')}`);
// Angled slider projection: each rail is independently clamped, including
// pointer motion perpendicular to its visible track.
for(let i=0;i<3;i++){
  const {start,end}=axisRail(i),dx=end[0]-start[0],dy=end[1]-start[1];
  for(let k=0;k<=20;k++){
    const t=k/20;
    assert(Math.abs(railValue([start[0]+dx*t-dy*.1,start[1]+dy*t+dx*.1],i)-t)<1e-10);
  }
  assert.equal(railValue([start[0]-dx,start[1]-dy],i),0);
  assert.equal(railValue([end[0]+dx,end[1]+dy],i),1);
}
// Verify inverse projection at every depth, including corners and edges.
for(const plane of PLANES)for(let a=0;a<=10;a++)for(let b=0;b<=10;b++)for(let c=0;c<=5;c++){
  const point=[a/10,b/10,c/5],back=unproject(project(point),point,plane);
  back.forEach((v,i)=>assert(Math.abs(v-point[i])<1e-10));
}
for(const plane of PLANES){
  const original=[.2,.4,.6],result=unproject([9000,-9000],original,plane),fixed=[0,1,2].find(i=>!plane.includes(i));
  assert.equal(result[fixed],original[fixed]);assert(result.every(n=>n>=0&&n<=1));
}
for(const pad of PADS){
  const s=freshPad(pad.kind);assert(validPad(pad.kind,s));
  assert.deepEqual(valuesAt(pad.kind,unitPoint(pad.kind,s)),s.values);
  for(const axis of AXES[pad.kind])assert(axis.min<axis.max);
  const req=renderRequest(pad,s);assert.equal(req.body.seed,1);
  if(pad.kind==='voice')assert.deepEqual(req,{path:'/api/render',body:{mood:pad.id,pitch:1,character:.7,warble:1,speed:1,gain:1,seed:1}});
  if(pad.kind==='cue')assert.deepEqual(req,{path:'/api/cue',body:{mood:pad.id,pitch:1,gain:1,seed:1}});
  if(pad.kind==='free')assert.deepEqual(req,{path:'/api/voice',body:{energy:.5,inflection:.3,duration:900,register:1,warmth:.7,liveliness:.5,seed:1}});
  const other=freshPad(pad.kind);s.values[0]=AXES[pad.kind][0].min;assert.notDeepEqual(s.values,other.values);
  assert(!validPad(pad.kind,{...s,seed:-1}));assert(!validPad(pad.kind,{...s,values:[NaN,...s.values.slice(1)]}));
}
// Decode real engine output for the waveform; don't invent a decorative signal.
const bytes=readFileSync(new URL('../output/waiting.wav',import.meta.url));
const buffer=bytes.buffer.slice(bytes.byteOffset,bytes.byteOffset+bytes.byteLength);
const shape=wavShape(buffer);
assert(Math.abs(shape.duration-1.05)<.001);assert.equal(shape.peaks.length,90);
assert(Math.max(...shape.peaks)>.01&&Math.max(...shape.peaks)<.3);
assert.throws(()=>wavShape(buffer.slice(0,40)));assert.throws(()=>wavShape(buffer.slice(0,-20)));
console.log('PASS: cube projection/inverse, every plane/depth, bounds, pad isolation, exact default renderer mappings, real WAV waveform and malformed data.');
