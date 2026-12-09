const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const dist=path.join(__dirname,'../sites/sprite-lab/dist');
const manifest=JSON.parse(fs.readFileSync(path.join(dist,'assets/refined/play-manifest.json')));
assert.equal(manifest.classes.archer.title,'궁수');
for(const facing of Object.values(manifest.classes.archer.directions)){
 for(const action of Object.values(facing.actions)){
  assert(action.sheet.startsWith('archer/'));
  const png=fs.readFileSync(path.join(dist,'assets/refined',action.sheet));
  assert.equal(png.readUInt32BE(16),action.frames.length*64);assert.equal(png.readUInt32BE(20),64);
  if(action.fxSheet)assert(fs.existsSync(path.join(dist,'assets/refined',action.fxSheet)));
 }
}
for(const character of Object.values(manifest.classes))for(const facing of Object.values(character.directions))for(const action of Object.values(facing.actions))action.frames=action.frames.map(f=>({...f,boxes:manifest.boxPresets[f.boxes]}));
const context=vm.createContext({assert,manifest});
for(const name of ['action-ids','combat-pacing','attack-combos','combat-actions','terrain-height','online-motion'])vm.runInContext(fs.readFileSync(path.join(dist,name+'.js'),'utf8'),context);
const play=fs.readFileSync(path.join(dist,'play.js'),'utf8');
vm.runInContext(play.slice(play.indexOf('const profiles ='),play.indexOf('const maxPlayerHP =')),context);
vm.runInContext(play.slice(play.indexOf('function isMagic('),play.indexOf('function renderMP(')),context);
vm.runInContext(play.slice(play.indexOf('function damage('),play.indexOf('function applyDamage(')),context);
vm.runInContext(`
const kit={...manifest,dash:{speedMultiplier:3.15}};
const vectors={east:[1,0],west:[-1,0],north:[0,-1],south:[0,1]};
const field={left:0,right:1000,top:0,bottom:1000};let obstacles=[];
function overlaps(a,b){return false;}
function clipFor(s){return characterCombat[s.role].clip(kit.classes[s.role].directions[s.direction].actions,s.motion,s.direction,s.role);}
const combat=characterCombat.archer;
for(const motion of [ACTION.ATTACK,ACTION.ATTACK_VERTICAL,ACTION.ATTACK_LIFT,ACTION.AIR_ATTACK,ACTION.AIR_VERTICAL,ACTION.AIR_FINISH,ACTION.LAUNCH])assert(combat.action(motion).projectile);
assert.equal(combat.superMove,ACTION.ARROW_RAIN);
const state={role:'archer',hp:200,x:200,y:160,direction:'east',motion:ACTION.IDLE,motionMs:0,ultimateMs:0,superMs:0,rollMs:0,launchCooldownMs:0,growthMs:0,surgeMs:0,jumpMs:null,speed:92,impulse:[0,0],mana:{canUltimate:true,canSuper:true}};
const prediction=new OnlinePrediction();prediction.action(state,ACTION.SUPER,'east');
assert.equal(state.motion,ACTION.ARROW_RAIN);assert.deepEqual(state.castCenter,[310.5,160]);
const actor={x:200,y:160,direction:'east',sequence:{},surgeScale:1};
const world={directionVector:d=>vectors[d],attackRangeScale:()=>.85,upgradeRank:()=>0};
combat.action(ACTION.ARROW_RAIN).start(world,actor);assert.equal(actor.sequence.center.x,310.5);
const area=combat.action(ACTION.ARROW_RAIN).area(world,actor);
assert(Math.abs(area.rx-76.5)<1e-6);assert.equal(area.ry,46.75);
const spear=combat.action(ACTION.ULTIMATE).area(world,actor);assert.equal(spear.to,255);assert(Math.abs(spear.halfWidth-6.8)<1e-6);
const player={role:'archer',stats:{...profiles.archer,luck:0}};
const victim={hp:200,immune:0,stats:{armor:2,ward:99}};
const multipliers=new Map(),upgrades={},encounterPower={};
const practiceSettings={combat:{criticalPerLuck:1,criticalCap:100}};
function combatStats(a){return a.stats;}
function invulnerable(){return false;}
function applyDamage(a,v,result){return result.amount;}
assert(!isMagic(player,ACTION.ATTACK));
assert.equal(damage(player,victim,ACTION.ATTACK,{}),4);
assert.equal(damage(player,victim,ACTION.ULTIMATE,{}),10);
assert.equal(damage(player,victim,ACTION.ARROW_RAIN,{}),6);
player.stats.luck=100;assert.equal(damage(player,victim,ACTION.ARROW_RAIN,{}),10);
`,context);
console.log('Archer asset paths, projectile combos, physical damage, piercing range and forward arrow-rain prediction passed.');
