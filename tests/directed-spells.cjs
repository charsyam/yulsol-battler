const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const dist=path.join(__dirname,'../sites/sprite-lab/dist');
const manifest=JSON.parse(fs.readFileSync(path.join(dist,'assets/refined/play-manifest.json')));
for(const character of Object.values(manifest.classes))for(const facing of Object.values(character.directions))for(const action of Object.values(facing.actions))action.frames=action.frames.map(f=>({...f,boxes:manifest.boxPresets[f.boxes]}));
const context=vm.createContext({assert,manifest});
for(const name of ['action-ids','combat-pacing','attack-combos','combat-actions'])vm.runInContext(fs.readFileSync(path.join(dist,name+'.js'),'utf8'),context);
const play=fs.readFileSync(path.join(dist,'play.js'),'utf8');
vm.runInContext(play.slice(play.indexOf('function insideGround('),play.indexOf('function pullGroundVictims(')),context);
vm.runInContext(`
const vectors=Object.fromEntries(Array.from({length:8},(_,i)=>[i,[Math.cos(i*Math.PI/4),Math.sin(i*Math.PI/4)]]));
let player,enemies=[],targets=[],result=false,hits;
function soundImpact(){}
function invulnerable(){return false;}
function damage(a,v){hits.set(v,(hits.get(v)||0)+1);return true;}
const world={directionVector:d=>vectors[d],attackRangeScale:()=>.85,groundHits};
for(const role of ['mage'])for(const [heading,[dx,dy]]of Object.entries(vectors)){
 const behavior=characterCombat[role].action(ACTION.ULTIMATE);
 const clip=behavior.clip(manifest.classes[role].directions.east.actions);
 const length=(role==='mage'?360:170)*.85,width=(role==='mage'?12:16)*.85;
 player={role,hp:200,x:200,y:160,direction:heading,pose:0,motion:ACTION.ULTIMATE,sequence:{hit:new Set(),cast:{}}};
 const point=(along,side=0)=>({x:200+dx*along-dy*side,y:160+dy*along+dx*side,hp:200,elevation:0,immune:0});
 enemies=[point(30),point(length*.5),point(length-2),point(length+3),point(60,width+3),point(-10)];
 targets=enemies.map(v=>({x:v.x,y:v.y,flash:0}));hits=new Map();
 for(let pose=0;pose<clip.frames.length;pose++){
  player.pose=pose;behavior.frame(world,player);behavior.frame(world,player);
  if(pose<4)assert.equal(hits.size,0);
 }
 assert.deepEqual(enemies.map(v=>hits.get(v)||0),[1,1,1,0,0,0],role+' direction '+heading);
 assert.deepEqual(targets.map(t=>t.flash),[270,270,270,0,0,0]);
 assert.equal(clip.frames.filter(f=>f.boxes.hitbox).length,3);
}
const sanctuary=characterCombat.saint.action(ACTION.SANCTUARY);
const clip=sanctuary.clip(manifest.classes.saint.directions.east.actions);
const saint={pose:0,maxHP:200,sequence:{center:{x:200,y:160},healed:false}};
const heals=[];
const healingWorld={castHeal:(actor,amount)=>heals.push(amount),groundHits(){},frameBox:actor=>clip.frames[actor.pose].boxes.hitbox};
for(let pose=0;pose<clip.frames.length;pose++){
 saint.pose=pose;sanctuary.frame(healingWorld,saint);sanctuary.frame(healingWorld,saint);
}
assert.deepEqual(heals,[40],'sanctuary heals twenty percent once per cast');
`,context);
console.log('Eight-direction mage laser: forward bounds, no splash/rear damage, single hits and one-time twenty-percent sanctuary healing passed.');
