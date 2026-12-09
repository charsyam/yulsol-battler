const scenarioMonsters = {
  briarling: { name: "가시뿌리", file: "briarling.png", color: "#edac6d", height: 33 },
  stonehound: { name: "바위 사냥개", file: "stone-hound.png", color: "#b8dc93", height: 39, elite: true },
  sporeweaver: { name: "포자술사", file: "spore-weaver.png", color: "#d2a0ed", height: 36 },
  tunnelmaw: { name: "굴이빨", file: "tunnel-maw.png", color: "#efa682", height: 34, elite: true },
  shardwisp: { name: "수정 정령", file: "shard-wisp.png", color: "#8be6eb", height: 41 },
  ironbulwark: { name: "철벽 파수꾼", file: "iron-bulwark.png", color: "#96ddc8", height: 48, elite: true, shielded: true },
  ruinguardian: { name: "유적 수호자", file: "ruin-guardian.png", color: "#dfb5ff", height: 94, scale: 1.55, boss: true },
  fenstalker: { name: "갈대 잠복꾼", file: "fen-stalker.png", color: "#abd488", height: 34, theme: "marsh" },
  boglantern: { name: "늪 등불", file: "bog-lantern.png", color: "#ffd292", height: 39, theme: "marsh" },
  mirecolossus: { name: "수렁 거신", file: "mire-colossus.png", color: "#c5e792", height: 76, scale: 1.55, boss: true, theme: "marsh" },
  rimewolf: { name: "서리늑대", file: "rime-wolf.png", color: "#b9e8ff", height: 39, theme: "glacier" },
  icemantis: { name: "얼음 사마귀", file: "ice-mantis.png", color: "#acccff", height: 51, elite: true, theme: "glacier" },
  glacierwarden: { name: "빙하 파수왕", file: "glacier-warden.png", color: "#c8cbff", height: 93, scale: 1.55, boss: true, theme: "glacier" },
};
const survivalBoss = { name: "전장 수호자", file: "ruin-guardian.png", color: "#dfb5ff",
  height: 73, scale: 1.2, boss: true };

const terrainChunkSize = 240;
const terrainChunkLimit = 32;
const wildSoil = { grove: ["#21332b", "#25382c"], scree: ["#34343d", "#3a3940"] };
const scenarioSoil = {
  marsh: { grove: ["#203f3c", "#284844"], scree: ["#354c46", "#3b544c"] },
  glacier: { scree: ["#6b869b", "#738da1"] },
};
const scenerySprites = {
  oak: { file: "oak.png", width: 72, height: 88 },
  pine: { file: "pine.png", width: 60, height: 96 },
  boulders: { file: "boulders.png", width: 72, height: 46 },
};
let sceneryLoad;

function loadScenarioScenery() {
  return sceneryLoad ??= Promise.all(Object.values(scenerySprites).map(sprite => {
    const image = new Image();
    sprite.image = image;
    image.src = "assets/scenario/scenery/" + sprite.file;
    return image.decode().catch(() => undefined);
  }));
}

function wildsObstacle(prop) {
  return prop.art === "grove" || prop.art === "scree";
}

function sceneryImage(sprite, theme) {
  if (theme !== "glacier") return sprite.image;
  if (!sprite.glacierImage) {
    const image = document.createElement("canvas");
    image.width = sprite.image.naturalWidth;
    image.height = sprite.image.naturalHeight;
    const surface = image.getContext("2d");
    surface.filter = "grayscale(.65) brightness(1.35) sepia(.16) hue-rotate(166deg)";
    surface.drawImage(sprite.image, 0, 0);
    sprite.glacierImage = image;
  }
  return sprite.glacierImage;
}

function natureProp(art, center, depth, scale, flip = false, theme) {
  const sprite = scenerySprites[art];
  const width = Math.round(sprite.width * scale);
  const height = Math.round(sprite.height * scale);
  const x = Math.round(center - width / 2);
  const y = depth - height;
  return { x, y, width, depth, draw() {
    ctx.save();
    ctx.fillStyle = "#141c20a8";
    ctx.beginPath();
    ctx.ellipse(center, depth - 4, width * .39, height * .11, 0, 0, Math.PI * 2);
    ctx.fill();
    if (sprite.image?.naturalWidth) {
      if (player.hp && player.y < depth && player.y > y + 12 && Math.abs(player.x - center) < width * .35) {
        ctx.globalAlpha = .55;
      }
      ctx.translate(flip ? x + width : x, y);
      if (flip) ctx.scale(-1, 1);
      ctx.drawImage(sceneryImage(sprite, theme), 0, 0, width, height);
    }
    ctx.restore();
  } };
}

class ScenarioTerrain {
  constructor(layout) {
    this.width = layout.width;
    this.height = layout.height;
    this.seed = layout.seed;
    this.theme = layout.theme;
    this.floor = layout.floor;
    this.gateColumns = [...new Set(layout.obstacles.filter(prop => prop.gate).map(prop => prop.x))];
    this.chunks = new Map();
    this.cellSize = layout.wildsCell ?? 48;
    this.hasWilds = Boolean(layout.wildsCell);
    this.cols = Math.ceil(this.width / this.cellSize);
    this.rows = Math.ceil(this.height / this.cellSize);
    this.wilds = new Array(this.cols * this.rows);
    for (const prop of layout.obstacles.filter(wildsObstacle)) this.placeWilds(prop);
    this.minimap = document.createElement("canvas");
    this.minimap.width = 106;
    this.minimap.height = 43;
    const map = this.minimap.getContext("2d");
    fill(map, "#201e2cde", 0, 0, this.minimap.width, this.minimap.height);
    for (const path of this.floor) {
      fill(map, "#505849", 1 + path.x * 104 / this.width, 1 + path.y * 41 / this.height,
        Math.max(1, path.width * 104 / this.width), Math.max(1, path.height * 41 / this.height));
    }
  }

  placeWilds(prop) {
    const size = this.cellSize;
    for (let row = prop.y / size; row < (prop.y + prop.height) / size; row += 1) {
      for (let col = prop.x / size; col < (prop.x + prop.width) / size; col += 1) {
        const seed = (Math.imul(col + this.seed, 374761393) ^ Math.imul(row + 59, 668265263)) >>> 0;
        const rock = prop.art === "scree" ? seed % 7 !== 0 : seed % 9 === 0;
        const art = rock ? "boulders" : seed % 3 === 0 ? "pine" : "oak";
        const x = col * size + size / 2 + (seed & 7) - 3;
        const depth = row * size + size - 5 - ((seed >>> 8) & 7);
        const scale = .87 + ((seed >>> 16) & 7) * .035;
        this.wilds[row * this.cols + col] = { kind: prop.art, sprite: natureProp(art, x, depth, scale, seed % 2 === 0, this.theme) };
      }
    }
  }

  visibleProps(view) {
    const size = this.cellSize;
    const left = Math.max(0, Math.floor((view.x - 44) / size));
    const right = Math.min(this.cols, Math.ceil((view.x + W + 44) / size));
    const top = Math.max(0, Math.floor((view.y - 16) / size));
    const bottom = Math.min(this.rows, Math.ceil((view.y + H + 106) / size));
    const props = [];
    for (let row = top; row < bottom; row += 1) {
      for (let col = left; col < right; col += 1) {
        const cell = this.wilds[row * this.cols + col];
        if (cell) props.push(cell.sprite);
      }
    }
    return props;
  }

  palette(x) {
    if (this.theme === "eclipse") return terrainPalettes.eclipse;
    if (this.theme === "marsh") return terrainPalettes.marsh;
    if (this.theme === "glacier") return terrainPalettes.glacier;
    const region = this.gateColumns.findIndex(gate => x < gate);
    const themes = ["garden", "marsh", "quarry", "ruins", "quarry", "marsh"];
    return terrainPalettes[region === -1 ? "ruins" : themes[region]];
  }

  draw(surface, view) {
    const size = terrainChunkSize;
    for (let y = Math.floor(view.y / size) * size; y < view.y + H; y += size) {
      for (let x = Math.floor(view.x / size) * size; x < view.x + W; x += size) {
        const key = x + "," + y;
        const chunk = this.chunks.get(key) ?? this.paintChunk(x, y);
        this.chunks.delete(key);
        this.chunks.set(key, chunk);
        while (this.chunks.size > terrainChunkLimit) this.chunks.delete(this.chunks.keys().next().value);
        surface.drawImage(chunk, x - view.x, y - view.y);
      }
    }
  }

  paintChunk(left, top) {
    const size = terrainChunkSize;
    const right = left + size;
    const bottom = top + size;
    const chunk = document.createElement("canvas");
    chunk.width = chunk.height = size;
    const ground = chunk.getContext("2d", { alpha: false });
    ground.translate(-left, -top);
    for (let x = left; x < right; x += 12) {
      const palette = this.palette(x);
      for (let y = top; y < bottom; y += 12) {
        const seed = (Math.imul(x + this.seed, 31) ^ Math.imul(y + 43, 1171) ^ Math.imul(x + y, 97)) >>> 0;
        const cell = this.wilds[Math.floor(y / this.cellSize) * this.cols + Math.floor(x / this.cellSize)];
        const soil = cell && (scenarioSoil[this.theme]?.[cell.kind] ?? wildSoil[cell.kind]);
        const color = soil ? soil[(seed >>> 3) & 1] : palette.ground[(seed >>> 4) % palette.ground.length];
        fill(ground, color, x, y, 12, 12);
        if (seed % 5 === 0) fill(ground, palette.flecks[seed % 2], x + 3, y + 5, 4, 2);
      }
    }
    for (const slab of this.floor) {
      const end = slab.x + slab.width;
      const foot = slab.y + slab.height;
      if (end + 4 <= left || slab.x - 4 >= right || foot + 4 <= top || slab.y - 4 >= bottom) continue;
      const palette = this.palette(slab.x + slab.width / 2);
      fill(ground, palette.edge, slab.x - 3, slab.y - 3, slab.width + 6, slab.height + 6);
      fill(ground, palette.grout, slab.x, slab.y, slab.width, slab.height);
      const startX = slab.x + Math.max(0, Math.floor((left - slab.x) / 16)) * 16;
      const startY = slab.y + Math.max(0, Math.floor((top - slab.y) / 12)) * 12;
      for (let x = startX; x < Math.min(end, right); x += 16) {
        for (let y = startY; y < Math.min(foot, bottom); y += 12) {
          const stone = palette.stones[((Math.floor(x / 16) ^ Math.floor(y / 12)) >>> 0) % palette.stones.length];
          fill(ground, stone, x, y, Math.min(15, end - x), Math.min(11, foot - y));
        }
      }
    }
    return chunk;
  }
}

function scenarioDestination(scenario, actor) {
  const [x, y] = actor.pathHint ?? scenario.objective;
  if (terrain instanceof ScenarioTerrain && !terrain.hasWilds) {
    const gates = arenaObstacles.filter(gate => gate.gate && gate.gate <= scenario.stage
      && actor.x < gate.x + gate.width + 12 && gate.x < x);
    if (gates.length) {
      const opening = gates.filter(gate => gate.gate === gates[0].gate)
        .reduce((near, gate) => Math.abs(gate.y + gate.height / 2 - actor.y) <
          Math.abs(near.y + near.height / 2 - actor.y) ? gate : near);
      return { x: opening.x + opening.width + 28, y: opening.y + opening.height / 2 };
    }
    const entrance = arenaObstacles.find(gate => gate.gate === scenario.stage);
    if (entrance && actor.x < entrance.x + 104 && Math.abs(y - actor.y) > 64) {
      return { x: entrance.x + entrance.width + 28, y };
    }
  }
  return { x, y };
}

function drawScenarioGuide(scenario, actor) {
  if (!scenario || !actor.hp || scenario.phase === "complete") return;
  const goal = scenarioDestination(scenario, actor);
  if (scenario.phase === "explore" || (scenario.mission && scenario.phase === "fight" && scenario.stage < 2)) {
    const x = Math.max(camera.x + 18, Math.min(camera.x + W - 18, goal.x));
    const y = Math.max(camera.y + 22, Math.min(camera.y + H - 30, goal.y));
    const angle = Math.atan2(goal.y - actor.y, goal.x - actor.x);
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(angle);
    ctx.beginPath();
    ctx.moveTo(10, 0);
    ctx.lineTo(-7, -7);
    ctx.lineTo(-3, 0);
    ctx.lineTo(-7, 7);
    ctx.closePath();
    ctx.strokeStyle = "#463627";
    ctx.lineWidth = 3;
    ctx.stroke();
    ctx.fillStyle = "#ffdc84";
    ctx.fill();
    ctx.restore();
  }

  const { width, height } = terrain.minimap;
  const left = camera.x + W - width - 8;
  const top = camera.y + H - height - 8;
  const mx = x => left + 1 + Math.round(x * (width - 2) / terrain.width);
  const my = y => top + 1 + Math.round(y * (height - 2) / terrain.height);
  ctx.drawImage(terrain.minimap, left, top);
  for (const gate of arenaObstacles) {
    if (gate.gate) fill(ctx, gate.gate > scenario.stage ? "#b76b5c" : "#83ac85", mx(gate.x), my(gate.y), 2, 4);
  }
  const [objectiveX, objectiveY] = scenario.objective;
  fill(ctx, "#ffe18b", mx(objectiveX) - 1, my(objectiveY) - 1, 3, 3);
  fill(ctx, "#edffff", mx(actor.x) - 1, my(actor.y) - 1, 3, 3);
}

function loadScenarioMonsters(theme) {
  return Promise.all(Object.values(scenarioMonsters).filter(unit => !unit.theme || unit.theme === theme).map(loadMonsterSprite));
}

function loadMonsterSprite(monster) {
  if (monster.loading) return monster.loading;
  const image = new Image();
  monster.image = image;
  image.src = "assets/scenario/" + monster.file;
  return monster.loading = image.decode().then(() => true, () => false);
}

function drawMonster(actor, x, y) {
  const monster = actor.monster;
  const image = monster?.image;
  if (!image?.naturalWidth) return false;
  if (actor.motion === ACTION.ENEMY_BURROW && actor.pose >= 1 && actor.pose < 4) {
    fill(ctx, "#47342c", x - 13, y - 4, 26, 7);
    fill(ctx, "#ab7959", x - 9 + actor.pose * 3, y - 6, 13, 4);
    return true;
  }
  const direction = spriteDirection(actor.direction);
  const row = ["south", "west", "east", "north"].indexOf(direction);
  const pose = actor.motion === ACTION.IDLE ? 0 : actor.pose % 4;
  ctx.save();
  ctx.translate(x, y);
  if (actor.motion === ACTION.DOWN) {
    ctx.rotate(-Math.min(1, (actor.sequence?.elapsed ?? 120) / 180) * 1.2);
    ctx.globalAlpha *= .76;
  }
  const scale = monster.scale ?? 1;
  ctx.drawImage(image, pose * 64, row * 64, 64, 64, -32 * scale, -62 * scale, 64 * scale, 64 * scale);
  if (monster.shielded && actor.hp && [ACTION.IDLE, ACTION.WALK].includes(actor.motion)) {
    const [dx, dy] = vectors[actor.direction];
    const angle = Math.atan2(dy, dx);
    ctx.beginPath();
    ctx.ellipse(0, -10, 24, 13, 0, angle - .83, angle + .83);
    ctx.strokeStyle = "#aaffdfaa";
    ctx.lineWidth = 2;
    ctx.stroke();
  }
  ctx.restore();
  return true;
}

function fortressSummary(scenario, roomTick) {
  const mission=scenario?.mission;
  if(!mission)return "";
  if(scenario.phase==="complete")return "성채 탈환 완료 · 원정대의 승리!";
  if(scenario.phase==="retry")return scenarioRetryMessage(scenario,roomTick);
  const blessing=mission.blessingPercent>0?"파티 공격력 +"+mission.blessingPercent+"% · ":"";
  if(scenario.phase==="explore")return blessing+"금빛 표식을 따라 이동하세요 · 동료 곁에 멈춰 3초간 머무르면 부활";
  if(scenario.stage===0)return "공성추 "+Math.round((mission.cart.x-430)/930*100)+"% · 내구도 "+mission.cart.hp+" / "+mission.cart.maxHp+" · "+mission.status;
  if(scenario.stage===1)return blessing+mission.seals.map((s,i)=>"봉인 "+(i+1)+" "+Math.round(s.progress/240*100)+"%").join(" · ")+" · "+mission.status;
  return blessing+mission.status;
}

function fortressScenery(scenario) {
  if(!scenario?.mission||scenario.stage!==0||scenario.phase==="complete")return [];
  const cart=scenario.mission.cart;
  return [{depth:cart.y+8,draw(){
    const x=Math.round(cart.x),y=Math.round(cart.y);
    ctx.save();
    ctx.fillStyle="#10171980";ctx.beginPath();ctx.ellipse(x,y+8,30,10,0,0,Math.PI*2);ctx.fill();
    fill(ctx,"#352a25",x-26,y-3,9,13);fill(ctx,"#352a25",x+17,y-3,9,13);
    fill(ctx,"#ac7948",x-30,y-14,60,12);fill(ctx,"#e1b66d",x-31,y-16,62,4);
    fill(ctx,"#665047",x-22,y-40,4,27);fill(ctx,"#665047",x+18,y-40,4,27);
    fill(ctx,"#b88955",x-29,y-39,58,6);fill(ctx,"#d6bb84",x-26,y-30,61,10);
    const extension=cart.pulseMs>0?Math.sin(cart.pulseMs/300*Math.PI)*10:0;
    fill(ctx,"#a2b0ab",x+26+extension,y-32,12,14);
    if(cart.pulseMs>0&&scenario.phase==="fight"){
      ctx.globalAlpha=cart.pulseMs/300;
      ctx.fillStyle="#ffd68826";ctx.fillRect(x-15,y-75,145,150);
      ctx.strokeStyle="#ffe2a0";ctx.lineWidth=2;
      for(const offset of [38,78,118]){ctx.beginPath();ctx.moveTo(x+offset-16,y-70);ctx.quadraticCurveTo(x+offset+16,y,x+offset-16,y+70);ctx.stroke();}
      ctx.globalAlpha=1;
    }
    fill(ctx,"#292531",x-26,y-51,52,5);fill(ctx,"#a9dc9b",x-25,y-50,50*cart.hp/cart.maxHp,3);
    ctx.textAlign="center";ctx.font="bold 9px sans-serif";ctx.fillStyle="#ffe5ac";ctx.fillText("공성추",x,y-57);ctx.restore();
  }}];
}

function drawFortressObjectives(scenario, actors) {
  const mission=scenario?.mission;if(!mission||scenario.phase==="complete")return;
  ctx.save();ctx.textAlign="center";ctx.font="bold 9px sans-serif";
  if(scenario.stage===1||mission.seals.some(s=>s.pulseMs>0))for(const [i,seal] of mission.seals.entries()){
    const done=seal.progress>=240;
    if(seal.pulseMs>0){
      const growth=1-seal.pulseMs/1200;ctx.globalAlpha=seal.pulseMs/1200;
      ctx.strokeStyle="#ffe5a1";ctx.lineWidth=3;ctx.beginPath();ctx.ellipse(seal.x,seal.y,42+growth*60,25+growth*35,0,0,Math.PI*2);ctx.stroke();
      ctx.fillStyle="#fff0bd";ctx.fillText("봉인 해제 · 파티 공격력 +5%",seal.x,seal.y-55-growth*12);ctx.globalAlpha=1;
    }
    ctx.beginPath();ctx.ellipse(seal.x,seal.y,42,25,0,0,Math.PI*2);
    ctx.fillStyle=done?"#83e5c42b":"#dabfff26";ctx.fill();ctx.strokeStyle=done?"#92f1d5":"#d4b6fa";ctx.lineWidth=2;ctx.stroke();
    fill(ctx,done?"#9ee9cd":"#9481bd",seal.x-8,seal.y-28,16,28);fill(ctx,"#f2e4ff",seal.x-3,seal.y-24,6,9);
    fill(ctx,"#292531",seal.x-22,seal.y+13,44,5);fill(ctx,"#ceb2ff",seal.x-21,seal.y+14,42*seal.progress/240,3);
    ctx.fillStyle="#f3e6ff";ctx.fillText("봉인 "+(i+1)+(done?" · 해제":""),seal.x,seal.y-35);
  }
  for(const rescue of mission.rescues){
    const actor=actors.find(a=>a.id===rescue.id);if(!actor||actor.hp)continue;
    const y=actor.y-actor.elevation;
    ctx.beginPath();ctx.arc(actor.x,y-12,21,-Math.PI/2,-Math.PI/2+Math.PI*2*rescue.progress/90);
    ctx.strokeStyle="#a5ead7";ctx.lineWidth=3;ctx.stroke();
    ctx.fillStyle="#d0fff1";ctx.fillText(rescue.progress?"구조 중":"곁에서 3초간 멈춰 구조",actor.x,y-38);
  }
  ctx.restore();
}

function scenarioCompanionState(scenario,party,local,roomTick,readyAt,rescue) {
  const npc=party.find(a=>a.npc),solo=party.filter(a=>!a.npc).length===1;
  const wait=Math.max(0,Math.ceil((readyAt-roomTick)/30));
  return {
    visible:Boolean(scenario),
    disabled:!scenario||!solo||!local?.hp||["retry","complete"].includes(scenario?.phase)||(!npc?.hp&&wait>0),
    label:npc?.hp?"지원기사 NPC 해산":npc?"지원기사 다시 부르기":"지원기사 NPC 부르기",
    hint:!solo?"혼자 접속했을 때 아군 NPC를 부를 수 있습니다."
      :rescue&&rescue.id===local?.id?"지원기사가 구조 중입니다 · "+Math.round(rescue.progress/90*100)+"%"
      :!npc?.hp&&wait?"NPC 재합류까지 "+wait+"초"
      :npc?.hp?"전투와 목표를 돕습니다 · 다른 유저가 들어오면 물러납니다."
      :"지원기사가 동행합니다 · 쓰러지면 곁에서 구조해 줍니다.",
  };
}

function drawCompanionRescue(rescue,actors) {
  if(!rescue)return;
  const actor=actors.find(a=>a.id===rescue.id);if(!actor||actor.hp)return;
  ctx.save();ctx.beginPath();ctx.arc(actor.x,actor.y-actor.elevation-12,23,-Math.PI/2,-Math.PI/2+Math.PI*2*rescue.progress/90);
  ctx.strokeStyle="#a6d8ff";ctx.lineWidth=3;ctx.stroke();ctx.fillStyle="#d9efff";ctx.textAlign="center";ctx.font="bold 9px sans-serif";
  ctx.fillText("지원기사 구조 중",actor.x,actor.y-actor.elevation-43);ctx.restore();
}


function scenarioRetryMessage(scenario,roomTick) {
  const mission=scenario?.mission;
  const reason=mission?.cart?.hp===0?"공성추가 파괴되었습니다":"원정대가 모두 쓰러졌습니다";
  const seconds=mission?.retryAt==null?5:Math.max(0,Math.ceil((mission.retryAt-roomTick)/30));
  return reason+" · "+seconds+"초 후 현재 구간 재시작";
}

function onlineBattlePaused(world) {
  if(["retry","complete"].includes(world.scenario?.phase))return true;
  const party=Object.values(world.players??{});
  return world.roomTick!==undefined&&party.length>0&&party.every(a=>!a.hp);
}

function battleEndMessage(world,local,score,mode) {
  if(!world||!local)return "";
  const scenario=world.scenario;
  if(scenario?.phase==="retry")return scenarioRetryMessage(scenario,world.roomTick??world.tick);
  const allies=Object.values(world.players??{}).filter(a=>a.id!==local.id&&a.hp>0);
  let reason="쓰러졌습니다";
  if(!allies.length)reason+=" · 전원이 쓰러져 전투가 멈췄습니다";
  else if(allies.some(a=>a.npc))reason+=" · 아군 NPC가 전투와 구조를 계속합니다";
  else reason+=mode==="pvp"?" · 상대가 전투 중입니다":" · 동료가 전투를 계속합니다";
  const available=local.respawnsRemaining!==0;
  const canRescue=mode!=="pvp"&&(scenario?.id==="fortress"||allies.some(a=>a.npc));
  const instruction=available?"부활 버튼으로 다시 합류할 수 있습니다":allies.length&&canRescue?"동료의 구조를 기다려 주세요":"부활 횟수를 모두 사용했습니다";
  return [reason,instruction,score].filter(Boolean).join(" · ");
}

function drawGroundHazards(zones) {
  ctx.save();ctx.textAlign="center";ctx.font="bold 8px sans-serif";
  for(const zone of zones){
    if(zone.x+zone.width<camera.x||zone.x>camera.x+W||zone.y+zone.height<camera.y||zone.y>camera.y+H)continue;
    const damage=zone.kind==="damage",color=damage?"#ff8c89":"#9cc5ff";
    ctx.fillStyle=damage?"#ad354f55":"#5273c055";ctx.fillRect(zone.x,zone.y,zone.width,zone.height);
    ctx.strokeStyle=color;ctx.lineWidth=1.5;ctx.setLineDash([4,3]);ctx.strokeRect(zone.x+1,zone.y+1,zone.width-2,zone.height-2);ctx.setLineDash([]);
    ctx.fillStyle=color;
    for(let x=zone.x+12;x<zone.x+zone.width-8;x+=24){ctx.beginPath();
      if(damage){ctx.moveTo(x,zone.y+zone.height-9);ctx.lineTo(x+3,zone.y+zone.height-17);ctx.lineTo(x+6,zone.y+zone.height-9);ctx.closePath();ctx.fill();}
      else{ctx.moveTo(x,zone.y+zone.height-17);ctx.lineTo(x+4,zone.y+zone.height-12);ctx.lineTo(x+8,zone.y+zone.height-17);ctx.stroke();}}
    ctx.fillText(damage?"위험 지대":"감속 지대",zone.x+zone.width/2,zone.y+16);
    ctx.fillText(damage?"초당 HP -2":"속도 -35%",zone.x+zone.width/2,zone.y+29);
  }
  ctx.restore();
}
