const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const dist=path.join(__dirname,'../sites/sprite-lab/dist');
const manifest=JSON.parse(fs.readFileSync(path.join(dist,'assets/refined/play-manifest.json')));
for(const c of Object.values(manifest.classes))for(const facing of Object.values(c.directions))for(const action of Object.values(facing.actions))action.frames=action.frames.map(f=>({...f,boxes:manifest.boxPresets[f.boxes]}));
const context=vm.createContext({assert,manifest});
for(const name of ['action-ids','combat-pacing','attack-combos','combat-actions','terrain-height','online-motion'])vm.runInContext(fs.readFileSync(path.join(dist,name+'.js'),'utf8'),context);
vm.runInContext(`
const kit={...manifest,dash:{speedMultiplier:3.15}},vectors={east:[1,0],west:[-1,0],north:[0,-1],south:[0,1]},field={left:0,right:480,top:0,bottom:288};
let obstacles=[{x:81,y:162,width:36,height:22,elevation:12,standable:true}];
function overlaps(a,b){return a.x<b.x+b.width&&a.x+a.width>b.x&&a.y<b.y+b.height&&a.y+a.height>b.y;}
function clipFor(s){return characterCombat[s.role].clip(kit.classes[s.role].directions[s.direction].actions,s.motion,s.direction,s.role);}
const prediction=new OnlinePrediction();prediction.surgeMultiplier=2;
function state(){return {role:'swordsman',hp:200,x:99,y:194,direction:'north',motion:ACTION.IDLE,motionMs:0,jumpMs:null,elevation:0,groundElevation:0,
  ultimateMs:0,superMs:0,rollMs:0,launchCooldownMs:0,growthMs:0,surgeMs:0,speed:73.8,impulse:[0,0]};}
assert(attackPathClear({x:99,y:200},{x:99,y:170,groundElevation:12},obstacles));
const ground=state();prediction.advance(ground,'north',800);assert(ground.y>=189);
const jump=state();prediction.action(jump,ACTION.JUMP,'north');prediction.advance(jump,'north',800);
assert(jump.y<150);assert.equal(jump.elevation,0);
const land=state();prediction.action(land,ACTION.JUMP,'north');prediction.advance(land,'north',5*1000/30);prediction.advance(land,null,700);
assert.equal(land.groundElevation,12);assert.equal(land.elevation,12);assert.equal(land.jumpMs,null);
assert(terrainDrawDepth(land,obstacles)>184,'platform renders before its rider');
prediction.action(land,ACTION.JUMP,'north');prediction.advance(land,null,100);assert(land.elevation>12);
prediction.advance(land,null,600);assert.equal(land.elevation,12);
prediction.advance(land,'east',1000);assert.equal(land.groundElevation,0);assert.equal(land.elevation,0);
const floor={x:99,y:170,elevation:12,groundElevation:12};assert.equal(attackElevation({...floor,elevation:32},true),21);
obstacles=[{x:81,y:162,width:36,height:22,elevation:64,standable:false}];
assert(!attackPathClear({x:99,y:200},{x:99,y:170,groundElevation:12},obstacles));
const wall=state();prediction.action(wall,ACTION.JUMP,'north');prediction.advance(wall,'north',800);assert(wall.y>=189);assert.equal(wall.elevation,0);
`,context);
console.log('Ground collision, jump clearance, platform landing, elevated re-jump, edge drop, height-aware draw order and tall barrier prediction passed.');
