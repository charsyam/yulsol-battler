const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const dist = path.join(__dirname, '../sites/sprite-lab/dist');
const context = vm.createContext({ assert });
for (const name of ['action-ids', 'combat-pacing', 'attack-combos', 'combat-actions']) {
  vm.runInContext(fs.readFileSync(path.join(dist, name + '.js'), 'utf8'), context);
}
const play = fs.readFileSync(path.join(dist, 'play.js'), 'utf8');
vm.runInContext(play.slice(play.indexOf('function insideGround('), play.indexOf('function isAttack(')), context);
vm.runInContext(`
const behavior = characterCombat.mage.action(ACTION.GRAVITY_WELL);
const player = {role:'mage', hp:200, x:400, y:300, motion:ACTION.GRAVITY_WELL, pose:0,
  sequence:{center:{x:400,y:300},radiusScale:1,hit:new Set(),cast:{}}};
const offsets = [[0,0,true],[35,20,true],[70,0,true],[-70,0,true],[0,48,true],[0,-48,true],
  [77,9,true],[79,0,false],[70,12,false],[60,60,false]];
const enemies = offsets.map(([dx,dy])=>({x:400+dx,y:300+dy,hp:200,elevation:0,immune:0}));
const targets = offsets.map(([dx,dy])=>({x:400+dx,y:300+dy,flash:0}));
const hits = new Map();
let result = false;
function invulnerable() {return false;}
function soundImpact() {}
function damage(a,v,m,impact,travel,knockback) {hits.set(v,(hits.get(v)||0)+1);assert.equal(knockback,42);return true;}
const world = {
  attackRangeScale:()=>.85,
  frameBox:(actor)=>actor.pose>=behavior.strike&&actor.pose<behavior.fade?behavior.bounds:null,
  groundHits,
};
behavior.frame(world,player);
assert.equal(hits.size,0,'charging must not damage');
player.pose=behavior.strike;
behavior.frame(world,player);
behavior.frame(world,player);
for (const [i,[dx,dy,hit]] of offsets.entries()) {
  assert.equal(hits.get(enemies[i])||0,hit?1:0,'victim '+i);
  assert.equal(targets[i].flash,hit?270:0,'training target '+i);
}
const area = behavior.laserArea(world,player);
assert(Math.abs(area.rx-48.96)<1e-6);assert(Math.abs(area.ry-32.64)<1e-6);
assert(Math.abs(area.beamLength-78.336)<1e-6);assert(Math.abs(area.beamVerticalLength-52.224)<1e-6);assert.equal(area.beamHalfWidth,10.2);
player.sequence.radiusScale=2;
const surged = behavior.laserArea(world,player);
assert(insideGround({x:550,y:300},surged),'surge scales laser reach');
assert(!insideGround({x:560,y:300},surged),'surge still has a finite end');
// The wider gravity field pulls enemies into the core before the laser burst.
player.sequence.radiusScale=1;
assert(insideGround({x:460,y:320},behavior.pullArea(world,player)));
assert(!insideGround({x:480,y:300},behavior.pullArea(world,player)));
assert(!insideGround({x:460,y:320},behavior.area(world,player)));
const monk=characterCombat.monk.action(ACTION.THUNDER_SLAM);
const finalWave=monk.area(world,{...player,pose:8});
const pull=behavior.pullArea(world,player);
assert(Math.abs(finalWave.rx-pull.rx)<1e-6);
assert(Math.abs(finalWave.ry-pull.ry)<1e-6);
let pulls=0;
world.upgradeRank=()=>0;
world.pullGroundVictims=(actor,area,distance)=>{
  pulls++;
  assert(Math.abs(area.rx-78.336)<1e-6);
  assert(Math.abs(area.ry-52.224)<1e-6);
  assert.equal(distance,10);
};
player.pose=2;
behavior.step(world,player,1000/30);
assert.equal(pulls,1);
player.pose=behavior.strike;
behavior.step(world,player,1000/30);
assert.equal(pulls,1,'pull ends before the outward burst');
player.pose=behavior.fade;
assert.equal(world.frameBox(player),null);
`, context);
console.log('Mage circle, four cardinal lasers, range/width boundaries, single hits, targets and surge scaling passed.');
