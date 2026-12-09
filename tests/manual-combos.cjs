const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const dist=path.join(__dirname,'../sites/sprite-lab/dist');
const manifest=JSON.parse(fs.readFileSync(path.join(dist,'assets/refined/play-manifest.json')));
for(const c of Object.values(manifest.classes))for(const d of Object.values(c.directions))for(const a of Object.values(d.actions))a.frames=a.frames.map(f=>({...f,boxes:manifest.boxPresets[f.boxes]}));
const context=vm.createContext({assert,manifest});
for(const name of ['action-ids','combat-pacing','attack-combos','combat-actions','terrain-height','online-motion'])vm.runInContext(fs.readFileSync(path.join(dist,name+'.js'),'utf8'),context);
vm.runInContext(`
const combo=new AttackCombo(),first={hit:false};const chain=combo.start(ACTION.ATTACK,null,first,'east');
assert.equal(combo.request(),false);first.hit=true;combo.confirm(first);
assert.equal(combo.advance(150),undefined);assert.equal(combo.action,ACTION.ATTACK);
assert.equal(combo.request(),true);assert.equal(combo.request(),false);
const second=combo.advance(1);assert.equal(second.action,ACTION.ATTACK_VERTICAL);assert.equal(second.continuation,chain);
combo.advance(1000);assert.equal(combo.action,ACTION.ATTACK);assert(combo.requested,'accepted follow-up survives pending asset loading');
const secondCast={hit:false};combo.start(second.action,chain,secondCast,'east');assert.equal(combo.request(),false);
secondCast.hit=true;combo.confirm(secondCast);assert.equal(combo.advance(120),undefined);
assert(combo.request());const third=combo.advance(1);assert.equal(third.action,ACTION.ATTACK_LIFT);
combo.start(third.action,chain,{hit:true},'east');assert.equal(combo.request(),false);combo.finish(ACTION.ATTACK_LIFT);assert.equal(combo.action,null);
const missed={hit:false};combo.start(ACTION.ATTACK,null,missed,'east');combo.finish(ACTION.ATTACK);assert.equal(combo.action,null);
const expired={hit:true};combo.start(ACTION.ATTACK,null,expired,'east');combo.confirm(expired);combo.advance(801);assert.equal(combo.action,null);assert.equal(combo.request(),false);
const kit={...manifest,dash:{speedMultiplier:3.15}},vectors={east:[1,0],west:[-1,0],north:[0,-1],south:[0,1]},field={left:0,right:1000,top:0,bottom:1000};let obstacles=[];
function overlaps(a,b){return a.x<b.x+b.width&&a.x+a.width>b.x&&a.y<b.y+b.height&&a.y+a.height>b.y;}
function clipFor(s){return characterCombat[s.role].clip(kit.classes[s.role].directions[s.direction].actions,s.motion,s.direction,s.role);}
function state(){return {role:'swordsman',hp:200,x:200,y:200,direction:'east',motion:ACTION.ATTACK,motionMs:0,jumpMs:null,elevation:0,groundElevation:0,
 ultimateMs:0,superMs:0,rollMs:0,launchCooldownMs:0,growthMs:0,surgeMs:0,speed:100,impulse:[0,0],comboNext:ACTION.ATTACK_VERTICAL,comboConfirmed:true,comboMs:100,comboWindowMs:800};}
const prediction=new OnlinePrediction();prediction.surgeMultiplier=2;
const waiting=state();prediction.advance(waiting,null,150);assert.notEqual(waiting.motion,ACTION.ATTACK_VERTICAL);
prediction.action(waiting,ACTION.ATTACK,null);prediction.advance(waiting,null,1);assert.equal(waiting.motion,ACTION.ATTACK_VERTICAL);assert.equal(waiting.comboConfirmed,false);
prediction.action(waiting,ACTION.ATTACK,null);assert.equal(waiting.comboRequested,false);
const timeout=state();prediction.advance(timeout,null,850);assert.equal(timeout.comboNext,null);assert.equal(timeout.comboConfirmed,false);
const early=state();early.comboConfirmed=false;early.comboWindowMs=0;prediction.action(early,ACTION.ATTACK,null);assert(!early.comboRequested);
const landed=state();landed.motion=ACTION.AIR_ATTACK;prediction.advance(landed,null,1);assert.equal(landed.comboNext,null);
`,context);
console.log('Manual combos: hit plus new press per stage, no early buffering/automatic follow-ups, expiry, miss and prediction/landing parity passed.');
