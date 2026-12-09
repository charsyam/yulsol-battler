const assert = require('node:assert/strict');
const fs = require('node:fs'), path = require('node:path'), vm = require('node:vm');
const dist = path.join(__dirname, '../sites/sprite-lab/dist');
const manifest = JSON.parse(fs.readFileSync(path.join(dist, 'assets/refined/play-manifest.json')));
for (const [role, title] of [['assassin','암살자'],['guardian','수호기사'],['summoner','소환사']]) {
  assert.equal(manifest.classes[role].title, title);
  for (const facing of Object.values(manifest.classes[role].directions)) {
    for (const action of Object.values(facing.actions)) {
      assert(action.sheet.startsWith(role + '/'));
      const png = fs.readFileSync(path.join(dist, 'assets/refined', action.sheet));
      assert.equal(png.readUInt32BE(16), action.frames.length * 64);
      assert.equal(png.readUInt32BE(20), 64);
      if (action.fxSheet) assert(fs.existsSync(path.join(dist, 'assets/refined', action.fxSheet)));
    }
  }
}
for (const character of Object.values(manifest.classes)) for (const facing of Object.values(character.directions)) {
  for (const action of Object.values(facing.actions)) action.frames = action.frames.map(f => ({...f, boxes:manifest.boxPresets[f.boxes]}));
}
const context = vm.createContext({assert, manifest});
for (const name of ['action-ids','combat-pacing','attack-combos','combat-actions','terrain-height','online-motion']) {
  vm.runInContext(fs.readFileSync(path.join(dist,name+'.js'),'utf8'),context);
}
const play = fs.readFileSync(path.join(dist,'play.js'),'utf8');
vm.runInContext(play.slice(play.indexOf('const profiles ='),play.indexOf('const maxPlayerHP =')),context);
vm.runInContext(play.slice(play.indexOf('function castGuard('),play.indexOf('function drawClassCompanions(')),context);
vm.runInContext(`
const kit={...manifest,dash:{speedMultiplier:3.15}}, vectors={east:[1,0],west:[-1,0],north:[0,-1],south:[0,1]};
const field={left:0,right:1000,top:0,bottom:1000};let obstacles=[];
function overlaps(a,b){return a.x<b.x+b.width&&a.x+a.width>b.x&&a.y<b.y+b.height&&a.y+a.height>b.y;}
function clipFor(s){return characterCombat[s.role].clip(kit.classes[s.role].directions[s.direction].actions,s.motion,s.direction,s.role);}
function state(role){return {role,hp:200,x:200,y:200,direction:'east',motion:ACTION.IDLE,motionMs:0,ultimateMs:0,superMs:0,
  rollMs:0,launchCooldownMs:0,growthMs:0,surgeMs:0,jumpMs:null,speed:profiles[role].speed,impulse:[0,0],mana:{canUltimate:true,canSuper:true}};}
const prediction=new OnlinePrediction();prediction.surgeMultiplier=1.5;
for(const role of ['assassin','guardian']){
  const actor=state(role);prediction.action(actor,ACTION.ULTIMATE,'east');prediction.advance(actor,null,200);
  if(role==='guardian')assert(actor.x>240,role+' charge prediction advances');
  else{assert.equal(actor.x,200);assert(Math.abs(actor.stealthMs-2800)<1e-6);assert(Math.abs(actor.ultimateMs-7800)<1e-6);}
  const shape=combatStrikeShape({...actor,motion:ACTION.ATTACK},[1,0],.85);
  assert(strikeShapeContact(shape,{x:actor.x+20,y:actor.y-15,width:1,height:1}));
  assert(!strikeShapeContact(shape,{x:actor.x-20,y:actor.y-15,width:1,height:1}));
  assert(!strikeShapeContact(shape,{x:actor.x+100,y:actor.y-15,width:1,height:1}));
}
const summon=state('summoner');prediction.action(summon,ACTION.ULTIMATE,'east');
assert.equal(summon.motion,ACTION.IDLE);assert.equal(summon.summonCount,1);assert.equal(summon.ultimateMs,6000);
const legion=characterCombat.summoner.action(ACTION.SPIRIT_LEGION);
const world={directionVector:d=>vectors[d],attackRangeScale:()=>.85,frameBox:()=>null};
summon.sequence={};legion.start(world,summon);summon.pose=4;legion.frame(world,summon);
assert.equal(summon.summonCount,3);assert.equal(summon.summonMs,8000);
callSpirits(summon,1,6000);assert.equal(summon.summonCount,3);assert.equal(summon.summonMs,8000);
let result=false, wall=false, hits=0;const player=summon, enemies=[{x:250,y:200,hp:100,elevation:0,immune:0,stats:{ward:1}}], targets=[];
function clearPath(){return !wall;}function invulnerable(){return false;}
function combatStats(a){return a.stats??profiles[a.role];}
function applyDamage(a,v,{amount}){v.hp-=amount;hits++;}
advanceSpirits(player,33);assert.equal(hits,1);advanceSpirits(player,500);assert.equal(hits,1);
obstacles=[{x:220,y:180,width:10,height:40,elevation:64}];advanceSpirits(player,500);assert.equal(hits,1);
obstacles=[];advanceSpirits(player,33);assert.equal(hits,2);
// A protected closest target must not consume a pulse or hide a valid farther target.
player.summonCooldownMs=0;enemies[0].immune=200;
advanceSpirits(player,33);assert.equal(hits,2);assert.equal(player.summonCooldownMs,0);
player.elevation=12;player.groundElevation=12;
enemies.push({x:280,y:200,hp:100,elevation:14,groundElevation:14,immune:0,stats:{ward:1}});
advanceSpirits(player,33);assert.equal(hits,3);assert.equal(player.summonTarget[1],186);
enemies.pop();enemies[0].immune=0;player.summonCooldownMs=0;
advanceSpirits(player,33);assert.equal(hits,4);
enemies[0].x=800;advanceSpirits(player,950);assert.equal(hits,4);
advanceSpirits(player,9000);assert.equal(player.summonCount,0);
`,context);
console.log('Three class assets, charge prediction, narrow melee ranges, summon strength, targeting, cooldown, walls and expiry passed.');
