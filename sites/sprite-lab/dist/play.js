const assetRoot = "assets/refined/";
const onlineMode = new URLSearchParams(location.search).get("online") === "1";
const canvas = document.querySelector("#play-map");
const display = canvas.getContext("2d", { alpha: false });
const backBuffer = document.createElement("canvas");
backBuffer.width = canvas.width;
backBuffer.height = canvas.height;
const ctx = backBuffer.getContext("2d", { alpha: false });
const roleList = document.querySelector("#play-roles");
const notice = document.querySelector("#play-load");
const collisionToggle = document.querySelector("#play-boxes");
const directionButtons = Array.from(document.querySelectorAll("[data-direction]"));
const attackButtons = Array.from(document.querySelectorAll("[data-action]"));
const potionBar = document.querySelector(".potion-bar");
const potionButtons = Array.from(document.querySelectorAll("[data-potion-slot]"));
const potionFeedback = document.querySelector("#online-item-feedback");
let localPotionFeedbackTime = 0;
const W = canvas.width;
const H = canvas.height;
const camera = { x: 0, y: 0 };

const cardinalVectors = { north: [0, -1], south: [0, 1], west: [-1, 0], east: [1, 0] };
const diagonal = Math.SQRT1_2;
const playerAttackSpread = Object.freeze({ reach: 1.18, angle: Math.PI / 4, sideOpacity: .74 });
const practiceAttackRangeScale = .85;
const vectors = { ...cardinalVectors, northeast: [diagonal, -diagonal], northwest: [-diagonal, -diagonal],
  southeast: [diagonal, diagonal], southwest: [-diagonal, diagonal] };
const attackDirections = Object.keys(vectors);
const attackDirectionOrder = Object.fromEntries(attackDirections.map(preferred =>
  [preferred, [preferred, ...attackDirections.filter(direction => direction !== preferred)]]));
const field = { left: 18, top: 48, right: W - 18, bottom: H - 15 };
let obstacles = [
  { x: 319, y: 90, width: 36, height: 24, art: "planter" },
  { x: 188, y: 113, width: 56, height: 23, art: "fountain" },
  { x: 81, y: 162, width: 36, height: 22, art: "crates" },
];
const practiceTargets = [{ x: 274, y: 211, flash: 0 }, { x: 146, y: 202, flash: 0 }];
let targets = practiceTargets;
let arenaObstacles = obstacles;
let arenaHazards=[];
let openGates = 0;
let scenery = makeScenery();

function makeScenery(theme) {
  return [
    ...obstacles.filter(prop => !wildsObstacle(prop)).map(prop => Object.hasOwn(scenerySprites, prop.art)
      ? natureProp(prop.art, prop.x + prop.width / 2, prop.y + prop.height, prop.art === "oak" ? .93 : .82, false, theme)
      : { x: prop.x, y: prop.y, width: prop.width, depth: prop.y + prop.height, draw: () => paintProp(prop) }),
    ...targets.map(target => ({ x: target.x - 14, y: target.y - 32, width: 28, depth: target.y,
      draw: () => paintTarget(target) })),
  ].sort((a, b) => a.depth - b.depth);
}

function fill(surface, color, x, y, width, height) {
  surface.fillStyle = color;
  surface.fillRect(x, y, width, height);
}

const terrainPalettes = {
  garden: {
    ground: ["#304637", "#354b38", "#354836", "#324835"], flecks: ["#445a41", "#506647"],
    edge: "#293c31", trim: "#777b59", grout: "#546047", stones: ["#7d7c60", "#77785d", "#828164", "#747760"],
    shine: "#909074", chips: "#666d58", wall: ["#1e302a", "#526054", "#6e7863", "#3a5243"],
  },
  quarry: {
    ground: ["#67503b", "#70583f", "#6b523b", "#765b41"], flecks: ["#896a48", "#9b7850"],
    edge: "#4a3b31", trim: "#a17b52", grout: "#7c6049", stones: ["#be9769", "#ba9264", "#c09b70", "#b58b60"],
    shine: "#d4ab79", chips: "#98764f", wall: ["#382d28", "#8c6247", "#b0845d", "#694d3b"],
  },
  marsh: {
    ground: ["#2e403e", "#304544", "#334947", "#364846"], flecks: ["#415e58", "#666675"],
    edge: "#273a3a", grout: "#485a56", stones: ["#637772", "#60756f", "#6c7d76", "#6b7480"],
  },
  glacier: {
    ground: ["#879eb2", "#91a9bc", "#8aa4b8", "#91acbf"], flecks: ["#adc1ce", "#668ba7"],
    edge: "#56758e", grout: "#688ba3", stones: ["#b3cbdb", "#a0bdcf", "#bcd3df", "#9ab6cb"],
  },
  ruins: {
    ground: ["#303745", "#353d4b", "#343a48", "#39414e"], flecks: ["#454d5c", "#566075"],
    edge: "#252d3b", trim: "#687582", grout: "#505966", stones: ["#6c7b89", "#647382", "#758291", "#687586"],
    shine: "#8799a3", chips: "#566371", wall: ["#202634", "#4d5869", "#69798a", "#3b4655"],
  },
};

terrainPalettes.eclipse = {
  ...terrainPalettes.ruins,
  ground: ["#272539", "#2d2a3e", "#302b40", "#292637"],
  flecks: ["#4f405d", "#7e6279"], edge: "#211f30",
  stones: ["#6d6278", "#70677b", "#7e7188", "#62586d"],
  shine: "#a18caa", trim: "#8e7a79", grout: "#4b4157",
};

function makeTerrain(layout = {}) {
  const { seed: layoutSeed = 0, theme = "garden", width: mapWidth = W, height: mapHeight = H,
    floor = [{ x: 122, y: 52, width: W - 237, height: H - 77 }] } = layout;
  const palette = terrainPalettes[theme] ?? terrainPalettes.garden;
  const art = document.createElement("canvas");
  art.width = mapWidth;
  art.height = mapHeight;
  const ground = art.getContext("2d");
  for (let y = 0; y < mapHeight; y += 12) {
    for (let x = 0; x < mapWidth; x += 12) {
      const surface = mapWidth > W ? (x < 472 ? terrainPalettes.garden : x < 936 ? terrainPalettes.quarry : palette) : palette;
      const seed = x * 17 + y * 23 + x * y * 5 + (layoutSeed % 127);
      fill(ground, surface.ground[Math.floor(seed / 7) % surface.ground.length], x, y, 12, 12);
      if (seed % 7 < 2) {
        fill(ground, surface.flecks[0], x + 3, y + 8, 3, 1);
        fill(ground, surface.flecks[1], x + 4, y + 6, 1, 2);
      }
    }
  }

  for (const { x: left, y: top, width, height } of floor) {
    const right = left + width - 4;
    const bottom = top + height - 4;
    fill(ground, palette.edge, left - 4, top + 1, width + 8, height + 3);
    fill(ground, palette.trim, left, top, width, height);
    fill(ground, palette.grout, left + 4, top + 4, width - 8, height - 8);
    for (let y = top + 6, row = 0; y < bottom; y += 12, row += 1) {
      const tileHeight = Math.min(bottom - y, 11);
      for (let x = left + 6; x < right; x += 15) {
        const tileWidth = Math.min(right - x, 14);
        const stone = palette.stones[(row * 7 + Math.floor(x / 15) * 3) % palette.stones.length];
        fill(ground, stone, x, y, tileWidth, tileHeight);
        fill(ground, palette.shine, x + 1, y + 1, Math.max(0, tileWidth - 3), 1);
        if (tileWidth >= 5 && tileHeight > 8 && (x + y) % 5 === 0) fill(ground, palette.chips, x + 2, y + 8, 3, 1);
      }
    }
  }

  for (let x = 8; x < mapWidth - 8; x += 16) {
    fill(ground, palette.wall[0], x, 26, 15, 13);
    fill(ground, palette.wall[1], x, 21, 15, 10);
    fill(ground, palette.wall[2], x + 1, 21, 13, 2);
    fill(ground, palette.wall[3], x + 1, 32, 13, 4);
  }

  if (theme !== "garden") return art;
  for (const [x, y] of [[34, 68], [59, 105], [371, 75], [386, 153], [45, 218], [380, 211],
    [W - 57, 105], [W - 52, H - 54], [104, H - 34]]) {
    fill(ground, "#263d32", x, y + 4, 19, 6);
    fill(ground, "#425f45", x + 2, y, 15, 6);
    fill(ground, "#537353", x + 5, y - 2, 9, 4);
    fill(ground, "#7a8c60", x + 6, y, 2, 2);
    fill(ground, "#556847", x + 13, y + 3, 2, 1);
  }

  for (const [x, y] of [[79, 65], [59, 182], [352, 183], [379, 121], [106, 129], [349, 231]]) {
    fill(ground, "#5c7351", x + 2, y, 1, 4);
    fill(ground, "#b6a86f", x + 1, y - 1, 3, 2);
  }
  return art;
}

let terrain = makeTerrain();

function installArena(layout, mode = "survival") {
  const scenario = mode === "scenario";
  arenaObstacles = layout.obstacles;
  arenaHazards=scenario?(layout.hazards??[]):[];
  terrain = scenario ? new ScenarioTerrain(layout) : makeTerrain(layout);
  field.right = terrain.width - 18;
  field.bottom = terrain.height - 15;
  targets = mode === "survival" ? practiceTargets : [];
  openGates = -1;
  setOpenGates(0);
  if (!onlineMode) rebuildNavigation();
}

function setOpenGates(stage) {
  if (stage === openGates) return;
  openGates = stage;
  obstacles = arenaObstacles.filter(prop => !prop.gate || prop.gate > stage);
  scenery = makeScenery(terrain.theme);
}

function paintProp(prop) {
  const { x, y, width, height, art } = prop;
  if (art === "wall" || art === "gate") {
    const gate = art === "gate";
    fill(ctx, "#1e272e", x - 2, y, width + 4, height);
    fill(ctx, gate ? "#242232" : "#494b54", x + 2, y, width - 4, height);
    if (gate) {
      for (let bar = x + 6; bar < x + width - 4; bar += 7) {
        fill(ctx, "#ad8159", bar, y + 2, 3, height - 4);
      }
      fill(ctx, "#d39d62", x + 2, y + height / 2 - 3, width - 4, 6);
    } else {
      const start = y + 2 + 13 * Math.max(0, Math.floor((camera.y - y - 2) / 13));
      for (let stone = start; stone < Math.min(y + height, camera.y + H + 5); stone += 13) {
        fill(ctx, "#71747c", x + 3, stone, width - 6, Math.min(2, y + height - stone));
        fill(ctx, "#32353d", x + 16 + (stone % 2) * 5, stone, 1, Math.min(11, y + height - stone));
      }
    }
    return;
  }
  fill(ctx, "#232f2c", x - 2, y + height - 3, width + 4, 7);
  if (art === "fountain") {
    fill(ctx, "#3e4a45", x, y - 5, width, height + 5);
    fill(ctx, "#a6a28a", x + 2, y - 8, width - 4, height + 4);
    fill(ctx, "#6a7166", x, y + height - 6, width, 6);
    fill(ctx, "#4b6671", x + 5, y - 5, width - 10, height - 4);
    fill(ctx, "#578798", x + 7, y - 3, width - 14, height - 7);
    fill(ctx, "#9cc3b7", x + 10, y + 2, 12, 1);
    fill(ctx, "#9cc3b7", x + 32, y + 7, 11, 1);
    fill(ctx, "#425665", x + 23, y - 6, 10, 12);
    fill(ctx, "#9a9d8b", x + 24, y - 12, 8, 10);
    fill(ctx, "#c0c2a8", x + 25, y - 13, 6, 2);
  } else if (art === "crates") {
    for (let i = 0; i < 2; i += 1) {
      const left = x + i * 18;
      const top = y - (i === 0 ? 6 : 1);
      fill(ctx, "#49382f", left, top, 18, y + height - top);
      fill(ctx, "#9c7347", left + 1, top + 1, 16, 9);
      fill(ctx, "#715338", left + 2, top + 11, 14, y + height - top - 13);
      fill(ctx, "#b88c52", left + 2, top + 2, 13, 2);
      fill(ctx, "#a47947", left + 6, top + 11, 2, y + height - top - 13);
    }
  } else {
    fill(ctx, "#586255", x, y - 4, width, height + 4);
    fill(ctx, "#93937a", x + 1, y - 6, width - 2, 19);
    fill(ctx, "#354b36", x + 4, y - 3, width - 8, 13);
    fill(ctx, "#536d43", x + 5, y - 7, width - 10, 12);
    for (let i = 0; i < 3; i += 1) {
      fill(ctx, "#d29978", x + 8 + i * 8, y - 6 + i % 2, 3, 3);
      fill(ctx, "#e5b591", x + 9 + i * 8, y - 7 + i % 2, 1, 1);
    }
  }
}

function targetBox(target) {
  return { x: target.x - 10, y: target.y - 29, width: 20, height: 26 };
}

function paintTarget({ x, y, flash }) {
  const tint = flash > 0;
  const shake = tint ? (Math.floor(flash / 26) % 2 ? 2 : -2) : 0;
  const center = x + shake;
  fill(ctx, "#26312c", x - 11, y - 4, 22, 6);
  fill(ctx, "#6d5541", x - 8, y - 5, 16, 4);
  fill(ctx, "#594137", center - 2, y - 26, 4, 23);
  fill(ctx, "#3e362c", center - 11, y - 27, 22, 19);
  fill(ctx, "#3e362c", center - 8, y - 30, 16, 25);
  fill(ctx, tint ? "#f9dda0" : "#b88f58", center - 9, y - 26, 18, 17);
  fill(ctx, tint ? "#fff0ba" : "#d2ad72", center - 7, y - 28, 14, 20);
  fill(ctx, tint ? "#fff9d0" : "#945e43", center - 5, y - 24, 10, 11);
  fill(ctx, tint ? "#ffffff" : "#e1bd82", center - 2, y - 21, 4, 5);
  if (tint) {
    fill(ctx, "#fff1b3", center - 12, y - 29, 4, 2);
    fill(ctx, "#ffce74", center + 10, y - 32, 3, 4);
    fill(ctx, "#ffe3a7", center + 12, y - 12, 4, 1);
  }
}

const profiles = {
  assassin: {str:7,int:2,luck:10,speed:106,mp:68,armor:1,ward:1,attack:1,ultimate:2,[ACTION.SHADOW_DANCE]:1.3},
  guardian: {str:5,int:2,luck:3,speed:72,mp:80,armor:5,ward:3,attack:1,ultimate:1.6,[ACTION.AEGIS]:1.2},
  summoner: {str:2,int:5,luck:5,speed:84,mp:120,armor:1,ward:3,attack:1,ultimate:1,[ACTION.SPIRIT_LEGION]:1.4},
  archer: {str:6,int:2,luck:7,speed:92,mp:80,armor:1,ward:2,attack:1,ultimate:2,[ACTION.ARROW_RAIN]:1.3},
  swordsman: { str: 6, int: 2, luck: 5, speed: 83, mp: 72, armor: 2, ward: 2, attack: 1, ultimate: swordsmanSkillMultipliers[ACTION.ULTIMATE],
    [ACTION.WHIRLWIND]: swordsmanSkillMultipliers[ACTION.WHIRLWIND], [ACTION.DASH_ATTACK]: 1.2, [ACTION.AIR_ATTACK]: 1.25 },
  mage: { str: 2, int: 4, luck: 6, speed: 80, mp: 112, armor: 1, ward: 3, attack: 1, ultimate: 3, [ACTION.GRAVITY_WELL]: 2 },
  monk: { str: 7, int: 2, luck: 8, speed: 87, mp: 64, armor: 2, ward: 1, attack: 1, ultimate: 3, [ACTION.THUNDER_SLAM]: 1.3 },
  saint: { str: 5, int: 5, luck: 4, speed: 81, mp: 96, armor: 3, ward: 4, attack: 1, ultimate: 3, [ACTION.SANCTUARY]: 1.8 },
};
const maxPlayerHP = 200;
let activeCharacter;
let practiceSettings = {
  combat: { criticalPerLuck: .5, criticalCap: 15, evasionPerLuck: .5, evasionCap: 50 },
  drops: { survival: 20, elite: 45, boss: 100 },
  waveWeights: [1, 3, 5, 7, 9, 11, 13, 15],
  timings: { waveSeconds: 10, stormSeconds: combatPacing.stormDropInterval / 1000,
    growthDurationSeconds: combatPacing.attackGrowthDuration / 1000,
    growthCooldownSeconds: combatPacing.attackGrowthDropCooldown / 1000 },
};

const maxEnemyHP = 14;
const recoveryPerSecond = 10;
const cooldowns = Object.fromEntries(
  Array.from(actionBehaviors.values()).filter(action => action.cooldown > 0).map(action => [action.id, 0]),
);
const spawn = { x: 216, y: 211 };
const enemySpawns = [{ x: 319, y: 164 }, { x: 114, y: 119 }, { x: 270, y: 79 }];
const mpRecoveryPerSecond = 7;
const collisionCellSize = 16;
const collisionGridThreshold = 16;
const compactHealthBarThreshold = 64;
const nearbyHealthBarRadius = 72;
const enemyBodyReach = { left: 0, top: 0, right: 0, bottom: 0 };
const keys = new Map();
const touches = new Map();
const sheets = new Map();
const loadingSheets = new Map();
const maskCanvas = document.createElement("canvas");
const maskContext = maskCanvas.getContext("2d", { willReadFrequently: true });
const frameMasks = new Map();
const effectLayouts = new WeakMap();
const actorBitmaps = new WeakMap();
const enemyAttackBounds = new Map();
const contactAlpha = 80;
const multipliers = new Map();
const healthViews = new Map();
const healthPanel = document.querySelector("#battle-health");
const enemyCount = document.querySelector("#enemy-count");
const waveStatus = document.querySelector("#battle-wave");
const nextReinforcement = document.querySelector("#next-reinforcement");
const stormPickupStatus = document.querySelector("#storm-pickup-status");
const stormPickups = new StormPickups(combatPacing.stormDropInterval);
const recoveryStatus = document.querySelector("#recovery-status");
const recoveryPickupStatus = document.querySelector("#recovery-pickup-status");
const recoveryPickups = new RecoveryPickups();
const attackGrowthStatus = document.querySelector("#attack-growth-status");
const attackGrowth = new AttackGrowthPickup(combatPacing.attackGrowthDuration, combatPacing.attackGrowthDropCooldown);
const attackFeedback = document.querySelector("#play-attack-feedback");
const comboFeedback = document.querySelector("#play-combo");
const playerCombo = new AttackCombo();
const battleEnd = document.querySelector("#battle-end");
const pausePanel = document.querySelector("#play-paused");
const upgradePanel = document.querySelector("#battle-upgrade");
const upgradeOptions = document.querySelector("#upgrade-options");
const audioButton = document.querySelector("#play-sound");
const combatAudio = new CombatAudio();
const pauseButton = document.querySelector("#play-pause");
const resumeButton = document.querySelector("#play-resume");
const jumpButton = document.querySelector("#play-jump");
const swordCombos = document.querySelector("#sword-combos");
const motionPreference = window.matchMedia("(prefers-reduced-motion: reduce)");
const growthPanel = document.querySelector("#battle-growth");
const mpGauge = document.querySelector("#battle-mp-gauge");
const mpCount = document.querySelector("#battle-mp-count");
const multiplierInputs = {
  attack: document.querySelector("#basic-multiplier"),
  ultimate: document.querySelector("#ultimate-multiplier"),
};
const player = createActor(null, spawn, maxPlayerHP);
let enemies = [];
let onlineBattle;
let enemyCollisionGrid;
let order = 0;
let kit;
let savedBoxes = {};
let storageKey;
let previousTime;
let lastTap;
let result;
let untilReinforcement;
let paused = false;
let hitStop = 0;
let shake = 0;
let damageNumbers = [];
let projectiles = [];
let bursts = [];
let pendingAttack;
let recovery = 0;
let wave = 0;
let defeats = 0;
let bossDefeats = 0;
let upgradeRewards = 0;
let upgrades = {};

const roleUpgrades = {
  assassin: ["그림자 수련", "기본 공격 위력 20% 증가", "basic"],
  guardian: ["방패 수련", "기본 공격 위력 20% 증가", "basic"],
  summoner: ["마력 수련", "기본 공격 위력 20% 증가", "basic"],
  archer: ["쏟아지는 화살", "화살비 범위 12% 증가", "rain"],
  swordsman: ["회전 가속", "휠윈드 쿨타임 15% 감소", "whirlwind"],
  mage: ["중력 증폭", "중력 우물 흡인력 35% 증가", "pull"],
  monk: ["폭풍 확장", "천둥 강타 범위 18% 증가", "thunder"],
  saint: ["성역의 축복", "성역 HP 회복량 6 증가", "sanctuary"],
};

function loadSheet(path) {
  if (sheets.has(path)) return Promise.resolve(true);
  if (loadingSheets.has(path)) return loadingSheets.get(path);
  const image = new Image();
  image.src = assetRoot + path;
  const loading = image.decode().then(() => {
    sheets.set(path, image);
    return true;
  }).catch(error => {
    console.warn("Could not load sprite sheet", path, error);
    return false;
  }).finally(() => loadingSheets.delete(path));
  loadingSheets.set(path, loading);
  return loading;
}

function loadClip(clip) {
  return Promise.all([clip.sheet, clip.fxSheet, clip.risingJumpSheet].filter(Boolean).map(loadSheet)).then(values => values.every(Boolean));
}

function requiredClips(actor, motion, direction) {
  const main = clipFor(actor, motion, direction);
  return characterCombat[actor.role].action(motion).projectile && motion === ACTION.ULTIMATE
    ? [main, clipFor(actor, ACTION.ATTACK, direction)] : [main];
}

function castReady(clips) {
  return clips.every(clip => sheets.has(clip.sheet) && (!clip.fxSheet || sheets.has(clip.fxSheet))
    && (!clip.risingJumpSheet || sheets.has(clip.risingJumpSheet)));
}

function createActor(role, position, maxHP) {
  const maxMP = profiles[role]?.mp ?? 0;
  return {
    role, ...position, maxHP, hp: maxHP, maxMP, mp: maxMP, stats: null, growthRank: 0,
    direction: "south", encounter: null, knockbackImmune: false, pattern: 0, palette: defaultPalette,
    motion: ACTION.IDLE, pose: 0, time: 0, flash: 0, immune: 0, impact: null, retire: 0, lastHitChain: null, basicHits: 0, protectionMs: 0,
    sequence: null, readyIn: 0, recoveryIn: 0, repathIn: 0, waypoint: null, air: null, elevation: 0, shove: null,
  };
}

function readSavedBoxes() {
  try {
    savedBoxes = JSON.parse(localStorage.getItem(storageKey) ?? "{}") ?? {};
  } catch {
    savedBoxes = {};
  }
}

function clipFor(actor, motion = actor.motion, direction = actor.direction) {
  const sourceDirection = spriteDirection(direction);
  const actions = kit.classes[actor.role].directions[sourceDirection].actions;
  return encounterActions.get(motion)?.clip(actions) ?? characterCombat[actor.role].clip(actions, motion, sourceDirection, actor.role);
}

function frameBox(actor, motion, direction, pose, kind) {
  const fallback = clipFor(actor, motion, direction).frames[pose].boxes[kind];
  const local = !onlineMode && actor === player && savedBoxes[[actor.role, direction, motion, pose].join("/")];
  const override = local && Object.hasOwn(local, kind) ? local : !onlineMode && actor === player
    && savedBoxes[[actor.role, spriteDirection(direction), motion, pose].join("/")];
  if (!override || !Object.hasOwn(override, kind)) return fallback;
  const box = override[kind];
  if (box === null) return null;
  if (!box || ![box.x, box.y, box.width, box.height].every(Number.isFinite) || box.width <= 0 || box.height <= 0) {
    return fallback;
  }
  const scale = kit.canvas.width / (kit.collision.storageCanvasWidth ?? kit.canvas.width);
  return {
    x: Math.round(box.x * scale), y: Math.round(box.y * scale),
    width: Math.max(1, Math.round(box.width * scale)),
    height: Math.max(1, Math.round(box.height * scale)),
  };
}

function worldBox(actor, box) {
  return box && { ...box, x: actor.x + box.x, y: actor.y + box.y };
}

function currentBox(actor, kind) {
  const step = comboSteps.get(actor.motion);
  if (kind === "hitbox" && (diagonalFacing[actor.direction] || step?.dash || step?.air)) {
    const effect = attackEffect(actor);
    return effect?.active ? effect.bounds : null;
  }
  const box = worldBox(actor, frameBox(actor, actor.motion, actor.direction, actor.pose, kind));
  if (box && kind === "hurtbox") box.y -= Math.round(actor.elevation);
  return box;
}

function outlineBox(box, color, shade = "") {
  if (!box) return;
  const x = Math.round(box.x);
  const y = Math.round(box.y);
  if (shade) fill(ctx, shade, x, y, box.width, box.height);
  ctx.strokeStyle = color;
  ctx.strokeRect(x + .5, y + .5, box.width, box.height);
}

function spriteLean(direction) {
  return diagonalFacing[direction]?.lean ?? 0;
}

function drawSheet(path, pose, x, y, actor) {
  const { width, height, origin: [ox, oy] } = kit.canvas;
  const lean = spriteLean(actor.direction);
  const source = sheets.get(path);
  let cached = actorBitmaps.get(actor);
  if (!cached || cached.path !== path || cached.source !== source || cached.palette !== actor.palette || cached.role !== actor.role) {
    cached = { path, source, palette: actor.palette, role: actor.role,
      bitmap: spritePalettes.bitmap(path, source, actor.role, actor.palette) };
    actorBitmaps.set(actor, cached);
  }
  const bitmap = cached.bitmap;
  if (!lean) {
    ctx.drawImage(bitmap, pose * width, 0, width, height, x - ox, y - oy, width, height);
    return;
  }
  ctx.save();
  ctx.transform(1, 0, lean, 1, x, y);
  ctx.drawImage(bitmap, pose * width, 0, width, height, -ox, -oy, width, height);
  ctx.restore();
}

function risingSlashFrame(clip, pose) {
  const path = "rising-slash/" + clip.sheet;
  if (!sheets.has(clip.risingJumpSheet)) {
    loadSheet(clip.risingJumpSheet);
    return null;
  }
  if (!sheets.has(clip.sheet)) return null;
  if (!sheets.has(path)) {
    const { width, height } = kit.canvas;
    const atlas = document.createElement("canvas");
    atlas.width = width * clip.frames.length;
    atlas.height = height;
    const paint = atlas.getContext("2d");
    paint.imageSmoothingEnabled = false;
    for (const [index, frame] of clip.frames.entries()) {
      if (index !== 1 && index !== 2) {
        paint.drawImage(sheets.get(clip.sheet), frame.spritePose * width, 0, width, height,
          index * width, 0, width, height);
        continue;
      }
      // Use the entire airborne silhouette, then pose the sword arm above the head.
      paint.drawImage(sheets.get(clip.risingJumpSheet), index * width, 0, width, height,
        index * width, 0, width, height);
      paint.save();
      paint.translate(index * width, 0);
      paint.scale(width / 64, height / 64);
      if (clip.risingFacing === "west" || clip.risingFacing === "north") {
        paint.translate(64, 0);
        paint.scale(-1, 1);
      }
      paint.fillStyle = "#30242e";
      paint.fillRect(38, 33, 7, 5);
      paint.fillRect(42, 29, 6, 8);
      paint.fillRect(45, 23, 4, 10);
      paint.fillStyle = "#9b643e";
      paint.fillRect(39, 34, 5, 3);
      paint.fillRect(43, 30, 4, 6);
      paint.fillStyle = "#d5a46a";
      paint.fillRect(46, 24, 2, 8);
      paint.fillRect(45, 22, 4, 5);
      if (clip.risingStyle === "fist") {
        paint.fillStyle = "#543526";
        paint.fillRect(43, 16, 10, 11);
        paint.fillStyle = "#e7b77d";
        paint.fillRect(44, 17, 8, 8);
        paint.fillStyle = "#fff0b5";
        paint.fillRect(44, 17, 7, 2);
        paint.fillStyle = "#a76d42";
        paint.fillRect(46, 20, 1, 4);
        paint.fillRect(49, 20, 1, 4);
      } else {
        paint.fillStyle = "#493a40";
        paint.fillRect(46, 19, 2, 6);
        paint.fillRect(43, 20, 8, 3);
        paint.fillStyle = "#e6be65";
        paint.fillRect(43, 20, 8, 1);
        paint.fillStyle = "#526579";
        paint.fillRect(45, 5, 4, 15);
        paint.fillStyle = "#c8e0eb";
        paint.fillRect(46, 5, 2, 15);
        paint.fillStyle = "#f4fcff";
        paint.fillRect(46, 4, 1, 14);
      }
      paint.restore();
    }
    sheets.set(path, atlas);
  }
  return { sheet: path, pose };
}

function visibleFrame(actor) {
  const clip = clipFor(actor);
  if (clip.risingJumpSheet) {
    const airborne = risingSlashFrame(clip, actor.pose);
    if (airborne) return airborne;
  }
  if (sheets.has(clip.sheet)) return { sheet: clip.sheet, pose: clip.frames[actor.pose].spritePose ?? actor.pose };
  loadSheet(clip.sheet);
  const resting = clipFor(actor, ACTION.IDLE, actor.direction);
  if (sheets.has(resting.sheet)) return { sheet: resting.sheet, pose: 0 };
  return { sheet: clipFor(actor, ACTION.IDLE, "south").sheet, pose: 0 };
}

function frameMask(path, pose) {
  const key = path + ":" + pose;
  if (frameMasks.has(key)) return frameMasks.get(key);
  const { width, height } = kit.canvas;
  maskContext.clearRect(0, 0, width, height);
  maskContext.drawImage(sheets.get(path), pose * width, 0, width, height, 0, 0, width, height);
  const data = maskContext.getImageData(0, 0, width, height).data;
  let left = width;
  let right = 0;
  let top = height;
  let bottom = 0;
  let solid = false;
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const alpha = data[(y * width + x) * 4 + 3];
      if (alpha === 0) continue;
      left = Math.min(left, x);
      right = Math.max(right, x + 1);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y + 1);
      if (alpha >= contactAlpha) solid = true;
    }
  }
  const mask = { data, solid, bounds: right > left ? { x: left, y: top, width: right - left, height: bottom - top } : null };
  frameMasks.set(key, mask);
  return mask;
}

function effectLayout(clip) {
  let path = clip.fxSheet;
  if (clip.comboFx) {
    path = "combo-fx/" + clip.comboFx.role + "/" + clip.comboFx.style;
    if (!sheets.has(path)) sheets.set(path, makeComboEffect(clip.comboFx, kit.canvas));
  }
  if (!path || !sheets.has(path)) return undefined;
  if (!effectLayouts.has(clip)) {
    const frames = clip.frames.flatMap((frame, pose) => frame.fx && frame.boxes.hitbox ? [{ pose, box: frame.boxes.hitbox }] : []);
    frames.sort((a, b) => b.box.width * b.box.height - a.box.width * a.box.height);
    const peak = frames[0];
    effectLayouts.set(clip, peak && { ...peak, path, mask: frameMask(path, peak.pose) });
  }
  return effectLayouts.get(clip);
}

function rotatePoint(x, y, angle, pivotX, pivotY) {
  if (!angle) return { x, y };
  const sin = Math.sin(angle);
  const cos = Math.cos(angle);
  return { x: pivotX + (x - pivotX) * cos - (y - pivotY) * sin,
    y: pivotY + (x - pivotX) * sin + (y - pivotY) * cos };
}

function orientEffect(effect, angle, pivotX, pivotY) {
  if (!angle) return effect;
  const layout = effect.bounds;
  const mid = rotatePoint(layout.x + layout.width / 2, layout.y + layout.height / 2, angle, pivotX, pivotY);
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const width = layout.width * Math.abs(cos) + layout.height * Math.abs(sin);
  const height = layout.width * Math.abs(sin) + layout.height * Math.abs(cos);
  return { ...effect, layout, angle, pivotX, pivotY, cos, sin,
    bounds: { x: mid.x - width / 2, y: mid.y - height / 2, width, height } };
}

function attackRangeScale(actor) {
  return actor === player || actor.onlinePeer
    ? onlineBattle?.playerAttackRangeScale ?? practiceAttackRangeScale
    : 1;
}

function attackEffect(actor, motion = actor.motion, direction = actor.direction, pose = actor.pose) {
  if (!isAttack(motion)) return null;
  const clip = clipFor(actor, motion, direction);
  const peak = effectLayout(clip);
  if (!peak?.mask.bounds) return null;
  const active = frameBox(actor, motion, direction, pose, "hitbox");
  let source = clip.frames[pose].fx ? frameMask(peak.path, pose) : null;
  let sourcePose = pose;
  if (active && !source?.solid) {
    source = peak.mask;
    sourcePose = peak.pose;
  }
  if (!source?.bounds) return null;
  let box = active;
  if (!box) {
    const width = Math.max(1, Math.round(peak.box.width * Math.min(1, source.bounds.width / peak.mask.bounds.width)));
    const height = Math.max(1, Math.round(peak.box.height * Math.min(1, source.bounds.height / peak.mask.bounds.height)));
    box = { x: peak.box.x + Math.round((peak.box.width - width) / 2),
      y: peak.box.y + Math.round((peak.box.height - height) / 2), width, height };
  }
  const air = comboSteps.get(motion)?.air;
  const lift = Math.round(attackElevation(actor,air));
  const [dx, dy] = cardinalVectors[spriteDirection(direction)];
  const playerOwned = actor === player || actor.onlinePeer;
  const basic = comboSteps.has(motion);
  const baseReach = playerOwned && !air && motion !== ACTION.WHIRLWIND ? playerAttackSpread.reach : 1;
  const reach = baseReach * (playerOwned && basic && !air ? onlineBattle?.basicReachScale ?? 1 : 1);
  const baseHeight = box.height + (air ? lift : 0);
  const width = box.width * (dx ? reach : 1);
  const height = baseHeight * (dy ? reach : 1);
  const scale = (air ? 1 : actor.surgeScale ?? 1) * attackRangeScale(actor);
  const pivotX = Math.round(actor.x);
  const pivotY = Math.round(actor.y) - lift - 15;
  const effect = { path: peak.path, source, sourcePose, active: Boolean(active),
    bounds: { x: pivotX + (box.x + (dx < 0 ? box.width - width : 0)) * scale,
      y: pivotY + (box.y + 15 + (dy < 0 ? baseHeight - height : 0)) * scale,
      width: width * scale, height: height * scale } };
  const angle = motion === ACTION.WHIRLWIND ? 0 : diagonalFacing[direction]?.angle;
  return orientEffect(effect, angle, pivotX, pivotY);
}

function attackEffects(actor) {
  const forward = attackEffect(actor);
  if (!forward) return [];
  if ((actor !== player && !actor.onlinePeer) || !actor.sequence?.cast?.spread || actor.motion === ACTION.WHIRLWIND) return [forward];
  const pivotX = Math.round(actor.x);
  const pivotY = Math.round(actor.y) - Math.round(actor.elevation) - 15;
  const side = { path: forward.path, source: forward.source, sourcePose: forward.sourcePose, active: forward.active,
    bounds: forward.layout ?? forward.bounds, opacity: playerAttackSpread.sideOpacity };
  const angle = forward.angle ?? 0;
  const offset = playerAttackSpread.angle;
  return [forward, orientEffect(side, angle - offset, pivotX, pivotY), orientEffect(side, angle + offset, pivotX, pivotY)];
}

function contactPoint(effect, hurt, victim) {
  if (!effect?.active || !hurt || !overlaps(effect.bounds, hurt)) return null;
  const { width, height, origin: [ox, oy] } = kit.canvas;
  const shown = victim && visibleFrame(victim);
  const sprite = shown ? frameMask(shown.sheet, shown.pose) : null;
  if (victim && !sprite.bounds) return null;
  const vx = victim ? Math.round(victim.x) - ox : 0;
  const vy = victim ? Math.round(victim.y) - Math.round(victim.elevation) - oy : 0;
  const { bounds, source } = effect;
  const layout = effect.layout ?? bounds;
  const lean = victim ? spriteLean(victim.direction) : 0;
  const leanPadding = Math.ceil(Math.abs(lean) * height);
  const minAlpha = contactAlpha / (effect.opacity ?? 1);
  const sx = source.bounds.x;
  const sy = source.bounds.y;
  const left = Math.max(bounds.x, hurt.x, sprite ? vx + sprite.bounds.x - leanPadding : -Infinity);
  const top = Math.max(bounds.y, hurt.y, sprite ? vy + sprite.bounds.y : -Infinity);
  const right = Math.min(bounds.x + bounds.width, hurt.x + hurt.width, sprite ? vx + sprite.bounds.x + sprite.bounds.width + leanPadding : Infinity);
  const bottom = Math.min(bounds.y + bounds.height, hurt.y + hurt.height, sprite ? vy + sprite.bounds.y + sprite.bounds.height : Infinity);
  for (let y = Math.ceil(top - .5); y + .5 < bottom; y += 1) {
    const victimRow = y - vy;
    const shear = (victimRow + .5 - oy) * lean;
    for (let x = Math.ceil(left - .5); x + .5 < right; x += 1) {
      let px = x + .5;
      let py = y + .5;
      if (effect.angle) {
        const dx = px - effect.pivotX;
        const dy = py - effect.pivotY;
        px = effect.pivotX + dx * effect.cos + dy * effect.sin;
        py = effect.pivotY - dx * effect.sin + dy * effect.cos;
        if (px < layout.x || px >= layout.x + layout.width || py < layout.y || py >= layout.y + layout.height) continue;
      }
      const row = sy + Math.floor((py - layout.y) * source.bounds.height / layout.height);
      const column = sx + Math.floor((px - layout.x) * source.bounds.width / layout.width);
      if (!effect.filled && source.data[(row * width + column) * 4 + 3] < minAlpha) continue;
      if (sprite) {
        const victimColumn = Math.floor(x + .5 - vx - shear);
        if (victimColumn < 0 || victimColumn >= width || victimRow < 0 || victimRow >= height) continue;
        if (sprite.data[(victimRow * width + victimColumn) * 4 + 3] < contactAlpha) continue;
      }
      return { x, y };
    }
  }
  return null;
}

function drawEffect(effect) {
  const { x, y, width, height } = effect.source.bounds;
  const target = effect.layout ?? effect.bounds;
  const altered = Boolean(effect.angle || effect.opacity);
  if (altered) {
    ctx.save();
    ctx.globalAlpha *= effect.opacity ?? 1;
  }
  if (effect.angle) {
    ctx.translate(effect.pivotX, effect.pivotY);
    ctx.rotate(effect.angle);
    ctx.translate(-effect.pivotX, -effect.pivotY);
  }
  ctx.drawImage(sheets.get(effect.path), effect.sourcePose * kit.canvas.width + x, y, width, height,
    target.x, target.y, target.width, target.height);
  if (altered) ctx.restore();
}

function playerStrikeShape(actor) {
  if (actor !== player && !actor.onlinePeer) return null;
  return combatStrikeShape(actor, vectors[actor.direction], attackRangeScale(actor), onlineBattle?.basicReachScale ?? 1.45);
}

function drawAttackEffect(actor) {
  const shape = playerStrikeShape(actor);
  if (shape && frameBox(actor, actor.motion, actor.direction, actor.pose, "hitbox")) {
    drawStrikeShape(ctx, shape, actor.role);
    return;
  }
  const projectile = characterCombat[actor.role].action(actor.motion).projectile;
  if (projectile && comboSteps.get(actor.motion)?.air && (actor.pose === 1 || actor.pose === 2)) {
    const [dx, dy] = vectors[actor.direction];
    const reach = 20 * attackRangeScale(actor);
    const x = actor.x + dx * reach;
    const y = actor.y - actor.elevation * .45 - 16 + dy * reach;
    fill(ctx, "#8d7df3", Math.round(x) - 3, Math.round(y) - 3, 7, 7);
    fill(ctx, "#e1dcff", Math.round(x) - 2, Math.round(y) - 1, 5, 3);
  }
  const effects = projectile ? [] : attackEffects(actor);
  if (!effects.length) {
    if (actor !== player && isAttack(actor.motion) && actor.pose === 0) {
      const [dx, dy] = vectors[actor.direction];
      const x = Math.round(actor.x) + dx * 17;
      const y = Math.round(actor.y) - 15 + dy * 15;
      fill(ctx, "#59303a", x - 4, y - 4, 8, 8);
      fill(ctx, "#ff8c78", x - 1, y - 3, 2, 6);
      fill(ctx, "#ffd3a3", x - 3, y - 1, 6, 2);
    }
    return;
  }
  for (let i = effects.length - 1; i >= 0; i -= 1) drawEffect(effects[i]);
}

function outlineAttackEffect(effect) {
  if (effect.angle) {
    ctx.save();
    ctx.translate(effect.pivotX, effect.pivotY);
    ctx.rotate(effect.angle);
    ctx.translate(-effect.pivotX, -effect.pivotY);
  }
  outlineBox(effect.layout ?? effect.bounds, "#ff8ca0", "#ff8ca028");
  if (effect.angle) ctx.restore();
}

function drawAttackHitbox(actor) {
  const shape = playerStrikeShape(actor);
  if (shape && frameBox(actor, actor.motion, actor.direction, actor.pose, "hitbox")) {
    drawStrikeShape(ctx, shape, actor.role, true); return;
  }
  if (characterCombat[actor.role].action(actor.motion).projectile) return;
  if ((actor === player || actor.onlinePeer) && isAttack(actor.motion)) {
    for (const effect of attackEffects(actor)) {
      if (effect.active) outlineAttackEffect(effect);
    }
  } else outlineBox(currentBox(actor, "hitbox"), "#ff8ca0", "#ff8ca028");
}

function mageShot(actor, motion, direction) {
  const clip = clipFor(actor, motion, direction);
  const peak = effectLayout(clip);
  const bolt = actor.role === "archer" ? clipFor(actor,ACTION.ATTACK,direction) : clip.comboFx ? clip : clipFor(actor, ACTION.ATTACK, direction);
  const boltPeak = effectLayout(bolt);
  if (!peak?.mask.bounds || !boltPeak?.mask.bounds) return null;
  let release = peak.pose;
  let best = null;
  for (let pose = 0; pose < clip.frames.length; pose += 1) {
    const box = frameBox(actor, motion, direction, pose, "hitbox");
    if (box && (!best || box.width * box.height > best.width * best.height)) {
      best = box;
      release = pose;
    }
  }
  const lane = best ?? peak.box;
  let [dx, dy] = vectors[direction];
  let aim = 0;
  if (actor === player && !comboSteps.get(motion)?.air) {
    const candidates = enemies.filter(v => v.hp).map(v => {
      const x = v.x - actor.x, y = v.y - actor.y, distance = Math.hypot(x, y);
      return { distance, x, y, angle: Math.atan2(dx * y - dy * x, dx * x + dy * y) };
    }).filter(v => v.distance >= 12 && v.distance <= 180 && Math.abs(v.angle) <= Math.PI / 12)
      .sort((a,b) => a.distance - b.distance);
    if (candidates[0]) { const v = candidates[0]; dx = v.x / v.distance; dy = v.y / v.distance; aim = v.angle; }
  }
  const [sourceX, sourceY] = cardinalVectors[spriteDirection(direction)];
  const span = sourceX ? lane.width : lane.height;
  const breadth = sourceX ? lane.height : lane.width;
  const ultimate = motion === ACTION.ULTIMATE;
  const length = Math.min(span, ultimate ? 21 : 15);
  const owned = actor === player || actor.onlinePeer;
  const thickness = owned && !comboSteps.get(motion)?.air ? (ultimate ? 20 : 12)
    : Math.min(breadth, ultimate || clip.comboFx ? 13 : 8);
  const air = comboSteps.get(motion)?.air;
  const elevation = Math.round(attackElevation(actor,air));
  const angle = (diagonalFacing[direction]?.angle ?? 0) + aim;
  const pivotX = air ? actor.x : Math.round(actor.x);
  const pivotY = air ? actor.y - elevation - 16 : Math.round(actor.y - actor.elevation) - 16;
  const scale = attackRangeScale(actor);
  return {
    actor, motion, release, active: Boolean(best), dx, dy, angle, heightZ:elevation+16,
    x: pivotX + dx * 12 * scale, y: pivotY + dy * 12 * scale,
    width: (sourceX ? length : thickness) * scale, height: (sourceX ? thickness : length) * scale,
    remaining: (air ? airBoltFlight : ((12 + length / 2 + (actor.role === "archer" ? 170 : owned ? (ultimate ? 150 : 90) : (ultimate ? 130 : 76)))
      * (owned && !ultimate ? 1.45 : 1) * (actor.surgeScale ?? 1) - 12 - length / 2)) * scale,
    pierce: actor.role === "archer" ? 1 : actor === player && !air ? (ultimate ? 3 : 2) : 1,
    speed: actor.role === "archer" ? 400 : air || comboSteps.get(motion)?.index > 0 ? comboBoltSpeed : 145,
    path: boltPeak.path, source: boltPeak.mask, sourcePose: boltPeak.pose,
    burst: ultimate ? { path: peak.path, source: peak.mask, sourcePose: peak.pose } : null,
  };
}

function projectileEffect(shot) {
  const effect = { path: shot.path, source: shot.source, sourcePose: shot.sourcePose, active: shot.active,
    opacity: shot.opacity, filled: shot.actor === player,
    bounds: { x: Math.round(shot.x - shot.width / 2), y: Math.round(shot.y - shot.height / 2),
      width: shot.width, height: shot.height } };
  return orientEffect(effect, shot.angle, shot.x, shot.y);
}

function burstShot(shot) {
  if (!shot.burst) return;
  if (shot.actor === player && shot.hitTargets) {
    const radius = 32 * attackRangeScale(shot.actor);
    for (const victim of enemies) {
      if (!victim.hp || shot.hitTargets.has(victim)) continue;
      const hurt = currentBox(victim, "hurtbox");
      if (!hurt) continue;
      const dx = shot.x - Math.max(hurt.x, Math.min(shot.x, hurt.x + hurt.width));
      const dy = shot.y - Math.max(hurt.y, Math.min(shot.y, hurt.y + hurt.height));
      if (dx * dx + dy * dy > radius * radius) continue;
      shot.hitTargets.add(victim);
      damage(shot.actor, victim, shot.motion, { x: victim.x, y: victim.y - 16 },
        [victim.x - shot.x, victim.y - 16 - shot.y], 24, shot.cast);
    }
  }
  const scale = attackRangeScale(shot.actor);
  bursts.push({ remaining: 190, effect: { ...shot.burst, blast: true, opacity: shot.opacity,
    bounds: { x: Math.round(shot.x) - 32 * scale, y: Math.round(shot.y) - 32 * scale,
      width: 64 * scale, height: 64 * scale } } });
}

function advanceShot(shot, elapsed) {
  const travel = Math.min(shot.remaining, shot.speed * elapsed / 1000);
  const slices = Math.max(1, Math.ceil(travel / 2));
  const distance = travel / slices;
  for (let i = 0; i < slices; i += 1) {
    shot.x += shot.dx * distance;
    shot.y += shot.dy * distance;
    const effect = projectileEffect(shot);
    if (obstacles.some(obstacle => obstacleElevation(obstacle)>(shot.heightZ??0)+.01 && contactPoint({ ...effect, active: true }, obstacle))) {
      return false;
    }
    for (const victim of shot.actor === player ? enemies : [player]) {
      if (!victim.hp || shot.hitTargets.has(victim) || invulnerable(victim)
        || (victim.immune > 0 && !(shot.cast?.chain && shot.cast.chain === victim.lastHitChain))) continue;
      const impact = contactPoint(effect, currentBox(victim, "hurtbox"), victim);
      if (!impact) continue;
      shot.hitTargets.add(victim);
      if (damage(shot.actor, victim, shot.motion, impact, [shot.dx, shot.dy], undefined, shot.cast)) {
        shot.pierce -= 1;
        if (shot.pierce <= 0) { burstShot(shot); return false; }
      }
    }
    for (const target of shot.actor === player ? targets : []) {
      if (shot.hitTargets.has(target) || !contactPoint(effect, targetBox(target))) continue;
      shot.hitTargets.add(target);
      target.flash = shot.motion === ACTION.ULTIMATE ? 270 : 190;
      soundImpact(shot.cast);
      burstShot(shot);
      return false;
    }
  }
  shot.remaining -= travel;
  if (shot.remaining <= 0) burstShot(shot);
  return shot.remaining > 0;
}

function advanceProjectiles(elapsed) {
  for (const burst of bursts) burst.remaining -= elapsed;
  bursts = bursts.filter(burst => burst.remaining > 0);
  projectiles = result ? [] : projectiles.filter(shot => {
    if (result) return false;
    if (advanceShot(shot, elapsed)) return true;
    shot.cast.inFlight -= 1;
    if (!shot.cast.inFlight) finishAttackCast(shot.cast);
    return false;
  });
}

const criticalNumberLifetime = 630;

function teamHitFeedback(actor,view) {
  actor.impact = { x:view.x, y:view.y-view.elevation-20, team:true };
  actor.flash = Math.max(actor.flash,165);
  damageNumbers.push({ amount:"협동 연계!", x:view.x, y:view.y-view.elevation-48,
    remaining:630, color:"#a9fff1" });
  combatAudio.play(COMBAT_SOUND.TEAM);
}

function drawImpact(actor) {
  if (!actor.impact || actor.flash <= 0) return;
  const { x, y } = actor.impact;
  const distance = Math.round(3 + (210 - actor.flash) / 33);
  if (actor.impact.team) {
    ctx.save();ctx.strokeStyle="#a9fff1";ctx.lineWidth=2;
    ctx.beginPath();ctx.arc(x,y,distance+8,0,Math.PI*2);ctx.stroke();
    ctx.strokeStyle="#fff6a8";ctx.beginPath();ctx.moveTo(x-distance-9,y-distance-9);ctx.lineTo(x+distance+9,y+distance+9);
    ctx.moveTo(x+distance+9,y-distance-9);ctx.lineTo(x-distance-9,y+distance+9);ctx.stroke();ctx.restore();
  }
  if (actor.impact.critical) {
    fill(ctx, "#ffc360", x - distance - 4, y - 3, 6, 2);
    fill(ctx, "#ffc360", x + distance - 1, y + 3, 6, 2);
    fill(ctx, "#fff1a6", x - 1, y - distance - 3, 3, 5);
    fill(ctx, "#fff1a6", x - 1, y + distance - 1, 3, 5);
  }
  const color = actor.flash > 90 ? "#fff0b5" : "#ffad81";
  fill(ctx, color, x - distance, y - 1, 4, 2);
  fill(ctx, color, x + distance - 2, y + 1, 4, 2);
  fill(ctx, "#ffc376", x + 1, y - distance, 2, 4);
  fill(ctx, "#ffd98d", x - 1, y + distance - 2, 2, 4);
}

function drawDamageNumbers() {
  if (!damageNumbers.length) return;
  ctx.save();
  ctx.textAlign = "center";
  for (const number of damageNumbers) {
    const critical = number.critical;
    const lifetime = critical ? criticalNumberLifetime : 510;
    if (number.x < camera.x - 32 || number.x > camera.x + W + 32 ||
        number.y < camera.y - 12 || number.y > camera.y + H + 32) continue;
    const y = Math.max(camera.y + 14, number.y - Math.round((lifetime - number.remaining) / 24));
    const label = critical ? (typeof number.amount === "number" ? "치명타 " + number.amount : "치명타") : String(number.amount);
    ctx.font = critical ? "bold 14px sans-serif" : "bold 10px monospace";
    ctx.lineWidth = critical ? 3 : 2;
    const half = critical ? ctx.measureText(label).width / 2 + 2 : 0;
    const x = critical ? Math.max(camera.x + half, Math.min(camera.x + W - half, number.x)) : number.x;
    ctx.globalAlpha = Math.min(1, number.remaining / 145);
    ctx.strokeStyle = "#30202f";
    ctx.fillStyle = critical ? "#ffcf57" : number.color;
    ctx.strokeText(label, x, y);
    ctx.fillText(label, x, y);
  }
  ctx.restore();
}

function drawActor(actor) {
  const { sheet, pose } = visibleFrame(actor);
  const x = Math.round(actor.x);
  const rising = ["swordsman", "monk"].includes(actor.role) && actor.motion === ACTION.ULTIMATE;
  const risingTime = actor.sequence?.elapsed ?? 0;
  const rise = rising ? risingSlashElevation(risingTime) : 0;
  const y = Math.round(actor.y);
  const visualElevation = actor.elevation + rise;
  const shadow = Math.round(Math.max(4, 9 - Math.round(visualElevation / 6)) * (actor.monster?.scale ?? 1));
  fill(ctx, "#182c2680", x - shadow, y - (actor.groundElevation??0) - 1, shadow * 2, visualElevation > 8 ? 3 : 5);
  const surged = actor.surgeScale > 1 && actor.hp;
  if (surged) {
    ctx.save();
    ctx.beginPath();
    ctx.ellipse(x, y + 1, 17, 7, 0, 0, 2 * Math.PI);
    ctx.fillStyle = "#e5912b4d";
    ctx.fill();
    ctx.strokeStyle = "#ffc35f";
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.restore();
    for (const [dx, dy] of [[-14, -8], [12, -12], [-7, -22], [8, -30]]) {
      fill(ctx, "#ffe699", x + dx, y + dy, 2, 3);
    }
  }
  if (actor.encounter && actor.hp) {
    const marker = actor.monster?.boss ? 34 : 22;
    outlineBox({ x: x - marker / 2, y: y - 3, width: marker, height: 6 }, actor.encounter.color);
    if (actor.encounter === ENCOUNTER.BOSS || actor.monster?.boss) {
      fill(ctx, actor.encounter.color, x - 3, y - (actor.monster?.height ?? 49) - 4, 7, 3);
    }
  }
  if (actor.air && actor.air.elapsed < 88) {
    const scatter = Math.round(actor.air.elapsed / 18);
    fill(ctx, "#b6a77b", x - 8 - scatter, y + 1, 3, 1);
    fill(ctx, "#b6a77b", x + 6 + scatter, y + 1, 3, 1);
  }
  if (actor.flash > 0 && Math.floor(actor.flash / 42) % 2) ctx.globalAlpha = .7;
  if (actor.stealthMs > 0) ctx.globalAlpha *= .3;
  if (actor.motion === ACTION.ROLL && actor.rollProgress < 1) {
    ctx.save();
    ctx.translate(x, y - 14);
    ctx.rotate((vectors[actor.direction][0] < 0 ? -1 : 1) * actor.rollProgress * Math.PI * 2);
    ctx.scale(.84, .74);
    drawSheet(sheet, pose, 0, 14, actor);
    ctx.restore();
  } else if (!drawMonster(actor, x, y - Math.round(actor.elevation))) {
    if (rising && (actor.pose === 1 || actor.pose === 2)) {
      const [dx, dy] = vectors[actor.direction];
      for (const [distance, alpha] of [[12, .13], [6, .27]]) {
        ctx.globalAlpha = alpha;
        const advancing = risingTime < 180 * risingSlashTimeScale;
        drawSheet(sheet, pose, x - (advancing ? dx * distance : 0),
          y - (advancing ? dy * distance : -distance) - Math.round(visualElevation), actor);
      }
      ctx.globalAlpha = 1;
    }
    drawSheet(sheet, pose, x, y - Math.round(visualElevation), actor);
  }
  ctx.globalAlpha = 1;
  drawClassCompanions(actor,x,y-Math.round(visualElevation));
  if (actor.stealthMs > 0) {
    ctx.save();ctx.fillStyle="#d3b5ee";ctx.font="bold 8px sans-serif";ctx.textAlign="center";
    ctx.fillText("은신",x,y-49);ctx.restore();
  }
  if (actor.protectionMs > 0) {
    ctx.save();
    ctx.beginPath();
    ctx.ellipse(x, y - 18, 19, 27, 0, 0, Math.PI * 2);
    ctx.fillStyle = "#ffe7a92b";
    ctx.fill();
    ctx.strokeStyle = "#fff1ae";
    ctx.lineWidth = 2;
    ctx.shadowColor = "#ffcf66";
    ctx.shadowBlur = 10;
    ctx.stroke();
    fill(ctx, "#fff5c6", x - 1, y - 50, 3, 13);
    fill(ctx, "#fff5c6", x - 5, y - 46, 11, 3);
    ctx.restore();
  }
  if (surged || invulnerable(actor)) {
    ctx.beginPath();
    ctx.ellipse(x, y - 16, 15, 19, 0, 0, Math.PI * 2);
    ctx.strokeStyle = surged ? "#ffdc8cca" : "#e6f8ff94";
    ctx.lineWidth = surged ? 1.5 : 1;
    ctx.stroke();
  }
}

function drawScene(actors) {
  const ordered = actors.filter(actor => actor.x >= camera.x - 80 && actor.x <= camera.x + W + 80
    && actor.y >= camera.y - 40 && actor.y <= camera.y + H + 128).sort((first, second) => terrainDrawDepth(first,obstacles)-terrainDrawDepth(second,obstacles));
  const visibleScenery = scenery.filter(prop => prop.x + prop.width >= camera.x - 12 && prop.x <= camera.x + W + 12
    && prop.depth >= camera.y - 6 && prop.y <= camera.y + H + 16);
  if (terrain instanceof ScenarioTerrain) {
    visibleScenery.push(...terrain.visibleProps(camera));
    visibleScenery.sort((a, b) => a.depth - b.depth);
  }
  visibleScenery.push(...fortressScenery(onlineBattle?.scenario));
  visibleScenery.sort((a,b)=>a.depth-b.depth);
  let propIndex = 0;
  for (const actor of ordered) {
    while (propIndex < visibleScenery.length && visibleScenery[propIndex].depth <= terrainDrawDepth(actor,obstacles)) visibleScenery[propIndex++].draw();
    drawActor(actor);
  }
  while (propIndex < visibleScenery.length) visibleScenery[propIndex++].draw();
}

function useCompactHealthBars() {
  if (enemies.length < compactHealthBarThreshold) return false;
  let live = 0;
  for (const enemy of enemies) {
    if (enemy.hp && ++live >= compactHealthBarThreshold) return true;
  }
  return false;
}

function drawArenaGround() {
  if (terrain instanceof ScenarioTerrain) terrain.draw(ctx, camera);
  else ctx.drawImage(terrain, camera.x, camera.y, W, H, 0, 0, W, H);
}

function draw() {
  camera.x = Math.round(Math.min(terrain.width - W, Math.max(0, player.role ? player.x - W / 2 : 0)));
  camera.y = Math.round(Math.min(terrain.height - H, Math.max(0, player.role ? player.y - H / 2 : 0)));
  ctx.imageSmoothingEnabled = false;
  drawArenaGround();
  ctx.save();
  if (shake > 0 && !motionPreference.matches) {
    const sign = Math.floor(shake / 16) % 2 ? 1 : -1;
    ctx.translate(sign * Math.min(3, Math.ceil(shake / 37)), Math.floor(shake / 23) % 2);
    drawArenaGround();
  }
  ctx.translate(-camera.x, -camera.y);
  drawGroundHazards(arenaHazards);
  const actors = player.role ? [player, ...(onlineBattle?.peers ?? []), ...enemies] : [];
  for (const actor of actors) actor.sequence?.behavior.drawGround(actionWorld, actor, ctx);
  stormPickups.draw(ctx);
  recoveryPickups.draw(ctx);
  attackGrowth.draw(ctx);
  onlineBattle?.drawPickup();
  drawFortressObjectives(onlineBattle?.scenario, actors);
  drawScene(actors);
  onlineBattle?.drawLocalMarker();
  for (const actor of actors) actor.sequence?.behavior.drawEffect(actionWorld, actor, ctx);
  if (onlineBattle) {
    for (const actor of actors) {
      if (actor.motion === ACTION.WHIRLWIND) onlineBattle.drawWhirlwind(actor);
    }
  }
  for (const shot of projectiles) {
    const x = Math.round(shot.x - shot.dx * 8);
    const y = Math.round(shot.y - shot.dy * 8);
    fill(ctx, shot.volley ? "#acdfff" : shot.actor?.role === "archer" ? "#e0d1ac" : "#ad89ec", x, y, 2, 2);
    fill(ctx, shot.volley ? "#66aaca" : shot.actor?.role === "archer" ? "#8fa26c" : "#7151ac", x - shot.dx * 5, y - shot.dy * 5, 1, 1);
    if (shot.volley) {
      ctx.save();
      ctx.translate(shot.x, shot.y);
      ctx.rotate(shot.angle);
      fill(ctx, "#4faecf", -7, -3, 14, 6);
      fill(ctx, "#bcefff", -4, -1, 9, 2);
      ctx.restore();
    } else drawEffect(projectileEffect(shot));
  }
  for (const burst of bursts) {
    ctx.globalAlpha = Math.min(1, burst.remaining / 130);
    const effect = burst.effect;
    if (effect.blast) {
      const { x, y, width, height } = effect.bounds;
      ctx.save();
      ctx.beginPath();
      ctx.arc(x + width / 2, y + height / 2, width / 2, 0, Math.PI * 2);
      ctx.fillStyle = "#9b75ef55";
      ctx.strokeStyle = "#e4d5ff";
      ctx.lineWidth = 2;
      ctx.fill(); ctx.stroke();
      ctx.beginPath();
      ctx.arc(x + width / 2, y + height / 2, width / 3, 0, Math.PI * 2);
      ctx.strokeStyle = "#bca0ff";
      ctx.stroke();
      ctx.restore();
    } else drawEffect(effect);
  }
  ctx.globalAlpha = 1;
  if (onlineBattle) onlineBattle.drawStorm();
  else stormPickups.drawStorm(ctx, W, H);
  for (const actor of actors) drawImpact(actor);

  const compactHealthBars = useCompactHealthBars();
  for (const enemy of enemies) {
    if (!enemy.hp) continue;
    if (compactHealthBars && !enemy.encounter && enemy.hp === enemy.maxHP &&
      (enemy.x - player.x) ** 2 + (enemy.y - player.y) ** 2 > nearbyHealthBarRadius ** 2) continue;
    const width = enemy.monster?.boss ? 40 : 20;
    const x = Math.round(enemy.x) - width / 2;
    const y = Math.round(enemy.y - enemy.elevation) - (enemy.monster ? enemy.monster.height + 5 : 46);
    fill(ctx, "#2a222d", x, y, width, 4);
    fill(ctx, enemy.encounter?.color ?? "#f88b88", x + 1, y + 1, Math.round((width - 2) * enemy.hp / enemy.maxHP), 2);
    if (enemy.recoveryIn > 0) {
      const progress = Math.ceil((width - 2) * enemy.recoveryIn / combatPacing.encounterRecovery);
      fill(ctx, "#312c2a", x, y + 5, width, 3);
      fill(ctx, "#ffe49a", x + 1, y + 6, progress, 1);
    }
  }
  if (collisionToggle.checked) {
    ctx.lineWidth = 1;
    for (const obstacle of obstacles) outlineBox(obstacle, "#75e8ed");
    for (const target of targets) outlineBox(targetBox(target), "#75e8ed");
    for (const actor of actors) {
      if (!actor.hp) continue;
      outlineBox(currentBox(actor, "body"), "#ffd48b");
      outlineBox(currentBox(actor, "hurtbox"), "#75e8ed");
      characterCombat[actor.role].action(actor.motion).drawHitbox(actionWorld, actor, ctx);
    }
    for (const shot of projectiles) {
      if (shot.active) outlineAttackEffect(projectileEffect(shot));
    }
  }
  drawDamageNumbers();
  onlineBattle?.drawOverhead();
  drawScenarioGuide(onlineBattle?.scenario, player);
  drawCompanionRescue(onlineBattle?.companionRescue,actors);
  onlineBattle?.drawChatBubbles();
  ctx.restore();
  display.drawImage(backBuffer, 0, 0);
}

function overlaps(a, b) {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

class EnemyCollisionGrid {
  constructor(enemies) {
    this.columns = Math.ceil(W / collisionCellSize);
    this.rows = Math.ceil(H / collisionCellSize);
    this.cells = new Array(this.columns * this.rows);
    for (const enemy of enemies) {
      if (enemy.hp) this.add(enemy, this.index(enemy.x, enemy.y));
    }
  }

  column(x) { return Math.max(0, Math.min(this.columns - 1, Math.floor(x / collisionCellSize))); }
  row(y) { return Math.max(0, Math.min(this.rows - 1, Math.floor(y / collisionCellSize))); }
  index(x, y) { return this.row(y) * this.columns + this.column(x); }

  add(enemy, index) { (this.cells[index] ??= []).push(enemy); }

  move(enemy, x, y) {
    const before = this.index(x, y);
    const after = this.index(enemy.x, enemy.y);
    if (before === after) return;
    const cell = this.cells[before];
    cell.splice(cell.indexOf(enemy), 1);
    this.add(enemy, after);
  }

  nearby(actor, dx, dy, body) {
    const x = actor.x + body.x;
    const y = actor.y + body.y;
    // Enemies are indexed by their feet. Expand the sweep to include boxes extending from those points.
    const left = this.column(x + Math.min(0, dx) - enemyBodyReach.right);
    const right = this.column(x + body.width + Math.max(0, dx) + enemyBodyReach.left);
    const top = this.row(y + Math.min(0, dy) - enemyBodyReach.bottom);
    const bottom = this.row(y + body.height + Math.max(0, dy) + enemyBodyReach.top);
    const nearby = [];
    for (let row = top; row <= bottom; row += 1) {
      for (let column = left; column <= right; column += 1) {
        const cell = this.cells[row * this.columns + column];
        if (cell) nearby.push(...cell);
      }
    }
    return nearby;
  }
}

function movementSolids(actor, dx, dy, body) {
  const candidates = enemyCollisionGrid?.nearby(actor, dx, dy, body) ?? enemies;
  const solids = [...obstacles];
  if (actor !== player && player.hp) {
    const box = currentBox(player, "body");
    if (box) solids.push(box);
  }
  for (const enemy of candidates) {
    if (enemy === actor || !enemy.hp) continue;
    const box = currentBox(enemy, "body");
    if (box) solids.push(box);
  }
  return solids;
}

function moveAlong(actor, axis, amount, body, solids) {
  const horizontal = axis === 0;
  const coordinate = horizontal ? actor.x : actor.y;
  if (!amount) return coordinate;
  const other = horizontal ? actor.y : actor.x;
  const start = horizontal ? field.left : field.top;
  const end = horizontal ? field.right : field.bottom;
  const offset = body ? (horizontal ? body.x : body.y) : 0;
  const length = body ? (horizontal ? body.width : body.height) : 0;
  let lower = Math.min(coordinate, start - offset);
  let upper = Math.max(coordinate, end - offset - length);
  if (body) {
    const otherOffset = horizontal ? body.y : body.x;
    const otherLength = horizontal ? body.height : body.width;
    const low = coordinate + offset;
    const high = low + length;
    for (const solid of solids) {
      const cross = horizontal ? solid.y : solid.x;
      const crossEnd = cross + (horizontal ? solid.height : solid.width);
      if (other + otherOffset >= crossEnd || other + otherOffset + otherLength <= cross) continue;
      const near = horizontal ? solid.x : solid.y;
      const far = near + (horizontal ? solid.width : solid.height);
      if (high <= near) upper = Math.min(upper, near - offset - length);
      if (low >= far) lower = Math.max(lower, far - offset);
    }
  }
  return Math.max(lower, Math.min(upper, coordinate + amount));
}

function moveBy(actor, dx, dy, body, passActors = false) {
  if (!dx && !dy) return 0;
  let solids = body && !passActors ? movementSolids(actor, dx, dy, body) : obstacles;
  if(actor===player)solids=solids.filter(solid=>!obstacles.includes(solid)||obstacleElevation(solid)>(actor.elevation??0)+.01);
  const x = actor.x;
  const y = actor.y;
  actor.x = moveAlong(actor, 0, dx, body, solids);
  actor.y = moveAlong(actor, 1, dy, body, solids);
  if(actor===player) {
    settleTerrainHeight(actor,obstacles);
    if(actor.jumpMs!=null && !actor.air)actor.air={elapsed:combatPacing.animationTime(actor.jumpMs),duration:combatPacing.animationTime(terrainJumpMs),terrain:true};
  }
  if (actor !== player && actor.hp) enemyCollisionGrid?.move(actor, x, y);
  return Math.hypot(actor.x - x, actor.y - y);
}

function timedFrame(clip, elapsed) {
  const cycle = clip.frames.reduce((sum, frame) => sum + frame.ms, 0);
  let position = elapsed % cycle;
  for (let i = 0; i < clip.frames.length; i += 1) {
    if (position < clip.frames[i].ms) return i;
    position -= clip.frames[i].ms;
  }
  return 0;
}

function walk(actor, input, elapsed, speed) {
  const desired = input.x || input.y ? ACTION.WALK : ACTION.IDLE;
  const time = actor.motion === desired ? actor.time : 0;
  const clip = clipFor(actor, desired, input.direction);
  const body = frameBox(actor, desired, input.direction, timedFrame(clip, time), "body");
  const distance = moveBy(actor, input.x * speed * elapsed / 1000, input.y * speed * elapsed / 1000, body);
  const motion = distance > 0 ? ACTION.WALK : ACTION.IDLE;
  actor.time = motion === actor.motion ? actor.time + combatPacing.animationTime(elapsed) : 0;
  actor.direction = input.direction;
  actor.motion = motion;
  actor.pose = timedFrame(clipFor(actor), actor.time);
}

function renderHP(actor) {
  const view = healthViews.get(actor);
  if (!view) return;
  const { gauge, count } = view;
  if (gauge.max !== actor.maxHP) gauge.max = actor.maxHP;
  gauge.value = actor.hp;
  count.textContent = onlineMode && actor === player ? actor.hp + "%" : actor.hp + " / " + actor.maxHP;
}

function heal(actor, amount) {
  const gained = Math.min(amount, actor.maxHP - actor.hp);
  if (!actor.hp || gained <= 0) return 0;
  actor.hp += gained;
  renderHP(actor);
  return gained;
}

function castHeal(actor, amount) {
  if (actor === player) amount += (upgrades.sanctuary ?? 0) * 6;
  healWithEffect(actor, amount);
}

function castGuard(actor) { actor.guardMs = 3000; }

function advanceSpirits(actor,elapsed) {
  actor.summonMs = Math.max(0,(actor.summonMs ?? 0)-elapsed);
  actor.summonPulseMs = Math.max(0,(actor.summonPulseMs ?? 0)-elapsed);
  actor.summonCooldownMs = Math.max(0,(actor.summonCooldownMs ?? 0)-elapsed);
  if(!actor.hp || !actor.summonMs) { actor.summonCount=0;actor.summonMs=0;return; }
  if(actor.summonCooldownMs || result)return;
  const reachable = v => Math.hypot(v.x-actor.x,v.y-actor.y)<=190 && attackPathClear(actor,v,obstacles);
  const victim=(actor===player?enemies:[player]).filter(v=>v.hp&&(v.elevation-(v.groundElevation??0))<15&&!(v.immune>0)&&!invulnerable(v)&&reachable(v))
    .sort((a,b)=>Math.hypot(a.x-actor.x,a.y-actor.y)-Math.hypot(b.x-actor.x,b.y-actor.y))[0];
  const target=victim??(actor===player?targets.find(reachable):null);
  if(!target)return;
  actor.summonTarget=[target.x,target.y-(target.elevation??0)];actor.summonPulseMs=250;actor.summonCooldownMs=900;
  if(!victim){target.flash=165;return;}
  const power=Math.ceil(combatStats(actor).int*((actor.summonCount??1)+1)/3);
  const amount=Math.max(1,power-combatStats(victim).ward);
  applyDamage(actor,victim,{amount,impact:{x:victim.x,y:victim.y-15},knockback:0,fast:true,basic:false});
}

function drawClassCompanions(actor,x,y) {
  if(!actor.hp)return;
  const blessing=(actor.blessingUntil??0)-performance.now();
  if(blessing>0){ctx.save();ctx.globalAlpha=Math.min(1,blessing/700);ctx.strokeStyle="#ffe4a0";ctx.lineWidth=2;
    ctx.beginPath();ctx.ellipse(x,y-6,22+(1200-blessing)/45,10+(1200-blessing)/100,0,0,Math.PI*2);ctx.stroke();ctx.restore();}
  if(actor.guardMs>0){ctx.save();ctx.strokeStyle="#a5dcff";ctx.fillStyle="#6aa5eb30";ctx.lineWidth=2;
    ctx.beginPath();ctx.moveTo(x-17,y-40);ctx.lineTo(x+17,y-40);ctx.lineTo(x+13,y-12);ctx.lineTo(x,y-3);ctx.lineTo(x-13,y-12);ctx.closePath();ctx.fill();ctx.stroke();ctx.restore();}
  if(!(actor.summonMs>0))return;
  const count=Math.min(3,actor.summonCount??0);
  if(!count)return;
  const reduced=motionPreference.matches,now=reduced?0:performance.now();
  const pulse=Math.max(0,Math.min(1,(actor.summonPulseMs??0)/250));
  const spirits=Array.from({length:count},(_,i)=>{
    const angle=i*Math.PI*2/count-Math.PI/2+Math.sin(now/1300+i)*.10;
    return {x:x+Math.cos(angle)*30,y:y-27+Math.sin(angle)*16+Math.sin(now/450+i*2)*2,look:spiritLooks[i]};
  });
  const fade=Math.min(1,actor.summonMs/450);
  ctx.save();ctx.globalAlpha=fade;
  if(pulse&&actor.summonTarget){
    const [tx,foot]=actor.summonTarget,ty=foot-15;
    ctx.save();ctx.globalCompositeOperation="screen";
    for(const spirit of spirits){
      ctx.beginPath();ctx.moveTo(spirit.x,spirit.y);ctx.lineTo(tx,ty);
      ctx.strokeStyle=spirit.look.glow;ctx.lineWidth=5;ctx.globalAlpha=pulse*.22*fade;ctx.stroke();
      ctx.strokeStyle=spirit.look.light;ctx.lineWidth=1.5;ctx.globalAlpha=pulse*.85*fade;ctx.stroke();
    }
    ctx.translate(tx,ty);ctx.globalAlpha=pulse*fade;
    ctx.fillStyle="#d6fff3";ctx.beginPath();
    const reach=7+(1-pulse)*5;
    ctx.moveTo(0,-reach);ctx.lineTo(2,-2);ctx.lineTo(reach,0);ctx.lineTo(2,2);
    ctx.lineTo(0,reach);ctx.lineTo(-2,2);ctx.lineTo(-reach,0);ctx.lineTo(-2,-2);ctx.closePath();ctx.fill();
    ctx.strokeStyle="#c8fff0";ctx.lineWidth=1;ctx.beginPath();ctx.arc(0,0,4+(1-pulse)*8,0,Math.PI*2);ctx.stroke();ctx.restore();
  }
  for(const [index,spirit] of spirits.entries())drawSummonedSpirit(spirit.x,spirit.y,spirit.look,now,index,pulse,reduced);
  ctx.restore();
}

const spiritLooks=[
  {dark:"#164e68",body:"#39c7c0",light:"#c3fff0",glow:"#5cebd1",accent:"#f6dc8e"},
  {dark:"#46306e",body:"#ad80ed",light:"#f1ddff",glow:"#c6a1ff",accent:"#95edff"},
  {dark:"#795033",body:"#edba64",light:"#fff0bb",glow:"#ffd982",accent:"#b6fff1"},
];

function drawSummonedSpirit(x,y,look,now,index,pulse,reduced) {
  const opacity=ctx.globalAlpha;
  ctx.save();ctx.translate(Math.round(x),Math.round(y));
  const sway=Math.sin(now/540+index)*2,shine=.85+Math.sin(now/650+index)*.1;
  ctx.save();ctx.globalCompositeOperation="screen";
  for(const [radius,alpha] of [[19,.07],[14,.12],[10,.16]]){
    ctx.fillStyle=look.glow;ctx.globalAlpha=opacity*alpha*shine*(1+pulse*.5);
    ctx.beginPath();ctx.ellipse(0,0,radius,radius*.85,0,0,Math.PI*2);ctx.fill();
  }
  ctx.restore();
  // A bounded ribbon and motes keep the caster and nearby hitboxes readable.
  for(let trail=3;trail>0;trail--){
    ctx.globalAlpha=opacity*(.08+(3-trail)*.07);ctx.fillStyle=look.glow;
    ctx.beginPath();ctx.ellipse(sway+trail*2,8+trail*3,4-trail*.55,2,0,0,Math.PI*2);ctx.fill();
  }
  ctx.globalAlpha=opacity;
  ctx.save();ctx.translate(0,8);ctx.strokeStyle=look.glow;ctx.lineWidth=1;ctx.globalAlpha=opacity*.65;
  ctx.beginPath();ctx.ellipse(0,0,12+pulse*3,4+pulse,0,0,Math.PI*2);ctx.stroke();
  for(let rune=0;rune<4;rune++){
    const angle=now/1600+rune*Math.PI/2+index;
    const rx=Math.cos(angle)*12,ry=Math.sin(angle)*4;
    ctx.fillStyle=rune%2?look.accent:look.light;ctx.fillRect(Math.round(rx)-1,Math.round(ry)-1,2,2);
  }
  ctx.restore();
  ctx.fillStyle=look.dark;ctx.strokeStyle=look.light;ctx.lineWidth=.7;
  ctx.beginPath();ctx.moveTo(-6,-7);ctx.quadraticCurveTo(-12,-4,-14,4);ctx.lineTo(-7,2);
  ctx.moveTo(6,-7);ctx.quadraticCurveTo(12,-4,14,4);ctx.lineTo(7,2);ctx.fill();ctx.stroke();
  ctx.fillStyle=look.body;ctx.strokeStyle=look.dark;ctx.lineWidth=1;
  ctx.beginPath();ctx.moveTo(0,-13);ctx.quadraticCurveTo(-10,-10,-8,1);
  ctx.quadraticCurveTo(-6,7,sway+1,13);ctx.quadraticCurveTo(2,6,7,3);
  ctx.quadraticCurveTo(12,-7,0,-13);ctx.closePath();ctx.fill();ctx.stroke();
  ctx.fillStyle=look.light;ctx.globalAlpha=opacity*.42;
  ctx.beginPath();ctx.moveTo(0,-11);ctx.quadraticCurveTo(-6,-8,-4,1);ctx.lineTo(sway+1,10);
  ctx.quadraticCurveTo(0,2,4,-3);ctx.closePath();ctx.fill();ctx.globalAlpha=opacity;
  ctx.fillStyle=look.accent;ctx.beginPath();ctx.moveTo(0,-6);ctx.lineTo(4,-1);ctx.lineTo(0,5);ctx.lineTo(-4,-1);ctx.closePath();ctx.fill();
  ctx.fillStyle=look.light;ctx.fillRect(-1,-4,2,6);
  ctx.fillStyle=look.dark;ctx.fillRect(-5,-7,2,3);ctx.fillRect(3,-7,2,3);
  ctx.fillStyle="#ffffff";ctx.fillRect(-5,-7,1,1);ctx.fillRect(3,-7,1,1);
  ctx.strokeStyle=look.accent;ctx.lineWidth=1;
  ctx.beginPath();ctx.ellipse(0,-14,6,2,-.2,0,Math.PI*2);ctx.stroke();
  const sparklePhase=reduced ? .5 : (now/1400+index*.31)%1;
  ctx.globalAlpha=opacity*(.3+Math.sin(sparklePhase*Math.PI)*.6);ctx.fillStyle=look.light;
  const sparkX=13,sparkY=-10-sparklePhase*5;
  ctx.fillRect(sparkX-2,sparkY,5,1);ctx.fillRect(sparkX,sparkY-2,1,5);ctx.globalAlpha=opacity;
  if(pulse){ctx.globalAlpha=opacity*pulse*.65;ctx.strokeStyle=look.light;ctx.beginPath();ctx.arc(0,-1,10+(1-pulse)*7,0,Math.PI*2);ctx.stroke();}
  ctx.restore();
}

function healWithEffect(actor, amount) {
  const gained = heal(actor, amount);
  if (gained) damageNumbers.push({ amount: "+" + gained, x: actor.x, y: actor.y - 34, remaining: 510, color: "#aff9b2" });
  return gained;
}

function renderHealthPanel() {
  healthPanel.replaceChildren();
  healthViews.clear();
  const boss = enemy => enemy.encounter === ENCOUNTER.BOSS || Boolean(enemy.monster?.boss);
  const special = enemies.filter(enemy => enemy.hp && (boss(enemy) || enemy.monster?.elite
    || enemy.encounter === ENCOUNTER.ELITE))
    .sort((a, b) => Number(boss(a)) - Number(boss(b))).slice(-2).reverse();
  const recent = enemies.filter(enemy => !special.includes(enemy)).slice(-(3 - special.length));
  for (const actor of [player, ...special, ...recent]) {
    const row = document.createElement("section");
    const header = document.createElement("header");
    const title = document.createElement("span");
    const count = document.createElement("output");
    const gauge = document.createElement("progress");
    const name = actor.encounter?.name ?? kit.classes[actor.role].title;
    row.className = actor === player ? "battle-life is-player" : "battle-life";
    if (boss(actor)) row.classList.add("is-boss");
    else if (actor.encounter === ENCOUNTER.ELITE || actor.monster?.elite) row.classList.add("is-elite");
    row.dataset.role = actor.role;
    title.textContent = actor === player ? "나 · " + name : name;
    gauge.max = actor.maxHP;
    gauge.setAttribute("aria-label", title.textContent + " 체력");
    header.append(title, count);
    row.append(header, gauge);
    healthPanel.append(row);
    healthViews.set(actor, { gauge, count });
    renderHP(actor);
  }
}

function finishBattle(message) {
  result = message;
  lastTap = undefined;
  pendingAttack = undefined;
  resetAttackCombo();
  attackFeedback.textContent = "";
  recoveryStatus.hidden = true;
  recoveryPickupStatus.hidden = true;
  attackGrowthStatus.hidden = true;
  upgradePanel.hidden = true;
  document.querySelector("#battle-result").textContent = message + " · 증원 " + wave + "회 · 적 " + defeats + "명 격파";
  battleEnd.hidden = false;
  nextReinforcement.textContent = "";
  stormPickupStatus.textContent = "";
  refreshControls();
}

function invulnerable(actor) {
  if (onlineMode) return actor.onlineImmune;
  return actor.protectionMs > 0 || (actor.sequence?.behavior.invulnerable(actor) ?? false);
}

function soundImpact(cast, critical = false) {
  if (!cast || cast.hit) return;
  cast.hit = true;
  playerCombo.confirm(cast);
  combatAudio.play(critical ? COMBAT_SOUND.CRITICAL : COMBAT_SOUND.HIT);
}

function soundMiss(cast) {
  if (cast?.player && !cast.hit) combatAudio.play(COMBAT_SOUND.MISS);
}

function finishAttackCast(cast) {
  soundMiss(cast);
  if (!playerCombo.missed(cast)) return;
  const hadContinuation = Boolean(pendingAttack?.continuation);
  resetAttackCombo();
  if (hadContinuation) attackFeedback.textContent = "빗나가 연계를 취소했습니다.";
}

const encounterPower = { [ACTION.ENEMY_CLEAVE]: 2.3, [ACTION.ENEMY_CHARGE]: 3.4, [ACTION.ENEMY_QUAKE]: 4.2 };

function isMagic(actor, motion) {
  return actor.role === "mage" || actor.role === "summoner" || motion === ACTION.ENEMY_QUAKE
    || (actor.role === "saint" && (actor === player || actor.onlinePeer || [ACTION.ULTIMATE, ACTION.SANCTUARY].includes(motion)));
}

function renderMP(mp = player.mp, maxMP = player.maxMP, asPercent = false) {
  const amount = Math.floor(mp + 1e-6);
  const shown = asPercent ? amount + "%" : amount + " / " + maxMP;
  if (mpGauge.max !== maxMP) mpGauge.max = maxMP;
  if (mpGauge.value !== amount) mpGauge.value = amount;
  if (mpCount.textContent !== shown) mpCount.textContent = shown;
}

function manaCost(motion) {
  if (motion === ACTION.ULTIMATE) return 12;
  return motion === characterCombat[player.role].superMove ? 23 : 0;
}

function canPay(motion) {
  const cost = manaCost(motion);
  if (player.mp >= cost) return true;
  attackFeedback.textContent = "MP가 부족합니다. 필요한 MP " + cost;
  return false;
}

function combatStats(actor) { return actor.stats ?? profiles[actor.role]; }

function refreshGrowth() {
  const rank = combatGrowth.rank(defeats);
  growthPanel.textContent = "성장 " + rank + "단계 · 다음까지 " + combatGrowth.toNextRank(defeats) + "명";
  if (rank === player.growthRank) return;
  const stats = combatGrowth.stats({ ...profiles[player.role], hp: maxPlayerHP }, rank);
  const hpGain = stats.hp - player.maxHP;
  const mpGain = stats.mp - player.maxMP;
  player.stats = stats;
  player.growthRank = rank;
  player.maxHP = stats.hp;
  player.maxMP = stats.mp;
  player.hp += hpGain;
  player.mp += mpGain;
  renderHP(player);
  renderMP();
}

function damage(attacker, victim, motion, impact, travel, knockback, cast = attacker.sequence?.cast) {
  const sameCombo = cast?.chain && victim.lastHitChain === cast.chain;
  if (!victim.hp || (victim.immune > 0 && !sameCombo) || invulnerable(victim)) return;
  const stats = combatStats(attacker);
  const defense = combatStats(victim);
  const rates = practiceSettings.combat;
  if (victim === player && Math.random() * 100 < Math.min(defense.luck * rates.evasionPerLuck, rates.evasionCap)) {
    damageNumbers.push({ amount: "회피", x: impact.x, y: impact.y - 8, remaining: 460, color: "#9fe8ff" });
    return;
  }
  const baseMotion = characterCombat[attacker.role].action(motion)?.baseMotion ?? motion;
  const damageMotion = baseMotion === ACTION.AIR_ATTACK && !stats[baseMotion] ? ACTION.ATTACK : baseMotion;
  const multiplier = (attacker === player ? multipliers.get(attacker.role)?.[damageMotion] : undefined)
    ?? stats[damageMotion] ?? encounterPower[motion];
  const basic = attacker === player && [ACTION.ATTACK, ACTION.DASH_ATTACK, ACTION.AIR_ATTACK].includes(baseMotion);
  const boost = basic ? 1 + (upgrades.basic ?? 0) * .2 : 1;
  const critical = attacker === player && Math.random() * 100 < Math.min(stats.luck * rates.criticalPerLuck, rates.criticalCap);
  const magical = isMagic(attacker, motion);
  const power = magical ? (attacker.encounter?.int ?? stats.int) : stats.str;
  const resistance = magical ? (victim.encounter?.ward ?? defense.ward) : (victim.encounter?.armor ?? defense.armor);
  const enemyBonus = attacker === player ? 0 : 1;
  const skillPower = attacker === player
    && (motion === ACTION.ULTIMATE || motion === characterCombat[attacker.role].superMove)
      ? skillDamagePower(power, multiplier * boost, critical)
      : power * multiplier * boost * (critical ? 1.5 : 1);
  const amount = Math.max(1, Math.round(skillPower - resistance + enemyBonus));
  const heavy = baseMotion !== ACTION.ATTACK || Boolean(cast?.lift);
  const step = attacker === player ? comboSteps.get(motion) : undefined;
  const fast = Boolean(step?.air || step?.next);
  const shove = knockback ?? (step?.next ? 0 : heavy ? 17 : 11);
  return applyDamage(attacker, victim, { amount, impact, travel, knockback: shove, cast, heavy, critical, fast, basic: comboSteps.has(motion) });
}

function applyDamage(attacker, victim, { amount, impact, travel, knockback = 17, cast, heavy, critical, batch = false, fast = false, basic = false }) {
  if(victim.guardMs>0)amount=Math.ceil(amount/2);
  soundImpact(cast, critical);
  const previousHP = victim.hp;
  victim.hp = Math.max(0, victim.hp - amount);
  if (victim === player && attackGrowth.onDamage(player, previousHP, growthDropPosition)) renderAttackGrowthStatus();
  victim.flash = 210;
  victim.impact = critical ? { ...impact, critical } : impact;
  victim.immune = 280;
  victim.lastHitChain = cast?.chain ?? null;
  if (!victim.hp && victim !== player) victim.retire = 1400;
  renderHP(victim);
  if (basic) victim.basicHits = (victim.basicHits ?? 0) + 1;
  const basicKnockback = basic && victim.basicHits >= 3;
  if (basicKnockback || cast?.lift || !victim.hp) victim.basicHits = 0;
  if (basicKnockback) knockback = Math.max(knockback, 32);
  const staysAirborne = victim === player && victim.hp > 0 && victim.air;
  const recoil = amount > 1 && !staysAirborne;
  const pushed = recoil && !victim.knockbackImmune;
  if (recoil || !victim.hp) {
    victim.shove = null;
    if (pushed) {
      const [x, y] = travel ?? [victim.x - attacker.x, victim.y - attacker.y];
      const distance = Math.hypot(x, y);
      const [dx, dy] = distance < .5 ? vectors[attacker.direction] : [x / distance, y / distance];
      victim.shove = { dx, dy, remaining: knockback };
    }
    victim.air = pushed && victim !== player && cast?.lift ? { ...cast.lift, elapsed: 0 } : null;
    victim.elevation = 0;
    const reaction = pushed && (!basic || basicKnockback || cast?.lift) ? ACTION.KNOCKBACK : ACTION.HIT;
    startSequence(victim, victim.hp ? reaction : ACTION.DOWN, victim.direction);
    if (recoil && !fast) hitStop = Math.max(hitStop, heavy ? 86 : 48);
  }
  if (amount > 1) shake = Math.max(shake, heavy ? 112 : 66);
  damageNumbers.push({ amount, critical, x: impact.x, y: impact.y - 8,
    remaining: critical ? criticalNumberLifetime : 510,
    color: victim === player ? "#ff9c8b" : heavy ? "#ffe18d" : "#fff1dd" });

  if (!player.hp) finishBattle("전투 패배");
  if (previousHP && !victim.hp && victim !== player) {
    defeats += 1;
    if (victim.encounter === ENCOUNTER.BOSS) bossDefeats += 1;
    if (victim.encounter?.reward) upgradeRewards += 1;
    recoveryPickups.enemyDefeated(victim, practiceSettings.drops);
    renderRecoveryPickupStatus();
    if (!batch) {
      refreshGrowth();
      renderEnemyCount();
      if (victim.encounter) renderHealthPanel();
    }
  }
  return true;
}

function strikeWithStorm(origin, amount) {
  const cast = { player: true, hit: false };
  const hits = [];
  for (const enemy of enemies) {
    if (!enemy.hp) continue;
    hits.push({ x: Math.round(enemy.x), y: Math.round(enemy.y) });
    applyDamage(player, enemy, { amount, impact: { x: enemy.x, y: enemy.y - enemy.elevation - 8 },
      travel: [enemy.x - origin.x, enemy.y - origin.y], cast, heavy: true, batch: true });
  }
  refreshGrowth();
  renderEnemyCount();
  renderHealthPanel();
  return hits;
}

function launchProjectile(actor) {
  if (result || !actor.hp || actor.sequence.launched) return;
  const shot = mageShot(actor, actor.motion, actor.direction);
  if (shot && actor.pose === shot.release) {
    actor.sequence.launched = true;
    shot.cast = actor.sequence.cast;
    shot.hitTargets = new Set();
    const outgoing = [shot];
    if (shot.cast.spread) {
      const pivotX = Math.round(actor.x);
      const pivotY = Math.round(actor.y - actor.elevation) - 15;
      const offset = playerAttackSpread.angle;
      for (const angle of [-offset, offset]) {
        const origin = rotatePoint(shot.x, shot.y, angle, pivotX, pivotY);
        const direction = rotatePoint(shot.dx, shot.dy, angle, 0, 0);
        outgoing.push({ ...shot, ...origin, dx: direction.x, dy: direction.y,
          angle: (shot.angle ?? 0) + angle, opacity: playerAttackSpread.sideOpacity });
      }
    }
    shot.cast.inFlight = outgoing.length;
    projectiles.push(...outgoing);
  }
}

function spreadContact(effects, hurt, victim) {
  for (const effect of effects) {
    const impact = contactPoint(effect, hurt, victim);
    if (impact) return impact;
  }
  return null;
}

function platformMeleeEffects(actor,victim,effects) {
  const height=victim.groundElevation??0;
  if(actor===player||actor.onlinePeer||height<=0||victim.air||!attackPathClear(actor,victim,obstacles))return [];
  const scale=1+Math.min(16,height)/40;
  return effects.map(effect=>{
    const px=effect.pivotX??actor.x,py=effect.pivotY??(actor.y-(actor.elevation??0)-15);
    const transform=box=>({x:px+(box.x-px)*scale,y:py+(box.y-py)*scale-height,width:box.width*scale,height:box.height*scale});
    return {...effect,bounds:transform(effect.bounds),layout:effect.layout?transform(effect.layout):undefined,pivotY:py-height,filled:true};
  });
}

function meleeHits(actor) {
  if (result || !actor.hp) return;
  const effects = attackEffects(actor);
  const sequence = actor.sequence;
  const shape = playerStrikeShape(actor);
  if (shape ? !frameBox(actor,actor.motion,actor.direction,actor.pose,"hitbox") : !effects[0]?.active) return;
  const contact = hurt => shape ? strikeShapeContact(shape, hurt) : null;
  const hits = [];
  for (const victim of actor === player ? enemies : [player]) {
    const hurt = victim.hp && currentBox(victim, "hurtbox");
    if (!hurt || sequence.hit.has(victim)) continue;
    const impact = shape ? contact(hurt) : spreadContact([...effects,...platformMeleeEffects(actor,victim,effects)], hurt, victim);
    if (!impact) continue;
    hits.push({ victim, impact });
  }
  for (const { victim, impact } of sequence.behavior.orderHits(actionWorld, actor, hits)) {
    sequence.hit.add(victim);
    const knockback = actor.role === "saint" && actor.motion === ACTION.ULTIMATE ? 29
      : sequence.behavior.knockbackForHit(sequence.landedHits);
    if (damage(actor, victim, actor.motion, impact,
      ["swordsman", "monk"].includes(actor.role) && actor.motion === ACTION.ULTIMATE ? vectors[actor.direction] : undefined, knockback)) sequence.landedHits += 1;
  }
  if (actor !== player) return;
  for (const target of targets) {
    if (sequence.hit.has(target) || !(shape ? contact(targetBox(target)) : spreadContact(effects, targetBox(target)))) continue;
    sequence.hit.add(target);
    target.flash = actor.motion === ACTION.ULTIMATE ? 270 : 190;
    soundImpact(sequence.cast);
  }
}

function insideGround(point, area) {
  const { x, y, rx, ry, dx, dy, from, to, halfWidth } = area;
  if (from !== undefined) {
    const px = point.x - x;
    const py = point.y - y;
    const forward = px * dx + py * dy;
    return forward >= from && forward <= to && Math.abs(px * dy - py * dx) <= halfWidth;
  }
  const px = Math.round(point.x) - x, py = Math.round(point.y) - y;
  return (px / rx) ** 2 + (py / ry) ** 2 <= 1
    || (area.beamLength > 0 && ((Math.abs(px) <= area.beamLength && Math.abs(py) <= area.beamHalfWidth)
      || (Math.abs(py) <= (area.beamVerticalLength ?? area.beamLength) && Math.abs(px) <= area.beamHalfWidth)));
}

function groundVictims(actor, area) {
  return (actor === player ? enemies : [player]).filter(victim => victim.hp && victim.elevation-(victim.groundElevation??0) <= 1 && insideGround(victim, area));
}

function groundHits(actor, area, knockback, travel) {
  if (result || !actor.hp) return;
  const { hit } = actor.sequence;
  for (const victim of groundVictims(actor, area)) {
    if (victim.immune > 0 || hit.has(victim) || invulnerable(victim)) continue;
    hit.add(victim);
    damage(actor, victim, actor.motion, { x: Math.round(victim.x), y: Math.round(victim.y) - 6 },
      travel ?? [victim.x - area.x, victim.y - area.y], knockback);
  }
  if (actor !== player) return;
  for (const target of targets) {
    if (!insideGround(target, area) || hit.has(target)) continue;
    hit.add(target);
    target.flash = 270;
    soundImpact(actor.sequence.cast);
  }
}

function pullGroundVictims(actor, area, distance) {
  for (const victim of groundVictims(actor, area)) {
    if (invulnerable(victim)) continue;
    const dx = area.x - victim.x;
    const dy = area.y - victim.y;
    const scale = Math.min(1, distance / Math.max(1, Math.hypot(dx, dy)));
    const body = frameBox(victim, victim.motion, victim.direction, victim.pose, "body");
    moveBy(victim, dx * scale, dy * scale, body);
    victim.waypoint = null;
  }
}

function isAttack(motion) {
  return Boolean(actionBehaviors.get(motion)?.attack);
}

function suspended() { return paused || !upgradePanel.hidden; }

function showUpgrade() {
  if (result || !upgradeRewards || !upgradePanel.hidden) return;
  const choices = [
    ["기본기 단련", "기본 공격 위력 20% 증가", "basic"],
    ["정신 집중", "S 필살기 쿨타임 15% 감소", "ultimate"],
    roleUpgrades[player.role],
  ];
  upgradeOptions.replaceChildren(...choices.map(([name, description, id], index) => {
    const button = document.createElement("button");
    const label = document.createElement("strong");
    const detail = document.createElement("small");
    button.type = "button";
    button.setAttribute("aria-keyshortcuts", String(index + 1));
    label.textContent = (index + 1) + " · " + name;
    detail.textContent = description;
    button.append(label, detail);
    button.addEventListener("click", () => {
      if (upgradePanel.hidden) return;
      upgrades[id] = (upgrades[id] ?? 0) + 1;
      upgradeRewards -= 1;
      upgradePanel.hidden = true;
      clearInputs();
      refreshControls();
      refreshMultipliers();
      if (upgradeRewards) showUpgrade();
      else canvas.focus({ preventScroll: true });
    });
    return button;
  }));
  upgradePanel.hidden = false;
  clearInputs();
  refreshControls();
  upgradeOptions.firstElementChild.focus({ preventScroll: true });
}

function refreshAttackButtons() {
  for (const button of attackButtons) {
    const available = player.role && clipFor(player, button.dataset.action);
    button.hidden = !available;
    const shown = comboSteps.has(player.motion) ? ACTION.ATTACK : player.motion;
    button.toggleAttribute("data-active", shown === button.dataset.action);
    button.toggleAttribute("data-queued", pendingAttack?.button === button.dataset.action);
    const wait = cooldowns[button.dataset.action] || 0;
    const label = button.querySelector(".skill-cooldown");
    if (label) {
      label.hidden = wait <= 0;
      const text = (Math.ceil(wait / 100) / 10).toFixed(1) + "초";
      if (label.textContent !== text) label.textContent = text;
    }
    button.disabled = !available || !player.hp || Boolean(result) || suspended() || wait > 0;
  }
  jumpButton.toggleAttribute("data-active", Boolean(player.air));
  jumpButton.toggleAttribute("data-queued", pendingAttack?.action === ACTION.JUMP);
}

function refreshControls() {
  refreshAttackButtons();
  pauseButton.disabled = !player.role || Boolean(result) || !upgradePanel.hidden;
  pauseButton.firstChild.nodeValue = paused ? "계속하기 " : "일시정지 ";
  pausePanel.hidden = !paused;
  canvas.parentElement.classList.toggle("is-paused", suspended());
  for (const button of directionButtons) button.disabled = !player.role || suspended() || Boolean(result);
  for (const button of roleList.children) button.disabled = suspended();
  jumpButton.disabled = !player.role || suspended() || Boolean(result) || !clipFor(player, ACTION.JUMP);
  swordCombos.hidden = player.role !== "swordsman" || !clipFor(player, ACTION.DASH_ATTACK);
}

function setPaused(next) {
  if (!player.role || result || !upgradePanel.hidden || paused === next) return;
  paused = next;
  clearInputs();
  if (pendingAttack?.continuation) resetAttackCombo();
  pendingAttack = undefined;
  attackFeedback.textContent = "";
  refreshControls();
  (paused ? resumeButton : canvas).focus({ preventScroll: true });
}

function resetAttackCombo() {
  playerCombo.reset();
  if (!pendingAttack?.continuation) return;
  pendingAttack = undefined;
  attackFeedback.textContent = "";
  refreshAttackButtons();
}

function renderComboFeedback() {
  const step = comboSteps.get(playerCombo.action);
  comboFeedback.hidden = !step;
  if (!step) return;
  const attackKey=playKeyboard.label(ACTION.ATTACK);
  let text = (step.index + 1) + "/3 " + step.name;
  if (step.next) text += playerCombo.requested?" · 다음 타 입력됨":playerCombo.cast?.hit
    ? " · "+attackKey+"를 눌러 다음 타 · "+(Math.ceil((playerCombo.windowMs??0)/100)/10).toFixed(1)+"초"
    : " · 적중 후 "+attackKey+"를 다시 눌러 연계";
  if (comboFeedback.textContent !== text) comboFeedback.textContent = text;
}

function startSequence(actor, motion, direction, continuation) {
  const clip = clipFor(actor, motion, direction);
  loadClip(clip);
  actor.motion = motion;
  actor.direction = direction;
  actor.time = 0;
  actor.pose = 0;
  const behavior = characterCombat[actor.role].action(motion);
  if (motion === ACTION.AIR_ATTACK && actor.air) actor.air.comboUsed = true;
  if (actor === player && !comboSteps.has(motion)) resetAttackCombo();
  const air = comboSteps.get(motion)?.air;
  const cast = behavior.attack ? { player: actor === player, hit: false, chain: null,
    lift: air ? null : behavior.variant?.lift, spread: !air && actor === player && attackGrowth.active } : null;
  if (actor === player) {
    const chain = playerCombo.start(motion, continuation, cast, direction);
    if (cast) cast.chain = chain;
  }
  actor.sequence = { clip, behavior, elapsed: 0, remaining: clip.frames[0].ms,
    hit: behavior.attack ? new Set() : null, landedHits: 0,
    cast };
  behavior.start(actionWorld, actor);
  if (actor === player) {
    lastTap = undefined;
    const cost = manaCost(motion);
    if (cost) {
      actor.mp -= cost;
      renderMP();
      combatAudio.play(COMBAT_SOUND.SKILL);
    }
    if (behavior.cooldown) {
      const rank = motion === ACTION.ULTIMATE ? upgrades.ultimate : motion === ACTION.WHIRLWIND ? upgrades.whirlwind : 0;
      cooldowns[motion] = Math.round(behavior.cooldown * .85 ** (rank ?? 0));
    }
    refreshAttackButtons();
  } else if (encounterActions.has(motion)) {
    combatAudio.play(COMBAT_SOUND.WARNING);
  }
  if (behavior.instant) {
    actor.sequence = null;
    actor.motion = ACTION.IDLE;
    actor.pose = 0;
    actor.time = 0;
    return;
  }
  behavior.frame(actionWorld, actor);
}

function endSequence(actor, interrupted = false) {
  if (!actor.sequence.launched) finishAttackCast(actor.sequence.cast);
  if (actor === player) {
    if (interrupted) resetAttackCombo();
    else playerCombo.finish(actor.motion);
  }
  if (!interrupted && actor.hp && actor.encounter && encounterActions.has(actor.motion)) {
    actor.recoveryIn = combatPacing.encounterRecovery;
  }
  actor.sequence = null;
  if (actor.motion === ACTION.DOWN) return;
  actor.motion = ACTION.IDLE;
  actor.pose = 0;
  actor.time = 0;
  if (actor === player) refreshAttackButtons();
}

function moveAction(actor, elapsed, { rush = false, speedMultiplier, throughActors = false, steer = false, sweep = false, turn = false }) {
  const input = steer ? getInput() : null;
  if (turn && input && actor.direction !== input.direction) {
    actor.direction = input.direction;
    actor.sequence.clip = clipFor(actor);
  }
  const [x, y] = input ? [input.x, input.y] : vectors[actor.direction];
  const distance = combatStats(actor).speed * (speedMultiplier ?? (rush ? kit.dash.speedMultiplier : actor.air?.terrain ? 2 : 1)) * elapsed / 1000;
  const stages = sweep ? Math.max(1, Math.ceil(distance / 2)) : 1;
  const travel = distance / stages;
  const body = frameBox(actor, actor.motion, actor.direction, actor.pose, "body");
  for (let i = 0; i < stages; i += 1) {
    const moved = moveBy(actor, x * travel, y * travel, body, throughActors);
    if (moved > 0 && sweep) actor.sequence.behavior.frame(actionWorld, actor);
    if (rush && moved + .01 < travel) return false;
  }
  return true;
}

function advanceSequence(actor, elapsed) {
  let animationTime = combatPacing.animationTime(elapsed);
  while (actor.sequence) {
    const sequence = actor.sequence;
    const slice = Math.min(animationTime, sequence.remaining);
    if (slice > 0 && !sequence.behavior.step(actionWorld, actor, slice)) {
      endSequence(actor, true);
      return 0;
    }
    animationTime -= slice;
    sequence.elapsed += slice;
    sequence.remaining -= slice;
    if (sequence.remaining > 0) return 0;
    if (actor.pose + 1 === sequence.clip.frames.length) {
      endSequence(actor);
      break;
    }
    actor.pose += 1;
    sequence.remaining = sequence.clip.frames[actor.pose].ms;
    sequence.behavior.frame(actionWorld, actor);
  }
  return combatPacing.realTime(animationTime);
}

const navigationStep = 16;
const navigationNodes = new Map();
let reinforcementSites;

function obstacleAt(x, y) {
  const body = { x: x - 8, y: y - 5, width: 16, height: 11 };
  return body.x < field.left || body.y < field.top || body.x + body.width > field.right ||
    body.y + body.height > field.bottom || obstacles.some(obstacle => overlaps(body, obstacle));
}

function rebuildNavigation() {
  navigationNodes.clear();
  for (let y = field.top + 8; y <= field.bottom - 8; y += navigationStep) {
    for (let x = field.left + 8; x <= field.right - 8; x += navigationStep) {
      if (!obstacleAt(x, y)) navigationNodes.set(x + "," + y, { x, y });
    }
  }
  reinforcementSites = [...navigationNodes.values()].filter(point =>
    !(point.x > 112 && point.x < W - 112 && point.y > 80 && point.y < H - 40));
}
rebuildNavigation();

class ReinforcementPlanner {
  constructor(origin, enemies) {
    this.crowd = new Uint32Array(reinforcementSites.length);
    this.distanceScores = reinforcementSites.map(point => {
      const distance = Math.hypot(point.x - origin.x, point.y - origin.y);
      return { ring: Math.abs(distance - 126), closePenalty: Math.max(0, 76 - distance) * 5 };
    });
    this.occupy(origin);
    for (const enemy of enemies) {
      if (enemy.hp) this.occupy(enemy);
    }
  }

  occupy(actor) {
    for (let index = 0; index < reinforcementSites.length; index += 1) {
      const point = reinforcementSites[index];
      const dx = point.x - actor.x;
      const dy = point.y - actor.y;
      const squared = dx * dx + dy * dy;
      const edge = 27 ** 2;
      if (squared < edge - 1e-9 || (squared <= edge + 1e-9 && Math.hypot(dx, dy) < 27)) this.crowd[index] += 1;
    }
  }

  reserve() {
    let chosen = 0;
    let best = Infinity;
    for (let index = 0; index < reinforcementSites.length; index += 1) {
      const { ring, closePenalty } = this.distanceScores[index];
      const score = 1000 * this.crowd[index] + ring + closePenalty;
      if (score < best) {
        chosen = index;
        best = score;
      }
    }
    const position = reinforcementSites[chosen] ?? enemySpawns[0];
    this.occupy(position);
    return position;
  }
}

function nearestNode(point, visible = false) {
  let best;
  let distance = Infinity;
  for (const node of navigationNodes.values()) {
    const squared = (node.x - point.x) ** 2 + (node.y - point.y) ** 2;
    if (squared < distance && (!visible || clearPath(point, node))) {
      best = node;
      distance = squared;
    }
  }
  return best;
}

function renderEnemyCount() {
  enemyCount.textContent = "남은 적 " + enemies.filter(enemy => enemy.hp > 0).length + "명";
  waveStatus.textContent = "증원 " + wave + "회 · 처치 " + defeats + " · 보스 " + bossDefeats;
}

function encountersFor(wave) {
  if (!wave) return [];
  const encounters = [];
  if (wave % 3 === 0) encounters.push(ENCOUNTER.ELITE);
  if (wave % 5 === 0) encounters.push(ENCOUNTER.BOSS);
  return encounters;
}

function addEnemies(initial, planner) {
  const additions = initial ? [] : encountersFor(wave);
  const roles = Object.keys(kit.classes).filter(role => role !== player.role);
  const count = initial ? enemySpawns.length
    : combatGrowth.reinforcementCount(wave, additions.includes(ENCOUNTER.BOSS), practiceSettings.waveWeights);
  for (let index = 0; index < count; index += 1) {
    const role = roles[index % roles.length];
    const encounter = additions[index];
    const stats = !initial && !encounter ? combatGrowth.reinforcementStats({ ...profiles[role], hp: maxEnemyHP }, wave) : null;
    const position = initial ? enemySpawns[index] : planner.reserve();
    const enemy = createActor(encounter?.role ?? role, position, encounter?.hp ?? stats?.hp ?? maxEnemyHP);
    enemy.encounter = encounter ?? null;
    enemy.knockbackImmune = encounter?.knockbackImmune ?? false;
    enemy.stats = stats;
    enemy.palette = spritePalettes.enemy(index, wave, player.palette);
    enemy.readyIn = combatPacing.enemySpawnDelay(index);
    enemies.push(enemy);
  }
}

function advanceReinforcements(elapsed) {
  if (result) return;
  untilReinforcement -= elapsed;
  if (untilReinforcement <= 0) {
    const planner = new ReinforcementPlanner(player, enemies);
    do {
      wave += 1;
      addEnemies(false, planner);
      untilReinforcement += practiceSettings.timings.waveSeconds * 1000;
    } while (untilReinforcement <= 0);
    renderHealthPanel();
    renderEnemyCount();
  }
  const next = encountersFor(wave + 1);
  const text = "다음 증원까지 " + Math.ceil(untilReinforcement / 1000) + "초"
    + (next.length ? " · " + next.map(unit => unit.name).join(" · ") : "");
  if (nextReinforcement.textContent !== text) nextReinforcement.textContent = text;
}

function clearPath(from, to) {
  const steps = Math.max(1, Math.ceil(Math.hypot(to.x - from.x, to.y - from.y) / 7));
  for (let i = 1; i <= steps; i += 1) {
    if (obstacleAt(from.x + (to.x - from.x) * i / steps, from.y + (to.y - from.y) * i / steps)) return false;
  }
  return true;
}

function growthDropPosition(actor) {
  let landing;
  let best = Infinity;
  for (const spot of navigationNodes.values()) {
    const distance = Math.hypot(spot.x - actor.x, spot.y - actor.y);
    if (distance < 20 || distance > 55) continue;
    const score = Math.abs(distance - 30);
    if (score >= best || !clearPath(actor, spot)) continue;
    best = score;
    landing = spot;
  }
  return landing ?? nearestNode(actor, true) ?? { x: actor.x, y: actor.y };
}

function waypointFor(enemy) {
  const start = nearestNode(enemy, true);
  const goal = nearestNode(player, true);
  if (!start || !goal) return null;
  const queue = [start];
  const route = new Map([[start, null]]);
  for (let i = 0; i < queue.length && !route.has(goal); i += 1) {
    const node = queue[i];
    for (const [dx, dy] of Object.values(cardinalVectors)) {
      const next = navigationNodes.get((node.x + dx * navigationStep) + "," + (node.y + dy * navigationStep));
      if (!next || route.has(next) || !clearPath(node, next)) continue;
      route.set(next, node);
      queue.push(next);
    }
  }
  for (let node = goal; node && route.has(node); node = route.get(node)) {
    if (clearPath(enemy, node)) return node;
  }
  return start;
}

function facing(x, y, fallback) {
  if (!x && !y) return fallback;
  const width = Math.abs(x);
  const height = Math.abs(y);
  const split = Math.SQRT2 - 1;
  if (height < width * split) return x > 0 ? "east" : "west";
  const vertical = y > 0 ? "south" : "north";
  return width < height * split ? vertical : vertical + (x > 0 ? "east" : "west");
}

function pointToward(actor, point) {
  const x = point.x - actor.x;
  const y = point.y - actor.y;
  const distance = Math.hypot(x, y);
  return { x: distance > 1 ? x / distance : 0, y: distance > 1 ? y / distance : 0, direction: facing(x, y, actor.direction) };
}

function meleeReach(actor, direction, victim, hurt) {
  return clipFor(actor, ACTION.ATTACK, direction).frames.some((frame, pose) => {
    if(!frame.boxes.hitbox)return false;
    const effect=attackEffect(actor,ACTION.ATTACK,direction,pose);
    return effect && spreadContact([effect,...platformMeleeEffects(actor,victim,[effect])],hurt,victim);
  });
}

function projectileReach(actor, direction, victim, hurt) {
  const shot = mageShot(actor, ACTION.ATTACK, direction);
  if (!shot?.active) return false;
  const steps = Math.max(1, Math.ceil(shot.remaining / 4));
  const distance = shot.remaining / steps;
  for (let i = 0; i <= steps; i += 1) {
    if (contactPoint(projectileEffect(shot), hurt, victim)) return true;
    shot.x += shot.dx * distance;
    shot.y += shot.dy * distance;
  }
  return false;
}

const actionWorld = {
  meleeHits, groundHits, pullGroundVictims, castHeal, castGuard,
  launchProjectile, move: moveAction, meleeReach, projectileReach,
  frameBox, drawAttackEffect, drawAttackHitbox, insideGround, threatLane, laneArea, advanceCharge,
  directionVector: direction => vectors[direction],
  attackRangeScale,
  upgradeRank: (actor, name) => actor === player ? (upgrades[name] ?? 0) : 0,
};

function raySpan(position, delta, start, end) {
  if (!delta) return position > start && position < end ? [-Infinity, Infinity] : null;
  const a = (start - position) / delta;
  const b = (end - position) / delta;
  return [Math.min(a, b), Math.max(a, b)];
}

function threatLane(actor, direction, distance, halfWidth) {
  const [dx, dy] = vectors[direction];
  const body = frameBox(actor, actor.motion, actor.direction, actor.pose, "body");
  if (dx) distance = Math.min(distance, Math.abs(moveAlong(actor, 0, dx * distance, body, []) - actor.x) / Math.abs(dx));
  if (dy) distance = Math.min(distance, Math.abs(moveAlong(actor, 1, dy * distance, body, []) - actor.y) / Math.abs(dy));
  if (body) {
    for (const solid of obstacles) {
      const x = raySpan(actor.x, dx, solid.x - body.x - body.width, solid.x + solid.width - body.x);
      const y = raySpan(actor.y, dy, solid.y - body.y - body.height, solid.y + solid.height - body.y);
      if (!x || !y) continue;
      const enter = Math.max(x[0], y[0]);
      if (enter >= 0 && Math.min(x[1], y[1]) > enter) distance = Math.min(distance, enter);
    }
  }
  return { x: actor.x, y: actor.y, dx, dy, halfWidth, distance, traveled: 0 };
}

function laneArea({ x, y, dx, dy, halfWidth }, from, to) { return { x, y, dx, dy, halfWidth, from, to }; }

function advanceCharge(actor, fraction, knockback) {
  const lane = actor.sequence.threat;
  const before = lane.traveled;
  lane.traveled = Math.min(lane.distance, lane.traveled + lane.distance * fraction);
  const dx = lane.x + lane.dx * lane.traveled - actor.x;
  const dy = lane.y + lane.dy * lane.traveled - actor.y;
  const body = frameBox(actor, actor.motion, actor.direction, actor.pose, "body");
  moveBy(actor, dx, dy, body, true);
  const reached = Math.max(0, (actor.x - lane.x) * lane.dx + (actor.y - lane.y) * lane.dy);
  const ahead = Math.min(lane.distance, reached + 7);
  lane.activeArea = laneArea(lane, Math.min(before, reached), ahead);
  groundHits(actor, lane.activeArea, knockback, [lane.dx, lane.dy]);
}

function attackEnvelope(role, direction) {
  const key = role + "/" + direction;
  const cached = enemyAttackBounds.get(key);
  if (cached) return cached;

  const probe = { role, direction, x: 0, y: 0, elevation: 0 };
  const clip = clipFor(probe, ACTION.ATTACK, direction);
  if (!clip.fxSheet || !sheets.has(clip.fxSheet)) return null;

  let areas;
  if (characterCombat[role].action(ACTION.ATTACK).projectile) {
    const shot = mageShot(probe, ACTION.ATTACK, direction);
    if (!shot?.active) return null;
    const end = { ...shot, x: shot.x + shot.dx * shot.remaining, y: shot.y + shot.dy * shot.remaining };
    areas = [projectileEffect(shot).bounds, projectileEffect(end).bounds];
  } else {
    areas = clip.frames.flatMap((frame, pose) => {
      const effect = frame.boxes.hitbox && attackEffect(probe, ACTION.ATTACK, direction, pose);
      return effect?.active ? [effect.bounds] : [];
    });
  }
  if (!areas.length) return null;

  // Sprite origins and moving projectile bounds round independently.
  const padding = 2;
  const bounds = {
    left: Math.min(...areas.map(box => box.x)) - padding,
    top: Math.min(...areas.map(box => box.y)) - padding,
    right: Math.max(...areas.map(box => box.x + box.width)) + padding,
    bottom: Math.max(...areas.map(box => box.y + box.height)) + padding,
  };
  enemyAttackBounds.set(key, bounds);
  return bounds;
}

function attackDirection(enemy) {
  const dx = player.x - enemy.x;
  const dy = player.y - enemy.y;
  if (dx * dx + dy * dy > 110 ** 2) return undefined;
  const hurt = currentBox(player, "hurtbox");
  if (!hurt) return undefined;
  const x = Math.round(enemy.x);
  const y = Math.round(enemy.y) - Math.round(enemy.elevation);
  const preferred = facing(dx, dy, enemy.direction);
  const behavior = characterCombat[enemy.role].action(ACTION.ATTACK);
  for (const direction of attackDirectionOrder[preferred]) {
    const bounds = attackEnvelope(enemy.role, direction);
    if (!(player.groundElevation>0) && bounds && (x + bounds.right <= hurt.x || x + bounds.left >= hurt.x + hurt.width ||
      y + bounds.bottom <= hurt.y || y + bounds.top >= hurt.y + hurt.height)) continue;
    if (behavior.canReach(actionWorld, enemy, direction, player, hurt)) return direction;
  }
  return undefined;
}

function updateEnemy(enemy, elapsed, index) {
  if(player.stealthMs>0) {
    enemy.waypoint=null;
    walk(enemy,{x:0,y:0,direction:enemy.direction},elapsed,combatPacing.enemyMoveSpeed(enemy));
    return;
  }
  if (enemy.recoveryIn > 0) return;
  const encounters = enemy.encounter?.patterns;
  const directPath = attackPathClear(enemy, player,obstacles);
  let motion = ACTION.ATTACK;
  let aim;
  if (encounters) {
    const preferred = pointToward(enemy, player).direction;
    const headings = [preferred, ...Object.keys(vectors).filter(direction => direction !== preferred)];
    for (let i = 0; i < encounters.length && !aim; i += 1) {
      const pattern = (enemy.pattern + i) % encounters.length;
      const candidate = encounters[pattern];
      aim = headings.find(direction => encounterActions.get(candidate).canReach(actionWorld, enemy, direction, player));
      if (aim) {
        motion = candidate;
        if (enemy.readyIn <= 0) enemy.pattern = (pattern + 1) % encounters.length;
      }
    }
  } else if (directPath) {
    aim = attackDirection(enemy);
  }
  if (aim) {
    if (enemy.readyIn <= 0) {
      enemy.readyIn = combatPacing.enemyAttackDelay(enemy, index);
      startSequence(enemy, motion, aim);
    } else {
      walk(enemy, { x: 0, y: 0, direction: aim }, elapsed, combatPacing.enemyMoveSpeed(enemy));
    }
    return;
  }
  let goal = player;
  if (!directPath) {
    if (enemy.repathIn <= 0 || !enemy.waypoint || Math.hypot(enemy.x - enemy.waypoint.x, enemy.y - enemy.waypoint.y) < 4) {
      enemy.waypoint = waypointFor(enemy);
      enemy.repathIn = 220;
    }
    goal = enemy.waypoint ?? enemy;
  }
  walk(enemy, pointToward(enemy, goal), elapsed, combatPacing.enemyMoveSpeed(enemy));
}

function getInput() {
  const active = [...keys.values(), ...touches.values()].sort((a, b) => b.order - a.order);
  const held = new Set(active.map(input => input.direction));
  const dx = Number(held.has("east")) - Number(held.has("west"));
  const dy = Number(held.has("south")) - Number(held.has("north"));
  const norm = Math.hypot(dx, dy) || 1;
  return { x: dx / norm, y: dy / norm, direction: facing(dx, dy, player.direction) };
}

function advanceRecovery(elapsed) {
  const active = !result && player.hp > 0 && player.hp < player.maxHP && !enemies.some(enemy => enemy.hp > 0);
  recoveryStatus.hidden = !active;
  if (!active) {
    recovery = 0;
    return;
  }
  recovery += recoveryPerSecond * elapsed / 1000;
  const amount = Math.floor(recovery);
  if (amount > 0) {
    recovery -= amount;
    heal(player, amount);
  }
}

function moveReaction(actor, elapsed) {
  if (actor.air?.terrain) {
    advanceTerrainHeight(actor,combatPacing.realTime(elapsed),obstacles);
    if(actor.jumpMs==null){actor.air=null;if(actor===player&&comboSteps.get(playerCombo.action)?.air)resetAttackCombo();if(actor.motion===ACTION.JUMP&&actor.sequence)endSequence(actor);if(actor===player)refreshAttackButtons();}
    else actor.air.elapsed=combatPacing.animationTime(actor.jumpMs);
  } else if (actor.air) {
    actor.air.elapsed += elapsed;
    const time = Math.min(1, actor.air.elapsed / actor.air.duration);
    actor.elevation = 4 * (actor.air.peak ?? 32) * time * (1 - time);
    if (time === 1) {
      actor.air = null;
      if (actor === player) refreshAttackButtons();
    }
  }
  if (!actor.shove) return;
  const push = actor.shove;
  const amount = Math.min(push.remaining, elapsed * .115);
  const body = frameBox(actor, actor.motion, actor.direction, actor.pose, "body");
  const moved = moveBy(actor, push.dx * amount, push.dy * amount, body);
  push.remaining -= moved;
  if (push.remaining <= .05 || moved + .01 < amount) actor.shove = null;
}

function update(elapsed) {
  enemyCollisionGrid = enemies.length >= collisionGridThreshold ? new EnemyCollisionGrid(enemies) : undefined;
  try {
    advanceBattle(elapsed);
  } finally {
    enemyCollisionGrid = undefined;
  }
}

function renderStormPickupStatus() {
  const seconds = Math.ceil(stormPickups.remaining / 1000);
  const available = stormPickups.items.length;
  const label = available ? "폭풍 결정 " + available + "개 · 다음 " : "폭풍 결정 투하까지 ";
  const text = label + seconds + "초";
  if (stormPickupStatus.textContent !== text) {
    stormPickupStatus.textContent = text;
    stormPickupStatus.toggleAttribute("data-available", available > 0);
  }
}

function renderRecoveryPickupStatus(count = recoveryPickups.items.length) {
  recoveryPickupStatus.hidden = count === 0;
  const text = "바닥의 물약 " + count + "개";
  if (recoveryPickupStatus.textContent !== text) recoveryPickupStatus.textContent = text;
}

function renderPotionBar(inventory, enabled) {
  for (const button of potionButtons) {
    const kind = potionSlotKinds[Number(button.dataset.potionSlot) - 1];
    const count = inventory?.[kind] ?? 0;
    button.disabled = !enabled || count === 0;
    const output = button.querySelector("output");
    if (output && output.textContent !== String(count)) output.textContent = count;
  }
}

function showPotionFeedback(message) {
  potionFeedback.hidden = !message;
  if (potionFeedback.textContent !== message) potionFeedback.textContent = message;
}

function localPotionMessage(message) {
  localPotionFeedbackTime = 2000;
  showPotionFeedback(message);
}

function applyPracticePotion(kind) {
  const potion = potionKinds[kind];
  if (kind === "health") {
    if (!healWithEffect(player, potion.amount)) return false;
  } else {
    if (player.mp >= player.maxMP) return false;
    player.mp = Math.min(player.maxMP, player.mp + potion.amount);
    renderMP();
  }
  localPotionMessage(potion.name + " 자동 사용");
  return true;
}

function renderAttackGrowthStatus() {
  const countdown = attackGrowth.active ? "3방향 공격 " + Math.ceil(attackGrowth.remaining / 1000) + "초" : "";
  const marker = attackGrowth.item ? "성장 결정" : "";
  const cooldown = attackGrowth.dropCooldownRemaining > 0
    ? "결정 쿨타임 " + Math.ceil(attackGrowth.dropCooldownRemaining / 1000) + "초" : "";
  const text = [countdown, marker, cooldown].filter(Boolean).join(" · ");
  if (attackGrowthStatus.textContent !== text) attackGrowthStatus.textContent = text;
  attackGrowthStatus.hidden = !text;
}

function advanceBattle(elapsed) {
  if(comboSteps.get(playerCombo.action)?.air&&!player.air)resetAttackCombo();
  const follow = playerCombo.advance(elapsed);
  if (follow && !result) {
    if (player.sequence) endSequence(player);
    queuePlayerAction(follow.action, ACTION.ATTACK, follow.direction, follow.continuation);
  }
  const animationTime = combatPacing.animationTime(elapsed);
  for (const number of damageNumbers) number.remaining -= animationTime;
  damageNumbers = damageNumbers.filter(number => number.remaining > 0);
  for (const target of targets) target.flash = Math.max(0, target.flash - animationTime);
  const actors = [player, ...enemies];
  for (const actor of actors) {
    actor.flash = Math.max(0, actor.flash - animationTime);
    actor.immune = Math.max(0, actor.immune - elapsed);
    actor.protectionMs = Math.max(0, (actor.protectionMs ?? 0) - elapsed);
    actor.stealthMs = actor.hp ? Math.max(0,(actor.stealthMs ?? 0)-elapsed) : 0;
    actor.guardMs = Math.max(0, (actor.guardMs ?? 0) - elapsed);
    advanceSpirits(actor,elapsed);
    actor.readyIn -= elapsed;
    actor.recoveryIn = Math.max(0, actor.recoveryIn - elapsed);
    actor.repathIn -= elapsed;
    if (!actor.hp && actor !== player) actor.retire -= animationTime;
    moveReaction(actor, animationTime);
  }
  if (player.sequence) runPendingAttack();
  for (const [index, actor] of actors.entries()) {
    const remaining = actor.sequence ? advanceSequence(actor, elapsed) : elapsed;
    if (result || !actor.hp || actor.sequence || remaining <= 0) continue;
    if (actor === player) {
      if (!runPendingAttack()) walk(player, getInput(), remaining, combatStats(player).speed*(player.air?.terrain?2:1));
    }
    else updateEnemy(actor, remaining, index - 1);
  }
  if (enemies.some(enemy => !enemy.hp && enemy.retire <= 0)) {
    enemies = enemies.filter(enemy => enemy.hp || enemy.retire > 0);
  }
  advanceProjectiles(animationTime);
  stormPickups.advanceEffect(animationTime);
  if (!result && stormPickups.collect(player, strikeWithStorm)) renderStormPickupStatus();
  if (!result && recoveryPickups.update(elapsed, player, applyPracticePotion)) renderRecoveryPickupStatus();
  if (localPotionFeedbackTime > 0 && (localPotionFeedbackTime -= elapsed) <= 0) showPotionFeedback("");
  advanceRecovery(elapsed);
  if (!result && player.mp < player.maxMP) {
    player.mp = Math.min(player.maxMP, player.mp + mpRecoveryPerSecond * elapsed / 1000);
    renderMP();
  }
  showUpgrade();
}

function tick(time) {
  requestAnimationFrame(tick);
  if (suspended()) return;
  const elapsed = previousTime === undefined ? 0 : time - previousTime;
  previousTime = time;
  if (result) {
    const step = Math.min(50, elapsed);
    shake = Math.max(0, shake - step);
    if (player.motion === ACTION.DOWN && player.sequence) advanceSequence(player, step);
    draw();
    return;
  }
  if (!document.hidden) {
    advanceReinforcements(elapsed);
    stormPickups.advance(elapsed, player, navigationNodes.values());
    renderStormPickupStatus();
    attackGrowth.advance(elapsed, player);
    renderAttackGrowthStatus();
    if (Object.values(cooldowns).some(Boolean)) {
      for (const action of Object.keys(cooldowns)) cooldowns[action] = Math.max(0, cooldowns[action] - elapsed);
      refreshAttackButtons();
    }
  }
  const step = Math.min(50, elapsed);
  const stopped = Math.min(hitStop, step);
  hitStop -= stopped;
  shake = Math.max(0, shake - step);
  if (step > stopped) update(step - stopped);
  renderComboFeedback();
  draw();
}

function updateButtons() {
  const pressed = new Set([...keys.values(), ...touches.values()].map(entry => entry.direction));
  for (const button of directionButtons) button.toggleAttribute("data-held", pressed.has(button.dataset.direction));
}

function clearInputs() {
  keys.clear();
  touches.clear();
  lastTap = undefined;
  previousTime = undefined;
  updateButtons();
  onlineBattle?.releaseInputs();
}

function pressDirection(source, key, direction) {
  if (source.has(key) || suspended() || result || !player.role) return;
  const held = [...keys.values(), ...touches.values()].some(input => input.direction === direction);
  source.set(key, { direction, order: ++order });
  updateButtons();
  if (onlineBattle) {
    onlineBattle.pressDirection(held);
    return;
  }
  if (held || player.sequence) return;
  const now = performance.now();
  const heading = getInput().direction;
  if (kit.dash && lastTap?.direction === heading && now - lastTap.time <= kit.dash.tapWindowMs) {
    startSequence(player, ACTION.DASH, heading);
  } else {
    lastTap = { direction: heading, time: now };
  }
}

function runPendingAttack() {
  if (!pendingAttack?.ready || suspended() || result || hitStop > 0) return false;
  if (pendingAttack.action === ACTION.AIR_ATTACK && !player.air) {
    pendingAttack = undefined;
    attackFeedback.textContent = "";
    return false;
  }
  if (pendingAttack.continuation && !playerCombo.confirmed(pendingAttack.continuation)) return false;
  const behavior = characterCombat[player.role].action(pendingAttack.action);
  if (!behavior.permits(player)) return false;
  const { action, direction, continuation } = pendingAttack;
  pendingAttack = undefined;
  if (!canPay(action)) {
    refreshAttackButtons();
    return false;
  }
  attackFeedback.textContent = "";
  startSequence(player, action, direction, continuation);
  return true;
}

function playerAttack(button) {
  if (onlineBattle) return onlineBattle.attack(button);
  if (!player.role || !player.hp || suspended() || result) return;
  const desired = characterCombat[player.role].input(button, player);
  if (!desired) {
    attackFeedback.textContent = "이 직업의 초필살기는 준비 중입니다.";
    return;
  }
  if (button === ACTION.ATTACK && playerCombo.action) {
    if(comboSteps.get(playerCombo.action)?.air&&!player.air)resetAttackCombo();
    else {
      if(playerCombo.request())attackFeedback.textContent="다음 타 입력됨";
      else if(!playerCombo.cast?.hit)attackFeedback.textContent="앞 타가 적중한 뒤 다시 눌러 주세요";
      return;
    }
  }
  if (desired === ACTION.AIR_ATTACK && player.air?.comboUsed) return;
  const action = clipFor(player, desired) ? desired : button;
  if (!clipFor(player, action)) return;
  if (button === ACTION.SUPER) button = action;
  const wait = cooldowns[button] || 0;
  if (wait > 0) {
    attackFeedback.textContent = (Math.ceil(wait / 100) / 10).toFixed(1) + "초 후 다시 사용할 수 있습니다.";
    return;
  }
  if (!canPay(action)) return;
  const direction = comboSteps.get(action)?.dash ? player.direction : getInput().direction;
  queuePlayerAction(action, button, direction);
}

function queuePlayerAction(action, button, direction, continuation) {
  const clips = requiredClips(player, action, direction);
  const pending = { action, button, direction, continuation, ready: castReady(clips) };
  const waiting = action === ACTION.JUMP ? "점프 예약됨" : "다음 공격 예약됨";
  pendingAttack = pending;
  if (runPendingAttack()) return;
  attackFeedback.textContent = pending.ready ? waiting : "동작 이미지 불러오는 중";
  refreshAttackButtons();
  if (pending.ready) return;
  Promise.all(clips.map(loadClip)).then(loaded => {
    if (pendingAttack !== pending) return;
    if (!loaded.every(Boolean)) {
      pendingAttack = undefined;
      attackFeedback.textContent = "기술 이미지를 불러오지 못했습니다. 다시 눌러 주세요.";
      refreshAttackButtons();
      return;
    }
    pending.ready = true;
    if (!runPendingAttack()) attackFeedback.textContent = waiting;
  });
}

function playerJump() {
  if (onlineBattle) return onlineBattle.input("jump");
  if (!player.role || !player.hp || suspended() || result || player.air) return;
  const direction = getInput().direction;
  if (clipFor(player, ACTION.JUMP, direction)) queuePlayerAction(ACTION.JUMP, ACTION.JUMP, direction);
}

window.addEventListener("keydown", event => {
  combatAudio.unlock();
  if (event.defaultPrevented || (event.target instanceof Element && event.target.closest("#play-key-settings"))) return;
  if (!upgradePanel.hidden && /^[1-3]$/.test(event.key) && !event.repeat) {
    event.preventDefault();
    upgradeOptions.children[Number(event.key) - 1]?.click();
    return;
  }
  const code = playKeyCode(event);
  const binding = playKeyboard.action(code);
  if (onlineBattle?.handleKey(event, binding)) return;
  const potionSlot = potionKeyActions.indexOf(binding) + 1;
  if (potionSlot && !potionBar.hidden && !event.altKey && !event.metaKey && !event.ctrlKey && !event.isComposing
    && !(event.target instanceof Element && event.target.closest("input, select, textarea, [contenteditable]"))
    && !(["Enter", "Space"].includes(code) && event.target instanceof Element && event.target.closest("button, a, summary"))) {
    event.preventDefault();
    if (!event.repeat) onlineBattle?.useItem(potionSlot);
    return;
  }
  if (!onlineMode && binding === "pause" && player.role && !result && !event.altKey && !event.metaKey && !event.ctrlKey
    && !(event.target instanceof Element && event.target.closest("input, select, textarea, [contenteditable]"))) {
    event.preventDefault();
    if (!event.repeat) setPaused(!paused);
    return;
  }
  const direction = Object.hasOwn(cardinalVectors, binding) ? binding : null;
  const action = [ACTION.ATTACK, ACTION.LAUNCH, ACTION.ULTIMATE, ACTION.SUPER].includes(binding) ? binding : null;
  const jumps = binding === ACTION.JUMP;
  if (!player.role || (!direction && !action && !jumps) || event.altKey || event.metaKey || event.ctrlKey) return;
  if (event.target instanceof Element && event.target.closest("input:not([type='checkbox']), select, textarea, [contenteditable]")) return;
  if (["Enter", "Space"].includes(code) && event.target instanceof Element && event.target.closest("button, a, summary, input")) return;
  event.preventDefault();
  if (event.repeat) return;
  if (jumps) playerJump();
  else if (action) playerAttack(action);
  else pressDirection(keys, code, direction);
});
window.addEventListener("pointerdown", () => combatAudio.unlock(), { passive: true });
audioButton.addEventListener("click", () => {
  combatAudio.toggle();
  audioButton.textContent = combatAudio.enabled ? "효과음 켜짐" : "효과음 꺼짐";
  audioButton.setAttribute("aria-pressed", String(combatAudio.enabled));
});
pauseButton.addEventListener("click", () => setPaused(!paused));
for (const button of potionButtons) button.addEventListener("click", () => {
  onlineBattle?.useItem(Number(button.dataset.potionSlot));
  canvas.focus({ preventScroll: true });
});
resumeButton.addEventListener("click", () => setPaused(false));
jumpButton.addEventListener("click", () => {
  playerJump();
  canvas.focus({ preventScroll: true });
});
window.addEventListener("keyup", event => {
  if (keys.delete(playKeyCode(event))) {
    updateButtons();
    onlineBattle?.input();
  }
});
for (const button of directionButtons) {
  button.addEventListener("pointerdown", event => {
    if (event.button !== 0) return;
    event.preventDefault();
    button.setPointerCapture(event.pointerId);
    pressDirection(touches, event.pointerId, button.dataset.direction);
  });
  for (const name of ["pointerup", "pointercancel", "lostpointercapture"]) {
    button.addEventListener(name, event => {
      if (touches.delete(event.pointerId)) {
        updateButtons();
        onlineBattle?.input();
      }
    });
  }
}
for (const button of attackButtons) {
  button.addEventListener("click", () => {
    playerAttack(button.dataset.action);
    canvas.focus({ preventScroll: true });
  });
}
window.addEventListener("blur", clearInputs);
document.addEventListener("visibilitychange", () => { if (document.hidden) clearInputs(); });
window.addEventListener("storage", event => {
  if (event.key === storageKey) readSavedBoxes();
  if (event.key === spritePalettes.storageKey && player.role) {
    spritePalettes.choices = spritePalettes.read();
    applyPlayerPalette(spritePalettes.player(player.role));
  }
});

function applyPlayerPalette(palette) {
  player.palette = palette;
  appearance.select(palette);
  for (const [index, enemy] of enemies.entries()) {
    if (enemy.role === player.role && spritePalettes.same(enemy.palette, palette)) {
      enemy.palette = spritePalettes.enemy(index, wave, palette);
    }
  }
  draw();
}

const appearance = palettePicker(document.querySelector("#play-palette"), palette => {
  if (!player.role) return;
  spritePalettes.save(player.role, palette);
  applyPlayerPalette(palette);
});

function refreshMultipliers() {
  const configured = multipliers.get(player.role);
  for (const [motion, input] of Object.entries(multiplierInputs)) input.value = configured?.[motion] ?? profiles[player.role][motion];
}

for (const [motion, input] of Object.entries(multiplierInputs)) {
  input.addEventListener("change", () => {
    if (!player.role) return;
    const value = input.valueAsNumber;
    if (!Number.isFinite(value) || value < .1) {
      refreshMultipliers();
      return;
    }
    multipliers.set(player.role, { ...multipliers.get(player.role), [motion]: value });
  });
}

function startBattle(role, position) {
  result = undefined;
  paused = false;
  for (const action of Object.keys(cooldowns)) cooldowns[action] = 0;
  hitStop = 0;
  shake = 0;
  damageNumbers = [];
  projectiles = [];
  bursts = [];
  pendingAttack = undefined;
  resetAttackCombo();
  recovery = 0;
  wave = 0;
  defeats = 0;
  bossDefeats = 0;
  upgradeRewards = 0;
  upgrades = {};
  upgradePanel.hidden = true;
  recoveryStatus.hidden = true;
  attackFeedback.textContent = "";
  battleEnd.hidden = true;
  clearInputs();
  Object.assign(player, createActor(role, position, maxPlayerHP), { name: activeCharacter.name });
  player.palette = spritePalettes.player(role);
  appearance.select(player.palette);
  renderMP();
  refreshGrowth();
  enemies = [];
  stormPickups.reset();
  renderStormPickupStatus();
  recoveryPickups.reset();
  renderRecoveryPickupStatus();
  localPotionFeedbackTime = 0;
  showPotionFeedback("");
  attackGrowth.reset();
  renderAttackGrowthStatus();
  untilReinforcement = practiceSettings.timings.waveSeconds * 1000;
  for (const target of targets) target.flash = 0;
  addEnemies(true);
  renderHealthPanel();
  renderEnemyCount();
  advanceReinforcements(0);
  refreshControls();
  refreshMultipliers();
}

function pickRole() {
  const requested = window.location.hash.slice(1);
  const role = Object.hasOwn(kit.classes, requested) ? requested : activeCharacter.role;
  if (onlineBattle) return onlineBattle.pickRole(role);
  if (role !== player.role) {
    const position = player.role && !result ? { x: player.x, y: player.y } : spawn;
    startBattle(role, position);
    for (const button of attackButtons) {
      button.title = clipFor(player, button.dataset.action, "south")?.name ?? "";
    }
  }
  for (const button of roleList.children) {
    button.setAttribute("aria-pressed", String(button.dataset.role === role));
  }
}

async function loadPracticeArena() {
  const response = await spriteAccount.fetchWithSession("/api/arena", { cache: "no-store" });
  if (!response.ok) throw new Error("Could not load the practice map");
  const { settings, ...layout } = await response.json();
  if (settings) practiceSettings = settings;
  const timings = practiceSettings.timings;
  stormPickups.interval = timings.stormSeconds * 1000;
  attackGrowth.duration = timings.growthDurationSeconds * 1000;
  attackGrowth.dropCooldown = timings.growthCooldownSeconds * 1000;
  return layout;
}

const restartButton = document.querySelector("#battle-restart");
restartButton.addEventListener("click", async () => {
  if (onlineBattle) {
    onlineBattle.send({ type: "respawn" });
  } else {
    restartButton.disabled = true;
    try {
      const layout = await loadPracticeArena();
      if (layout) installArena(layout);
      startBattle(player.role, spawn);
    } catch {
      attackFeedback.textContent = "새 맵을 불러오지 못했습니다. 다시 시도해 주세요.";
    } finally {
      restartButton.disabled = false;
    }
  }
  canvas.focus({ preventScroll: true });
});

async function load() {
  const account = await spriteAccount.requireSession();
  if (!account) return;
  spriteAccount.showGameAccount(account);
  const profile = await spriteAccount.fetchWithSession("/api/character", { cache: "no-store" });
  if (profile.status === 401) return;
  if (!profile.ok) throw new Error("Could not load the character");
  activeCharacter = await profile.json();
  if (!activeCharacter) {
    location.replace("/character");
    return;
  }
  if (!ctx || !display) throw new Error("Canvas unavailable");
  display.imageSmoothingEnabled = false;
  draw();
  let response = await fetch(assetRoot + "play-manifest.json", { cache: "no-cache" });
  if (response.status === 404) response = await fetch(assetRoot + "manifest.json", { cache: "no-cache" });
  if (!response.ok) throw new Error("Could not load sprite manifest");
  kit = await response.json();
  maskCanvas.width = kit.canvas.width;
  maskCanvas.height = kit.canvas.height;
  storageKey = "sprite-lab:boxes-v1:" + (kit.collision.storageCanvasWidth ?? kit.canvas.width);
  readSavedBoxes();
  const needed = new Set();
  const initial = new Set();
  for (const char of Object.values(kit.classes)) {
    initial.add(char.directions.south.actions.idle.sheet);
    for (const { actions } of Object.values(char.directions)) {
      for (const motion of actionBehaviors.keys()) {
        const action = actions[motion];
        if (!action) continue;
        for (const frame of action.frames) {
          if (kit.boxPresets) frame.boxes = kit.boxPresets[frame.boxes];
          const body = frame.boxes.body;
          if (!body) continue;
          enemyBodyReach.left = Math.max(enemyBodyReach.left, -body.x);
          enemyBodyReach.top = Math.max(enemyBodyReach.top, -body.y);
          enemyBodyReach.right = Math.max(enemyBodyReach.right, body.x + body.width);
          enemyBodyReach.bottom = Math.max(enemyBodyReach.bottom, body.y + body.height);
        }
        needed.add(action.sheet);
        if (action.fxSheet) needed.add(action.fxSheet);
      }
    }
  }
  const [loaded, layout] = await Promise.all([
    Promise.all(Array.from(initial, loadSheet)), onlineMode ? null : loadPracticeArena(),
    onlineMode && new URLSearchParams(location.search).get("mode") === "scenario"
      ? Promise.all([loadScenarioMonsters(), loadScenarioScenery()]) : null,
  ]);
  if (!loaded.every(Boolean)) throw new Error("Could not load the initial sprites");
  if (layout) installArena(layout);

  for (const [id, char] of Object.entries(kit.classes)) {
    const button = document.createElement("button");
    const thumbnail = document.createElement("img");
    button.type = "button";
    button.dataset.role = id;
    thumbnail.src = assetRoot + char.directions.south.master;
    thumbnail.alt = "";
    button.append(thumbnail, char.title);
    button.addEventListener("click", () => {
      window.location.hash = id;
      canvas.focus({ preventScroll: true });
    });
    roleList.append(button);
  }
  if (onlineMode) onlineBattle = new OnlineBattle(activeCharacter);
  else pickRole();
  window.addEventListener("hashchange", pickRole);
  document.querySelector("#battle-hud").hidden = false;
  notice.hidden = true;
  draw();
  if (onlineBattle) onlineBattle.start();
  else requestAnimationFrame(tick);
  const pending = Array.from(needed).filter(path => !initial.has(path));
  if (onlineMode) {
    const supers = new Set();
    for (const [role, character] of Object.entries(kit.classes)) {
      for (const { actions } of Object.values(character.directions)) {
        const motion = characterCombat[role].superMove;
        const clip = actions[motion] ?? actions[ACTION.ULTIMATE];
        supers.add(clip.sheet);
        if (clip.fxSheet) supers.add(clip.fxSheet);
      }
    }
    const priority = pending.filter(path => supers.has(path));
    pending.splice(0, pending.length, ...priority, ...pending.filter(path => !supers.has(path)));
  }
  let cursor = 0;
  async function warmUp() {
    while (cursor < pending.length) await loadSheet(pending[cursor++]);
  }
  for (let worker = 0; worker < 3; worker += 1) warmUp();
}

const playKeyboard = new PlayKeyBindings(onlineMode, clearInputs);

load().catch(error => {
  notice.textContent = "플레이 화면을 불러오지 못했습니다. 새로고침해 주세요.";
  console.error(error);
});
