const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const path = require('node:path');
const dist = path.join(__dirname, '../sites/sprite-lab/dist');
const context = vm.createContext({ assert });
for (const name of ['action-ids', 'combat-pacing', 'attack-combos', 'combat-actions']) {
  vm.runInContext(fs.readFileSync(path.join(dist, name + '.js'), 'utf8'), context);
}
const play = fs.readFileSync(path.join(dist, 'play.js'), 'utf8');
vm.runInContext(play.slice(play.indexOf('const profiles ='), play.indexOf('const maxPlayerHP =')), context);
vm.runInContext(play.slice(play.indexOf('function damage('), play.indexOf('function applyDamage(')), context);
vm.runInContext(play.slice(play.indexOf('function burstShot('), play.indexOf('function advanceProjectiles(')), context);
vm.runInContext(`
const vectors = Object.fromEntries(Array.from({length:8}, (_,i) => [i, [Math.cos(i*Math.PI/4),Math.sin(i*Math.PI/4)]]));
const box = (x,y) => ({x,y,width:1,height:1});
for (const role of ['monk','saint']) for (const direction of Object.values(vectors)) {
  const actor = {role, x:200, y:211, elevation:0, motion:ACTION.ATTACK};
  const shape = combatStrikeShape(actor, direction, .85);
  const [dx,dy] = direction;
  for (const offset of [-.6,0,.6]) {
    const x=dx*Math.cos(offset)-dy*Math.sin(offset), y=dx*Math.sin(offset)+dy*Math.cos(offset);
    assert(strikeShapeContact(shape,box(200+x*35,196+y*35)),role+' front');
  }
  assert(!strikeShapeContact(shape,box(200-dx*40,196-dy*40)),role+' rear');
  assert(!strikeShapeContact(shape,box(200+dx*90,196+dy*90)),role+' range');
}
const monk = {role:'monk',x:200,y:211,motion:ACTION.ATTACK};
for (const motion of [ACTION.ATTACK, ACTION.ATTACK_VERTICAL, ACTION.ATTACK_LIFT]) {
  monk.motion=motion;
  const shape=combatStrikeShape(monk,[1,0],.85);
  assert.equal(shape.halfAngle,Math.PI/4);
  assert(Math.abs(shape.radius-(motion===ACTION.ATTACK_LIFT?56:42)*.85*1.45)<1e-6);
  assert(strikeShapeContact(shape,box(230,216)),'monk front diagonal remains');
  assert(!strikeShapeContact(shape,box(220,226)),'monk wide side angle removed');
}
monk.motion=ACTION.ATTACK;
assert(!strikeShapeContact(combatStrikeShape(monk,[1,0],.85), box(200,225)));
monk.sequence={cast:{spread:true}};
assert(strikeShapeContact(combatStrikeShape(monk,[1,0],.85), box(200,225)));
const saintBasic={role:'saint',x:200,y:211,motion:ACTION.ATTACK};
assert.equal(combatStrikeShape(saintBasic,[1,0],.85).halfAngle,Math.PI/4);
assert(!strikeShapeContact(combatStrikeShape(saintBasic,[1,0],.85),box(220,226)));
const saint = {role:'saint',x:200,y:211,motion:ACTION.ULTIMATE};
assert.equal(combatStrikeShape(saint,[1,0],.85),null);

const player = { role:'mage', stats:{...profiles.mage} };
let enemies = [], obstacles = [], targets = [], bursts = [];
const multipliers = new Map(), upgrades = {}, encounterPower = {};
const practiceSettings = {combat:{criticalPerLuck:1,criticalCap:100}};
function combatStats(actor) {return actor.stats;}
function invulnerable() {return false;}
function isMagic(actor) {return ['mage','saint'].includes(actor.role);}
function applyDamage(attacker,target,result) {return result.amount;}
for (const [role,motion,normal,critical] of [
 ['mage',ACTION.ULTIMATE,10,16],['mage',ACTION.GRAVITY_WELL,6,10],
 ['monk',ACTION.ULTIMATE,19,30],['monk',ACTION.THUNDER_SLAM,7,12],
 ['saint',ACTION.SANCTUARY,7,12],
]) {
 player.role=role;player.stats={...profiles[role],luck:0};
 const victim={hp:200,immune:0,stats:{armor:2,ward:2}};
 assert.equal(damage(player,victim,motion,{}),normal,role+' normal '+motion);
 player.stats.luck=100;
 assert.equal(damage(player,victim,motion,{}),critical,role+' critical '+motion);
}
for (const role of ['swordsman','mage','monk','saint']) {
 player.role=role;player.stats={...profiles[role],luck:100};
 const victim={hp:14,immune:0,stats:{armor:1,ward:1}};
 assert(damage(player,victim,characterCombat[role].superMove,{})<14,role+' critical super must leave a full-health ordinary enemy alive');
}
// Exercise the real projectile stepping and explosion code, independent of artwork.
function projectileEffect(shot) {return {active:true,bounds:{x:shot.x-2,y:shot.y-2,width:4,height:4}};}
function contactPoint(effect,hurt) {const a=effect.bounds;return a.x<hurt.x+hurt.width&&a.x+a.width>hurt.x&&a.y<hurt.y+hurt.height&&a.y+a.height>hurt.y?{x:hurt.x,y:hurt.y}:null;}
function currentBox(v) {return {x:v.x-2,y:v.y-2,width:4,height:4};}
function attackRangeScale() {return .85;}
function soundImpact() {}
let hits;
damage=(a,v)=>{hits.set(v,(hits.get(v)||0)+1);return true;};
for (const ultimate of [false,true]) {
 enemies=[20,40,60].map(x=>({x,y:0,hp:200,immune:0}));
 const splash={x:65,y:18,hp:200,immune:0};enemies.push(splash);
 hits=new Map();bursts=[];
 const shot={actor:player,motion:ultimate?ACTION.ULTIMATE:ACTION.ATTACK,x:0,y:0,dx:1,dy:0,
 speed:100,remaining:100,pierce:ultimate?3:2,cast:{},hitTargets:new Set(),burst:ultimate?{}:null};
 assert.equal(advanceShot(shot,1000),false);
 assert.equal(hits.get(enemies[0]),1);assert.equal(hits.get(enemies[1]),1);
 assert.equal(hits.get(enemies[2]),ultimate?1:undefined);
 assert.equal(hits.get(splash),ultimate?1:undefined);
 assert([...hits.values()].every(count=>count===1));
}
`, context);
console.log('Eight-direction sectors, class damage/critical parity, piercing and splash deduplication passed.');
