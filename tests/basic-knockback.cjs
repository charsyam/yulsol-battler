const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const dist = path.join(__dirname, '../sites/sprite-lab/dist');
const context = vm.createContext({ assert });
for (const file of ['action-ids', 'combat-pacing', 'attack-combos', 'combat-actions']) {
  vm.runInContext(fs.readFileSync(path.join(dist, file + '.js'), 'utf8'), context);
}
const play = fs.readFileSync(path.join(dist, 'play.js'), 'utf8');
vm.runInContext(play.slice(play.indexOf('const profiles ='), play.indexOf('const maxPlayerHP =')), context);
vm.runInContext(play.slice(play.indexOf('function damage('), play.indexOf('function strikeWithStorm(')), context);
vm.runInContext(`
const player = { hp: 200, role: 'mage', stats: {...profiles.mage, luck: 0} };
const multipliers = new Map(), upgrades = {}, encounterPower = {};
const practiceSettings = {combat: {criticalPerLuck: 0, criticalCap: 0, evasionPerLuck: 0, evasionCap: 0}};
const vectors = {east: [1,0]};
const damageNumbers = [];
let hitStop = 0, shake = 0;
function soundImpact() {}
function renderHP() {}
function combatStats(actor) { return actor.stats; }
function invulnerable() { return false; }
function isMagic(actor) { return ['mage', 'saint'].includes(actor.role); }
function startSequence(actor, motion) { actor.motion = motion; }
for (const role of ['swordsman', 'mage', 'monk', 'saint']) {
  for (const immune of [false, true]) {
    const victim = {role, hp: 200, stats: {armor:0, ward:0}, x: 20, y: 0, knockbackImmune: immune};
    const attacker = {role: 'mage', stats: player.stats, x:0, y:0, direction:'east'};
    for (let hit = 1; hit <= 6; hit++) {
      victim.immune = 0;
      assert(damage(attacker, victim, ACTION.ATTACK, {x:20,y:0}));
      assert.equal(victim.motion, !immune && hit % 3 === 0 ? ACTION.KNOCKBACK : ACTION.HIT);
      if (!immune && hit % 3 === 0) {
        assert.equal(victim.shove.remaining, 32);
        assert.equal(victim.shove.dx, 1);
        assert.equal(victim.basicHits, 0);
      }
    }
  }
}
// Player combo variants and mage projectiles share damage(); skill hits do not count.
const victim = {hp:200, stats:{armor:0,ward:0}, x:20,y:0};
for (const motion of [ACTION.ATTACK, ACTION.ULTIMATE, ACTION.ATTACK_VERTICAL, ACTION.ATTACK_LIFT]) {
  victim.immune = 0;
  damage(player, victim, motion, {x:20,y:0}, [1,0]);
}
assert.equal(victim.motion, ACTION.KNOCKBACK);
assert.equal(victim.shove.remaining, 32);
assert.equal(victim.basicHits, 0);
`, context);
console.log('All classes: third basic hit knockback, repeat cycles, boss immunity, combo variants and skill exclusion passed.');
