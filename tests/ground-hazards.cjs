const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const dist=path.join(__dirname,'../sites/sprite-lab/dist');
const manifest=JSON.parse(fs.readFileSync(path.join(dist,'assets/refined/play-manifest.json')));
for(const c of Object.values(manifest.classes))for(const facing of Object.values(c.directions))for(const action of Object.values(facing.actions))action.frames=action.frames.map(f=>({...f,boxes:manifest.boxPresets[f.boxes]}));
const context=vm.createContext({assert,manifest});
for(const name of ['action-ids','combat-pacing','attack-combos','combat-actions','terrain-height','online-motion'])vm.runInContext(fs.readFileSync(path.join(dist,name+'.js'),'utf8'),context);

vm.runInContext(`
const kit={...manifest,dash:{speedMultiplier:3.15}},vectors={east:[1,0],west:[-1,0],north:[0,-1],south:[0,1]},field={left:0,right:1000,top:0,bottom:1000};
let obstacles=[];
function overlaps(a,b){return a.x<b.x+b.width&&a.x+a.width>b.x&&a.y<b.y+b.height&&a.y+a.height>b.y;}
function clipFor(s){return characterCombat[s.role].clip(kit.classes[s.role].directions[s.direction].actions,s.motion,s.direction,s.role);}
function state(){return {role:'mage',hp:200,x:200,y:200,direction:'east',motion:ACTION.IDLE,motionMs:0,jumpMs:null,elevation:0,groundElevation:0,
 ultimateMs:0,superMs:0,rollMs:0,launchCooldownMs:0,growthMs:0,surgeMs:0,speed:100,impulse:[0,0]};}
const zones=[{x:100,y:100,width:400,height:400,kind:'slow'}],prediction=new OnlinePrediction();prediction.surgeMultiplier=2;
const normal=state();prediction.advance(normal,'east',300);
prediction.hazards=zones;const slow=state();prediction.advance(slow,'east',300);
assert(Math.abs((slow.x-200)/(normal.x-200)-.65)<.001);
assert.equal(terrainSpeedScale({...state(),elevation:12},zones),1);
assert.equal(groundHazardAt({...state(),x:500},zones),null);
assert.equal(terrainSpeedScale(state(),[{...zones[0],kind:'damage'},...zones]),.65);
const jump=state();prediction.action(jump,ACTION.JUMP,'east');prediction.advance(jump,'east',150);
assert(jump.elevation>2);assert.equal(terrainSpeedScale(jump,zones),1);assert(jump.x>slow.x);
prediction.observeMovement({...state(),motion:ACTION.WALK,moveIntent:'east',vx:65,vy:0,terrainSpeedScale:.65});
assert(Math.abs(prediction.observedSpeeds.get('mage')-100)<.001);
prediction.observeMovement({...state(),motion:ACTION.WALK,moveIntent:'east',vx:100,vy:0});
assert.equal(prediction.observedSpeeds.get('mage'),100);
`,context);
console.log('Ground zones: slow movement prediction, jump/platform avoidance, bounds and base-speed observation passed.');
