const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const dist = path.join(__dirname, '../sites/sprite-lab/dist');
const manifest = JSON.parse(fs.readFileSync(path.join(dist, 'assets/refined/play-manifest.json')));
for (const character of Object.values(manifest.classes)) {
  for (const facing of Object.values(character.directions)) {
    for (const action of Object.values(facing.actions)) {
      action.frames = action.frames.map(frame => ({ ...frame, boxes: manifest.boxPresets[frame.boxes] }));
    }
  }
}
const context = vm.createContext({ assert, manifest });
for (const name of ['action-ids', 'combat-pacing', 'attack-combos', 'combat-actions', 'terrain-height','online-motion']) {
  vm.runInContext(fs.readFileSync(path.join(dist, name + '.js'), 'utf8'), context, { filename: name + '.js' });
}
vm.runInContext(`
const kit = { ...manifest, dash: { speedMultiplier: 3.15 } };
const vectors = { east: [1,0], west: [-1,0], north: [0,-1], south: [0,1] };
const field = { left: 0, right: 1000, top: 0, bottom: 1000 };
let obstacles = [];
function overlaps(a,b) { return a.x < b.x+b.width && a.x+a.width > b.x && a.y < b.y+b.height && a.y+a.height > b.y; }
function clipFor(state) {
  return characterCombat[state.role].clip(kit.classes[state.role].directions[state.direction].actions,
    state.motion, state.direction, state.role);
}
for (const direction of Object.keys(vectors)) {
  for (const role of Object.keys(characterCombat)) {
    const actions = kit.classes[role].directions[direction].actions;
    const clip = characterCombat[role].clip(actions, ACTION.ULTIMATE, direction, role);
    if (['swordsman','monk'].includes(role)) {
      assert.equal(clip.frames.reduce((sum,f) => sum+f.ms, 0), 630);
      assert.equal(clip.frames.filter(f => f.boxes.hitbox).length, 2);
      assert.equal(clip.comboFx.style, 'rising');
      assert.equal(clip.risingJumpSheet, actions[ACTION.JUMP].sheet);
      if(role==='monk')assert.equal(clip.risingStyle,'fist');
    } else if(['mage','archer'].includes(role)) {
      assert.equal(clip.name,role==='archer'?'관통 사격':'레이저포');
      assert.equal(clip.frames.filter(f=>f.boxes.hitbox).length,3);
    } else if(role==='saint') {
      assert.equal(clip.name,'신성 보호');
      assert(clip.frames.every(f=>!f.boxes.hitbox));
    } else if(role==='guardian') {
      assert.equal(clip.frames.filter(f=>f.boxes.hitbox).length,5);
      assert.equal(clip.name,'방패 돌진');
    } else if(role==='assassin') {
      assert.equal(clip.name,'은신');assert(clip.frames.every(f=>!f.boxes.hitbox));
    } else if(role==='summoner') {
      assert.equal(clip.name,'정령 소환');
      assert(clip.frames.every(f=>!f.boxes.hitbox));
    } else assert.equal(clip, actions[ACTION.ULTIMATE]);
  }
}
const prediction = new OnlinePrediction();
function state(role = 'swordsman') {
  return { role, hp: 200, x: 200, y: 200, direction: 'east', motion: ACTION.IDLE,
    motionMs: 0, ultimateMs: 0, rollMs: 0, superMs: 0, launchCooldownMs: 0,
    growthMs: 0, surgeMs: 0, speed: 74, impulse: [0,0], jumpMs: null,
    mana: { canUltimate: true } };
}
const actor = state();
prediction.action(actor, ACTION.ULTIMATE, 'east');
prediction.advance(actor, 'west', 320);
assert(actor.x > 245 && actor.x < 265);
assert.equal(actor.direction, 'east');
assert.equal(actor.motion, ACTION.ULTIMATE);
prediction.advance(actor, null, 500);
assert.equal(actor.motion, ACTION.IDLE);
assert(actor.ultimateMs > 0);
for (const role of ['mage']) {
  const other = state(role);
  prediction.action(other, ACTION.ULTIMATE, 'east');
  prediction.advance(other, null, 320);
  assert.equal(other.x, 200);
}
const protectedSaint=state('saint');
prediction.action(protectedSaint,ACTION.ULTIMATE,'east');
assert.equal(protectedSaint.motion,ACTION.IDLE);
assert.equal(protectedSaint.protectionMs,2000);
assert.equal(protectedSaint.ultimateMs,6000);
prediction.advance(protectedSaint,'east',1000);
assert(protectedSaint.x>200);
assert(protectedSaint.protectionMs>990&&protectedSaint.protectionMs<1010);
prediction.action(protectedSaint,ACTION.ATTACK,'east');
assert.equal(protectedSaint.motion,ACTION.ATTACK);
prediction.advance(protectedSaint,null,1100);
assert.equal(protectedSaint.protectionMs,0);
assert(protectedSaint.ultimateMs>3000);
const fist=state('monk');
prediction.action(fist,ACTION.ULTIMATE,'east');
prediction.advance(fist,'west',320);
assert(fist.x>245&&fist.x<265,'monk uppercut advances in its locked direction');
assert.equal(fist.direction,'east');
prediction.advance(fist,null,500);
assert.equal(fist.motion,ACTION.IDLE);
assert(fist.ultimateMs>0);
obstacles = [{ x: 240, y: 100, width: 10, height: 200 }];
const blocked = state('monk');
prediction.action(blocked, ACTION.ULTIMATE, 'east');
prediction.advance(blocked, null, 320);
assert(blocked.x <= 232);
assert.equal(blocked.motion, ACTION.ULTIMATE);
const uppercut = state();
prediction.action(uppercut, ACTION.ULTIMATE, 'east');
prediction.advance(uppercut, null, 400);
const apexX = uppercut.x;
prediction.advance(uppercut, null, 100);
assert.equal(uppercut.x, apexX, 'forward travel must finish before the airborne hold');
assert.equal(risingSlashElevation(240), 32);
assert.equal(risingSlashElevation(360), 32);
assert.equal(risingSlashElevation(630), 0);
assert.equal(swordsmanSkillMultipliers[ACTION.ULTIMATE], 1.8);
assert.equal(swordsmanSkillMultipliers[ACTION.WHIRLWIND], 1.5);
for (const [strength, rising, risingCritical, whirlwind, whirlwindCritical] of [
  [6, 9, 15, 7, 12], [9, 14, 22, 12, 19], [30, 52, 79, 43, 66],
]) {
  assert.equal(skillDamagePower(strength, swordsmanSkillMultipliers[ACTION.ULTIMATE], false) - 2, rising);
  assert.equal(skillDamagePower(strength, swordsmanSkillMultipliers[ACTION.ULTIMATE], true) - 2, risingCritical);
  assert.equal(skillDamagePower(strength, swordsmanSkillMultipliers[ACTION.WHIRLWIND], false) - 2, whirlwind);
  assert.equal(skillDamagePower(strength, swordsmanSkillMultipliers[ACTION.WHIRLWIND], true) - 2, whirlwindCritical);
  assert(whirlwind < rising);
}
const behavior = characterCombat.swordsman.action(ACTION.ULTIMATE);
assert.equal(behavior.knockbackForHit(0), 52);
assert.equal(behavior.knockbackForHit(8), 52);
assert.equal(behavior.variant.lift.peak, 22);
const punch=characterCombat.monk.action(ACTION.ULTIMATE);
assert.equal(punch.knockbackForHit(0),52);
assert.equal(punch.variant.lift.peak,22);
assert.equal(punch.cooldown,2000);
`, context);
const playSource = fs.readFileSync(path.join(dist, 'play.js'), 'utf8');
vm.runInContext(playSource.slice(playSource.indexOf('const profiles ='), playSource.indexOf('const maxPlayerHP =')), context);
vm.runInContext(playSource.slice(playSource.indexOf('function damage('), playSource.indexOf('function applyDamage(')), context);
vm.runInContext(`
const player = { role: 'swordsman', stats: { ...profiles.swordsman } };
const victim = { hp: 200, immune: 0, stats: { armor: 2, ward: 2 } };
const multipliers = new Map(), upgrades = {}, encounterPower = {};
const practiceSettings = { combat: { criticalPerLuck: 1, criticalCap: 100 } };
function combatStats(actor) { return actor.stats; }
function invulnerable() { return false; }
function isMagic() { return false; }
function applyDamage(attacker, target, result) { return result.amount; }
for (const [strength, rising, risingCritical, whirlwind, whirlwindCritical] of [
  [6, 9, 15, 7, 12], [9, 14, 22, 12, 19], [30, 52, 79, 43, 66],
]) {
  player.stats.str = strength;
  player.stats.luck = 0;
  assert.equal(damage(player, victim, ACTION.ULTIMATE, {}), rising);
  assert.equal(damage(player, victim, ACTION.WHIRLWIND, {}), whirlwind);
  player.stats.luck = 100;
  assert.equal(damage(player, victim, ACTION.ULTIMATE, {}), risingCritical);
  assert.equal(damage(player, victim, ACTION.WHIRLWIND, {}), whirlwindCritical);
}
`, context);
console.log('Rising slash movement, prediction and server-matched practice skill damage checks passed.');
