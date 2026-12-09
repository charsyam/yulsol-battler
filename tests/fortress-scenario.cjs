const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm'),path=require('node:path');
const source=fs.readFileSync(path.join(__dirname,'../sites/sprite-lab/dist/scenario-view.js'),'utf8');
const context=vm.createContext({});vm.runInContext(source,context);
const scenario={stage:0,phase:'fight',mission:{cart:{x:895,hp:320,maxHp:400},seals:[{progress:240},{progress:120}],status:'호위 중',rescues:[]}};
context.s=scenario;
assert.match(vm.runInContext('fortressSummary(s, 100)',context),/50%.*320 \/ 400/);
scenario.stage=1;assert.match(vm.runInContext('fortressSummary(s, 100)',context),/봉인 1 100%.*봉인 2 50%/);
scenario.phase='retry';scenario.mission.retryAt=250;assert.match(vm.runInContext('fortressSummary(s, 100)',context),/원정대가 모두 쓰러졌습니다.*5초 후 현재 구간/);
scenario.mission.cart.hp=0;assert.match(vm.runInContext('fortressSummary(s, 100)',context),/공성추가 파괴되었습니다/);
scenario.phase='complete';assert.match(vm.runInContext('fortressSummary(s, 100)',context),/원정대의 승리/);
assert.equal(vm.runInContext('fortressScenery(s).length',context),0);
assert.equal(vm.runInContext('fortressSummary(null, 0)',context),'');
console.log('Fortress objective progress, checkpoint countdown, completion and legacy scenario fallback passed.');

scenario.phase='fight';scenario.stage=2;scenario.mission.blessingPercent=10;
assert.match(vm.runInContext('fortressSummary(s, 100)',context),/파티 공격력 \+10%/);
