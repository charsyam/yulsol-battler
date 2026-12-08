const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const dist = path.join(__dirname, '../sites/sprite-lab/dist');
const manifest = JSON.parse(fs.readFileSync(path.join(dist, 'assets/refined/play-manifest.json')));
for (const character of Object.values(manifest.classes)) for (const facing of Object.values(character.directions)) {
  for (const action of Object.values(facing.actions)) {
    action.frames = action.frames.map(frame => ({...frame, boxes:manifest.boxPresets[frame.boxes]}));
  }
}
const context = vm.createContext({assert, manifest});
for (const name of ['action-ids', 'combat-pacing', 'attack-combos', 'combat-actions']) {
  vm.runInContext(fs.readFileSync(path.join(dist, name + '.js'), 'utf8'), context);
}
const play = fs.readFileSync(path.join(dist, 'play.js'), 'utf8');
vm.runInContext(play.slice(play.indexOf('function insideGround('), play.indexOf('function pullGroundVictims(')), context);
vm.runInContext(`
const behavior=characterCombat.monk.action(ACTION.THUNDER_SLAM);
const clip=behavior.clip(manifest.classes.monk.directions.east.actions);
const player={hp:200,pose:0,sequence:{center:{x:216,y:211},radiusScale:1,hit:new Set(),cast:{}}};
const enemies=[35,58,72,85].map(dx=>({hp:200,x:216+dx,y:211,elevation:0,immune:0}));
const targets=[35,58,72,85].map(dx=>({x:216+dx,y:211,flash:0}));
const hits=new Map(),stages=new Map();
let result=false;
function invulnerable(){return false;}
function soundImpact(){}
function damage(a,v){hits.set(v,(hits.get(v)||0)+1);stages.set(v,behavior.stage(a)+1);return true;}
const world={attackRangeScale:()=>.85,groundHits,frameBox:actor=>clip.frames[actor.pose].boxes.hitbox};
for(let pose=0;pose<clip.frames.length;pose++){
 player.pose=pose;
 behavior.frame(world,player);
 behavior.frame(world,player);
 if(pose===5)assert.equal(hits.size,1);
 if(pose===7)assert.equal(hits.size,2);
 if(pose===9)assert.equal(hits.size,3);
}
assert.deepEqual(enemies.map(v=>hits.get(v)||0),[1,1,1,0]);
assert.deepEqual(enemies.map(v=>stages.get(v)||0),[1,2,3,0]);
assert.deepEqual(targets.map(t=>t.flash),[270,270,270,0]);
player.pose=8;
const area=behavior.area(world,player);
assert(Math.abs(area.rx-78.336)<1e-6);assert(Math.abs(area.ry-52.224)<1e-6);
player.sequence.radiusScale=2;
assert(Math.abs(behavior.area(world,player).rx-156.672)<1e-6);
assert.equal(clip.frames[10].boxes.hitbox,null);
`, context);
console.log('Monk three-stage expansion: staged damage, single hits, target parity, surge scaling and recovery passed.');
