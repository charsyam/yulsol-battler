const swordsmanSkillMultipliers = Object.freeze({
  [ACTION.ULTIMATE]: 1.8,
  [ACTION.WHIRLWIND]: 1.5,
});

function skillDamagePower(power, multiplier, critical) {
  const base = Math.round(power * multiplier);
  return critical ? Math.ceil(base * 1.5) : base;
}

// These filled sectors match server/game/combat.rs; FX transparency is decorative.
function combatStrikeShape(actor, direction, scale = 1, basicScale = 1.45) {
  const basic = [ACTION.ATTACK, ACTION.ATTACK_VERTICAL, ACTION.ATTACK_LIFT].includes(actor.motion);
  if (actor.air || comboSteps.get(actor.motion)?.air) return null;
  let radius, degrees;
  if (actor.role === "monk") {
    if (actor.motion === ACTION.ULTIMATE) [radius, degrees] = [44, 40];
    else if (basic) [radius, degrees] = [actor.motion === ACTION.ATTACK_LIFT ? 56 : 42, 45];
  } else if (actor.role === "saint") {
    if (basic) [radius, degrees] = [50, 45];
  } else if (actor.role === "assassin") {
    if (basic) [radius, degrees] = [26, 28];
  } else if (actor.role === "guardian") {
    if (basic) [radius, degrees] = [42, 45];
    else if (actor.motion === ACTION.ULTIMATE) [radius, degrees] = [52, 50];
  }
  if (!radius) return null;
  if (actor.sequence?.cast?.spread) degrees = Math.min(180, degrees + 45);
  return { x: Math.round(actor.x), y: Math.round(actor.y) - Math.round(actor.elevation ?? 0) - 15,
    radius: radius * (actor.surgeScale ?? 1) * scale * (basic ? basicScale : 1),
    facing: Math.atan2(direction[1], direction[0]), halfAngle: degrees * Math.PI / 180 };
}

function strikeShapeContact(shape, hurt) {
  if (!shape || !hurt) return null;
  const { x: ox, y: oy, radius, facing, halfAngle } = shape;
  const left = Math.ceil(Math.max(ox - radius, hurt.x));
  const right = Math.ceil(Math.min(ox + radius, hurt.x + hurt.width));
  const top = Math.ceil(Math.max(oy - radius, hurt.y));
  const bottom = Math.ceil(Math.min(oy + radius, hurt.y + hurt.height));
  for (let y = top; y < bottom; y += 1) for (let x = left; x < right; x += 1) {
    const dx = x - ox, dy = y - oy, angle = Math.atan2(dy, dx) - facing;
    if (dx * dx + dy * dy <= radius * radius && Math.abs(Math.atan2(Math.sin(angle), Math.cos(angle))) <= halfAngle) return { x, y };
  }
  return null;
}

function drawStrikeShape(surface, shape, role, debug = false) {
  const { x, y, radius, facing, halfAngle } = shape;
  const saint = role === "saint";
  surface.save();
  surface.beginPath();
  if (halfAngle < Math.PI) surface.moveTo(x, y);
  surface.arc(x, y, radius, facing - halfAngle, facing + halfAngle);
  surface.closePath();
  surface.fillStyle = saint ? "#fff2a624" : "#8ee9ff1c";
  surface.fill();
  if (debug) {
    surface.strokeStyle = "#ff8ca0";
    surface.lineWidth = 1;
    surface.stroke();
  } else {
    // Concentric shock waves show the reach without drawing targeting-cone edges.
    for (const [scale, width, color] of [[1, 3, saint ? "#fff3b2" : "#d7fbff"],
      [.79, 2, saint ? "#efc66d" : "#80dce8"], [.55, 1, saint ? "#fffce3" : "#b6f3ff"]]) {
      surface.beginPath();
      surface.arc(x, y, radius * scale, facing - halfAngle * .95, facing + halfAngle * .95);
      surface.lineWidth = width;
      surface.strokeStyle = color;
      surface.stroke();
    }
    surface.fillStyle = saint ? "#fffce2" : "#e3fdff";
    for (let i = -2; i <= 2; i += 1) {
      const angle = facing + i * halfAngle * .37;
      const px = Math.round(x + Math.cos(angle) * radius * .9);
      const py = Math.round(y + Math.sin(angle) * radius * .9);
      surface.fillRect(px - 2, py, 5, 1);
      surface.fillRect(px, py - 2, 1, 5);
    }
  }
  surface.restore();
}

class BattleAction {
  constructor(id, { cooldown = 0, attack = false, interrupt = null } = {}) {
    this.id = id;
    this.cooldown = cooldown;
    this.attack = attack;
    this.interrupt = interrupt;
  }

  start() {}
  frame() {}
  step() { return true; }
  permits(actor) { return !actor.sequence || actor.motion === this.interrupt; }
  invulnerable() { return false; }
  drawGround() {}
  drawEffect(world, actor) { world.drawAttackEffect(actor); }
  drawHitbox(world, actor) { world.drawAttackHitbox(actor); }
}

class MeleeAction extends BattleAction {
  constructor(id, { variant, baseMotion = id, ...options } = {}) {
    super(id, { ...options, attack: true });
    this.variant = variant;
    this.baseMotion = baseMotion;
  }

  clip(actions, direction, role) { return this.variant?.clip(actions, direction, role, this.baseMotion, this.id); }
  frame(world, actor) { world.meleeHits(actor); }
  orderHits(world, actor, hits) { return hits; }
  knockbackForHit() { return undefined; }
  step(world, actor, elapsed) {
    return actor.air ? world.move(actor, elapsed, { steer: true, sweep: true }) : true;
  }
  permits(actor) {
    return super.permits(actor) || (this.id === ACTION.ATTACK && actor.motion === ACTION.JUMP);
  }
  canReach(world, actor, direction, victim, hurt) {
    return world.meleeReach(actor, direction, victim, hurt);
  }
}

class WindupMeleeAction extends MeleeAction {
  start(world, actor) {
    const { frames } = actor.sequence.clip;
    const active = frames.findIndex((_, pose) => world.frameBox(actor, this.id, actor.direction, pose, "hitbox"));
    actor.sequence.strike = active >= 0 ? active : frames.findIndex(frame => frame.boxes.hitbox);
  }

  invulnerable(actor) { return actor.pose < actor.sequence.strike; }
}

class ProjectileAction extends MeleeAction {
  constructor(id, options) {
    super(id, options);
    this.projectile = true;
  }

  frame(world, actor) { world.launchProjectile(actor); }
  canReach(world, actor, direction, victim, hurt) {
    return world.projectileReach(actor, direction, victim, hurt);
  }
}

class LaserCannonAction extends WindupMeleeAction {
  constructor() {
    super(ACTION.ULTIMATE, { cooldown: 2000 });
    this.clips = new WeakMap();
  }

  clip(actions) {
    if (!this.clips.has(actions)) {
      const source = actions[ACTION.ULTIMATE];
      const durations = [65, 70, 75, 75, 95, 95, 90, 100];
      this.clips.set(actions, { ...source, name: "레이저포", frames: source.frames.map((frame, pose) => ({
        ...frame, ms: durations[pose], fx: false,
        boxes: { ...frame.boxes, hitbox: pose >= 4 && pose < 7 ? { x: 0, y: 0, width: 1, height: 1 } : null },
      })) });
    }
    return this.clips.get(actions);
  }

  area(world, actor) {
    const [dx, dy] = world.directionVector(actor.direction);
    const scale = (actor.surgeScale ?? 1) * (world.attackRangeScale?.(actor) ?? 1);
    return { x: actor.x, y: actor.y, dx, dy, from: 0, to: 360 * scale, halfWidth: 12 * scale };
  }

  frame(world, actor) {
    if (actor.pose >= 4 && actor.pose < 7) world.groundHits(actor, this.area(world, actor), 32);
  }

  traceBeam(surface, area, height = 0) {
    const { x, y, dx, dy, to, halfWidth: w } = area;
    surface.beginPath();
    surface.moveTo(x - dy * w, y + dx * w - height);
    surface.lineTo(x + dx * to - dy * w, y + dy * to + dx * w - height);
    surface.lineTo(x + dx * to + dy * w, y + dy * to - dx * w - height);
    surface.lineTo(x + dy * w, y - dx * w - height);
    surface.closePath();
  }

  drawHitbox(world, actor, surface) {
    if (actor.pose < 4 || actor.pose >= 7) return;
    this.traceBeam(surface, this.area(world, actor));
    surface.strokeStyle = "#ff8ca0";
    surface.stroke();
  }

  drawEffect(world, actor, surface) {
    const area = this.area(world, actor);
    const { x, y, dx, dy, to, halfWidth } = area;
    const firing = actor.pose >= 4 && actor.pose < 7;
    surface.save();
    if (actor.pose < 4) {
      surface.beginPath();
      surface.moveTo(x, y - 15);
      surface.lineTo(x + dx * to, y + dy * to - 15);
      surface.strokeStyle = "#c697ef66";
      surface.lineWidth = 1;
      surface.setLineDash([4, 6]);
      surface.stroke();
      surface.setLineDash([]);
    }
    if (firing) {
      surface.shadowColor = "#b45dff";
      surface.shadowBlur = 15;
      surface.lineCap = "butt";
      for (const [width, color] of [[halfWidth * 2, "#8540df"], [halfWidth, "#dba7ff"], [Math.max(2, halfWidth * .35), "#fff8ff"]]) {
        surface.beginPath();
        surface.moveTo(x, y - 15);
        surface.lineTo(x + dx * to, y + dy * to - 15);
        surface.strokeStyle = color;
        surface.lineWidth = width;
        surface.stroke();
      }
      surface.shadowBlur = 0;
    }
    if (actor.pose < 7) {
      surface.beginPath();
      surface.arc(x + dx * 12, y + dy * 12 - 15, firing ? 10 : 3 + actor.pose * 1.5, 0, Math.PI * 2);
      surface.fillStyle = firing ? "#fff3ff" : "#d8a2ff";
      surface.fill();
      surface.strokeStyle = "#a763f0";
      surface.lineWidth = 2;
      surface.stroke();
    }
    surface.restore();
  }
}

class PiercingShotAction extends LaserCannonAction {
  clip(actions) { const clip = super.clip(actions); clip.name = "관통 사격"; return clip; }
  area(world, actor) {
    const area = super.area(world, actor);
    return { ...area, to: area.to * 300 / 360, halfWidth: area.halfWidth * 8 / 12 };
  }
  drawEffect(world, actor, surface) {
    if (actor.pose < 4 || actor.pose >= 7) return;
    const area = this.area(world, actor);
    surface.save(); surface.translate(area.x, area.y - 15); surface.rotate(Math.atan2(area.dy, area.dx));
    surface.globalAlpha = 1 - (actor.pose - 4) * .2;
    surface.shadowColor = "#a5e27a"; surface.shadowBlur = 8;
    surface.strokeStyle = "#b7d97980"; surface.lineWidth = 6;
    surface.beginPath(); surface.moveTo(12,0); surface.lineTo(area.to - 12,0); surface.stroke();
    surface.strokeStyle = "#fff1b8"; surface.lineWidth = 2; surface.stroke();
    surface.beginPath(); surface.moveTo(area.to,0); surface.lineTo(area.to - 14,-5);
    surface.lineTo(area.to - 10,0); surface.lineTo(area.to - 14,5); surface.closePath();
    surface.fillStyle = "#fff4cc"; surface.fill(); surface.restore();
  }
}

class DivineProtectionAction extends BattleAction {
  constructor() {
    super(ACTION.ULTIMATE, { cooldown: 6000 });
    this.instant = true;
    this.clips = new WeakMap();
  }

  clip(actions) {
    if (!this.clips.has(actions)) {
      const source = actions[ACTION.ULTIMATE];
      this.clips.set(actions, { ...source, name: "신성 보호", frames: source.frames.slice(0,4).map(frame => ({
        ...frame, ms: 50, fx: false, boxes: { ...frame.boxes, hitbox: null },
      })) });
    }
    return this.clips.get(actions);
  }

  start(world, actor) { actor.protectionMs = Math.max(actor.protectionMs ?? 0, 2000); }
  invulnerable(actor) { return actor.protectionMs > 0; }
  drawEffect() {}
}

class ChargeStrikeAction extends WindupMeleeAction {
  constructor() { super(ACTION.ULTIMATE, { cooldown: 2000 }); this.clips = new WeakMap(); }
  clip(actions) {
    if (!this.clips.has(actions)) {
      const source = actions[ACTION.ULTIMATE], durations = [40,45,50,55,65,70,75,90];
      this.clips.set(actions, { ...source, name: "방패 돌진",
        frames: source.frames.map((frame,pose) => ({ ...frame, ms: durations[pose], fx: false,
          boxes: { ...frame.boxes, hitbox: pose >= 1 && pose < 6 ? { x:-1,y:-1,width:2,height:2 } : null } })) });
    }
    return this.clips.get(actions);
  }
  step(world,actor,elapsed) {
    const travel = Math.max(0, Math.min(actor.sequence.elapsed + elapsed, combatPacing.animationTime(310)) - actor.sequence.elapsed);
    if (travel) world.move(actor, combatPacing.realTime(travel), { rush:true, speedMultiplier: 3.2, sweep:true });
    return true;
  }
  knockbackForHit() { return 52; }
  drawEffect(world,actor,surface) {
    const shape = combatStrikeShape(actor,world.directionVector(actor.direction),world.attackRangeScale?.(actor) ?? 1);
    if (shape && actor.pose >= 1 && actor.pose < 6) drawStrikeShape(surface,shape,"guardian");
  }
}

class SummonSpiritAction extends DivineProtectionAction {
  constructor() { super(); this.cooldown = 6000; }
  clip(actions) { const clip = super.clip(actions); clip.name = "정령 소환"; return clip; }
  start(world,actor) { callSpirits(actor,1,6000); }
  invulnerable() { return false; }
}

class StealthAction extends DivineProtectionAction {
  constructor() { super();this.cooldown=8000; }
  clip(actions) { const clip=super.clip(actions);clip.name="은신";return clip; }
  start(world,actor) { actor.stealthMs=3000; }
  invulnerable() { return false; }
}

function callSpirits(actor,count,duration) {
  actor.summonCount = Math.max(actor.summonCount ?? 0,count);
  actor.summonMs = Math.max(actor.summonMs ?? 0,duration);
  actor.summonCooldownMs = 0;
}

class DashAction extends BattleAction {
  step(world, actor, elapsed) {
    return world.move(actor, elapsed, { rush: true });
  }
}

const rollFrames = [55, 55, 56, 110];
const rollTravelMs = combatPacing.realTime(rollFrames[0] + rollFrames[1] + rollFrames[2]);

class RollAction extends BattleAction {
  clips = new WeakMap();

  constructor() { super(ACTION.ROLL); }

  clip(actions) {
    if (!this.clips.has(actions)) {
      const source = actions[ACTION.DASH];
      const frames = source.frames.map((frame, pose) => ({ ...frame, ms: rollFrames[pose] }));
      this.clips.set(actions, { ...source, frames });
    }
    return this.clips.get(actions);
  }
}

class DashAttackAction extends MeleeAction {
  constructor(id = ACTION.DASH_ATTACK, variant) {
    super(id, { interrupt: ACTION.DASH, variant, baseMotion: ACTION.DASH_ATTACK });
  }

  orderHits(world, actor, hits) {
    const [dx, dy] = world.directionVector(actor.direction);
    return hits.sort((first, second) => (first.victim.x - second.victim.x) * dx + (first.victim.y - second.victim.y) * dy);
  }

  knockbackForHit(index) {
    const distances = comboSteps.get(this.id)?.next ? [12, 8, 4] : [32, 24, 17];
    return distances[Math.min(index, 2)];
  }

  step(world, actor, elapsed) {
    return world.move(actor, elapsed, { rush: true, throughActors: true, sweep: true });
  }
}

class JumpAction extends BattleAction {
  start(world, actor) {
    beginTerrainJump(actor);
    actor.air = { elapsed: 0, duration: combatPacing.animationTime(terrainJumpMs), terrain:true };
  }

  step(world, actor, elapsed) {
    return world.move(actor, elapsed, { steer: true, turn: true });
  }
}

function risingSlashElevation(time) {
  time /= risingSlashTimeScale;
  if (time < 60 || time >= 420) return 0;
  if (time < 160) {
    const t = (time - 60) / 100;
    return 32 * t * (2 - t);
  }
  if (time < 260) return 32;
  const t = (time - 260) / 160;
  return 32 * (1 - t * t);
}

class RisingSlashAction extends WindupMeleeAction {
  constructor() {
    super(ACTION.ULTIMATE, { cooldown: 2000, variant: risingSlashVariant });
  }

  clip(actions, direction, role) {
    const clip = super.clip(actions, direction, role);
    clip.risingJumpSheet = actions[ACTION.JUMP].sheet;
    clip.risingFacing = direction;
    return clip;
  }

  knockbackForHit() { return 52; }

  step(world, actor, elapsed) {
    const start = actor.sequence.elapsed / risingSlashTimeScale;
    const travel = Math.max(0, Math.min(start + elapsed / risingSlashTimeScale, 180) - Math.max(start, 60));
    if (travel) {
      world.move(actor, combatPacing.realTime(travel), { rush: true, speedMultiplier: 5.8, throughActors: true, sweep: true });
    }
    return true;
  }

  drawEffect(world, actor, surface) {
    const time = actor.sequence.elapsed / risingSlashTimeScale;
    if (time < 60 || time >= 360) return;
    const facing = actor.sequence.clip.risingFacing;
    const side = facing === "west" || facing === "north" ? -1 : 1;
    const rise = risingSlashElevation(actor.sequence.elapsed);
    const x = Math.round(actor.x + side * 14);
    const y = Math.round(actor.y - actor.elevation);
    const top = y - rise - 47;
    surface.save();
    surface.globalAlpha = time > 260 ? (360 - time) / 100 : 1;
    // A narrow rising plume stays vertical in screen space, alongside the raised sword.
    surface.beginPath();
    surface.moveTo(x - 8, y - 3);
    surface.lineTo(x - 4, top + 31);
    surface.lineTo(x, top);
    surface.lineTo(x + 5, top + 26);
    surface.lineTo(x + 7, y - 21);
    surface.closePath();
    surface.fillStyle = "#f6a33979";
    surface.fill();
    surface.beginPath();
    surface.moveTo(x - 3, y - 13);
    surface.lineTo(x, top + 4);
    surface.lineTo(x + 3, y - 25);
    surface.closePath();
    surface.fillStyle = "#fff2b5";
    surface.fill();
    surface.fillStyle = "#fffce3";
    surface.fillRect(x - 1, top + 6, 2, 17);
    for (let i = 0; i < 5; i += 1) {
      const lift = ((time - 60) * .25 + i * 13) % 65;
      surface.fillRect(x + (i % 2 ? -10 : 9), y - 8 - lift, 2, 5);
    }
    surface.restore();
  }
}

class RisingPunchAction extends RisingSlashAction {
  clip(actions, direction, role) {
    const clip = super.clip(actions, direction, role);
    clip.name = "승룡권";
    clip.risingStyle = "fist";
    return clip;
  }

  drawEffect(world, actor, surface) {
    const time = actor.sequence.elapsed / risingSlashTimeScale;
    if (time < 60 || time >= 360) return;
    const facing = actor.sequence.clip.risingFacing;
    const side = facing === "west" || facing === "north" ? -1 : 1;
    const rise = risingSlashElevation(actor.sequence.elapsed);
    const x = Math.round(actor.x + side * 14);
    const y = Math.round(actor.y - actor.elevation - rise - 35);
    surface.save();
    surface.globalAlpha = time > 260 ? (360 - time) / 100 : 1;
    surface.lineCap = "round";
    for (const [width, color] of [[19, "#f58a354c"], [10, "#ffc56a"], [4, "#fff4b5"]]) {
      surface.beginPath();
      surface.moveTo(x - side * 15, actor.y - actor.elevation - 7);
      surface.quadraticCurveTo(x + side * 9, y + 24, x, y);
      surface.strokeStyle = color;
      surface.lineWidth = width;
      surface.stroke();
    }
    surface.beginPath();
    surface.arc(x, y, 9, 0, Math.PI * 2);
    surface.fillStyle = "#fff0a6";
    surface.fill();
    surface.strokeStyle = "#fbb65d";
    surface.lineWidth = 3;
    surface.stroke();
    surface.fillStyle = "#fffdf0";
    surface.fillRect(x - 4, y - 4, 8, 7);
    for (let i = 0; i < 6; i++) {
      const lift = ((time - 60) * .28 + i * 11) % 62;
      surface.fillStyle = i % 2 ? "#ffbd62" : "#fff2b5";
      surface.fillRect(x + (i % 2 ? -15 : 12), actor.y - 9 - lift, 2, 5);
    }
    surface.restore();
  }
}

class WhirlwindAction extends WindupMeleeAction {
  constructor() { super(ACTION.WHIRLWIND, { cooldown: 5000 }); }
  step(world, actor, elapsed) {
    return world.move(actor, elapsed, { steer: true, sweep: true });
  }
}

function traceGroundEllipse(surface, { x, y, rx, ry }, scale = 1) {
  surface.beginPath();
  surface.ellipse(x, y, rx * scale, ry * scale, 0, 0, Math.PI * 2);
}

class GroundSuperAction extends BattleAction {
  constructor(id, { name, poses, rx, ry, strike, fade, knockback }) {
    super(id, { cooldown: 5000, attack: true });
    this.name = name;
    this.poses = poses;
    this.bounds = { x: -rx, y: -ry, width: 2 * rx, height: 2 * ry };
    this.strike = strike;
    this.fade = fade;
    this.knockback = knockback;
    this.clips = new WeakMap();
  }

  clip(actions) {
    if (!this.clips.has(actions)) {
      const source = actions[ACTION.ULTIMATE];
      const frames = this.poses.map(([spritePose, ms], pose) => ({
        ms, spritePose,
        boxes: { ...source.frames[spritePose].boxes,
          hitbox: pose >= this.strike && pose < this.fade ? this.bounds : null },
      }));
      this.clips.set(actions, { name: this.name, sheet: source.sheet, frames });
    }
    return this.clips.get(actions);
  }

  start(world, actor) {
    actor.sequence.center = { x: Math.round(actor.x), y: Math.round(actor.y) };
  }
  invulnerable(actor) { return actor.pose < this.strike; }

  hitbox(world, actor) { return world.frameBox(actor, this.id, actor.direction, actor.pose, "hitbox"); }

  area(world, actor, box = this.bounds) {
    const center = actor.sequence.center;
    const scale = (actor.sequence.radiusScale ?? 1) * (world.attackRangeScale?.(actor) ?? 1);
    return { x: center.x + box.x + box.width / 2, y: center.y + box.y + box.height / 2,
      rx: box.width * scale / 2, ry: box.height * scale / 2 };
  }

  frame(world, actor) {
    const box = this.hitbox(world, actor);
    if (box) world.groundHits(actor, this.area(world, actor, box), this.knockback);
  }

  drawHitbox(world, actor, surface) {
    const box = this.hitbox(world, actor);
    if (!box) return;
    traceGroundEllipse(surface, this.area(world, actor, box));
    surface.strokeStyle = "#ff8ca0";
    surface.stroke();
  }
}

class ThunderSlamAction extends GroundSuperAction {
  constructor() {
    super(ACTION.THUNDER_SLAM, {
      name: "천둥 강타", rx: 57.6, ry: 38.4, strike: 4, fade: 10,
      poses: [[0, 75], [1, 80], [2, 85], [3, 90], [5, 70], [5, 70],
        [5, 85], [6, 85], [6, 100], [6, 100], [7, 120], [0, 160]],
    });
    this.stageScales = [1, 1.3, 1.6];
  }

  stage(actor) {
    return Math.min(2, Math.max(0, Math.floor((actor.pose - this.strike) / 2)));
  }

  area(world, actor, box = this.bounds) {
    const area = super.area(world, actor, box);
    const scale = this.stageScales[this.stage(actor)];
    return { ...area, rx: area.rx * scale, ry: area.ry * scale };
  }

  start(world, actor) {
    super.start(world, actor);
    actor.sequence.radiusScale = 1 + world.upgradeRank(actor, "thunder") * .18;
  }

  drawGround(world, actor, surface) {
    const box = this.hitbox(world, actor);
    const area = this.area(world, actor, box ?? this.bounds);
    const phase = actor.pose - this.strike;
    surface.save();
    if (phase < 0) {
      traceGroundEllipse(surface, { ...area, rx: area.rx * this.stageScales[2], ry: area.ry * this.stageScales[2] });
      surface.strokeStyle = "#74d1eb44";
      surface.lineWidth = 1;
      surface.setLineDash([3, 6]);
      surface.stroke();
      surface.setLineDash([]);
    }
    traceGroundEllipse(surface, area);
    surface.fillStyle = box ? "#41c7fb43" : "#2c499323";
    surface.fill();
    surface.lineWidth = box ? 2 : 1;
    surface.strokeStyle = box ? "#9fefff" : phase < 0 ? "#74d1eb8c" : "#94cee66b";
    if (phase < 0) surface.setLineDash([4, 5]);
    surface.stroke();

    const ripple = phase < 0 ? .16 + actor.pose * .09 : .76 + (phase % 2) * .18;
    surface.setLineDash([]);
    traceGroundEllipse(surface, area, ripple);
    surface.strokeStyle = box ? "#d3faff" : "#73d5ea88";
    surface.stroke();
    surface.restore();
  }

  drawEffect(world, actor, surface) {
    const phase = actor.pose - this.strike;
    if (phase < 0 || actor.pose > this.fade) return;
    const box = this.hitbox(world, actor);
    const { x, y, rx, ry } = this.area(world, actor, box ?? this.bounds);
    surface.save();
    const stage = this.stage(actor);
    const pulse = phase % 2;
    surface.globalAlpha = actor.pose >= this.fade ? .25 : 1 - pulse * .18;
    const bolts = 8 + stage * 4;
    for (let i = 0; i < bolts; i += 1) {
      const angle = (i + .5) * Math.PI * 2 / bolts;
      const px = Math.round(x + Math.cos(angle) * rx * .86);
      const py = Math.round(y + Math.sin(angle) * ry * .86);
      surface.fillStyle = "#93e9ff";
      surface.fillRect(px - 4, py, 9, 2);
      surface.fillRect(px - 1, py - 2, 3, 5);
      surface.fillStyle = "#faf3c4";
      surface.fillRect(px + (i % 2 ? 4 : -5), py - 5 - phase, 2, 2);
      if (actor.pose >= this.fade || (pulse > 0 && (i + phase) % 3 === 0)) continue;

      const zig = (i + phase) % 2 ? 1 : -1;
      const height = 20 + stage * 4 + (i * 7 + phase * 3) % 10;
      surface.beginPath();
      surface.moveTo(px + zig * 3, py - height);
      surface.lineTo(px - zig * 5, py - height * .64);
      surface.lineTo(px + zig * 5, py - height * .54);
      surface.lineTo(px, py);
      surface.moveTo(px + zig * 4, py - height * .5);
      surface.lineTo(px + zig * 10, py - height * .37);
      surface.lineTo(px + zig * 9, py - height * .23);
      surface.strokeStyle = "#329bf9";
      surface.lineWidth = 5;
      surface.stroke();
      surface.strokeStyle = "#ddffff";
      surface.lineWidth = 2;
      surface.stroke();
    }
    if (actor.pose < this.fade) {
      surface.fillStyle = "#fff6cb";
      surface.fillRect(x - 5 + pulse, y - 2, 11 - 2 * pulse, 3);
      surface.fillRect(x - 1, y - 7 + pulse, 3, 9 - pulse);
    }
    surface.restore();
  }
}

class GravityWellAction extends GroundSuperAction {
  constructor() {
    super(ACTION.GRAVITY_WELL, {
      name: "중력 우물", rx: 57.6, ry: 38.4, strike: 6, fade: 8, knockback: 42,
      poses: [[0, 60], [1, 65], [2, 80], [3, 80], [4, 85], [4, 85],
        [5, 70], [5, 65], [6, 65], [6, 65], [7, 75], [0, 90]],
    });
  }

  pullArea(world, actor) {
    const area = this.area(world, actor);
    return { ...area, rx: area.rx * 1.6, ry: area.ry * 1.6 };
  }

  laserArea(world, actor) {
    const area = this.area(world, actor);
    const scale = area.rx / 57.6;
    return { ...area, beamLength: 92.16 * scale, beamVerticalLength: 61.44 * scale, beamHalfWidth: 12 * scale };
  }

  frame(world, actor) {
    if (this.hitbox(world, actor)) world.groundHits(actor, this.laserArea(world, actor), this.knockback);
  }

  traceLasers(surface, area) {
    const { x, y, beamLength: length, beamVerticalLength: vertical, beamHalfWidth: halfWidth } = area;
    surface.beginPath();
    surface.rect(x - length, y - halfWidth, length * 2, halfWidth * 2);
    surface.rect(x - halfWidth, y - vertical, halfWidth * 2, vertical * 2);
  }

  drawHitbox(world, actor, surface) {
    super.drawHitbox(world, actor, surface);
    if (!this.hitbox(world, actor)) return;
    this.traceLasers(surface, this.laserArea(world, actor));
    surface.strokeStyle = "#ff8ca0";
    surface.stroke();
  }

  step(world, actor, elapsed) {
    if (actor.pose >= 2 && actor.pose < this.strike) {
      const speed = 300 * (1 + world.upgradeRank(actor, "pull") * .35);
      world.pullGroundVictims(actor, this.pullArea(world, actor), speed * elapsed / 1000);
    }
    return true;
  }

  drawGround(world, actor, surface) {
    const box = this.hitbox(world, actor);
    const area = this.area(world, actor, box ?? this.bounds);
    surface.save();
    if (actor.pose < this.strike) {
      traceGroundEllipse(surface, this.pullArea(world, actor));
      surface.fillStyle = "#9653d425";
      surface.fill();
      surface.strokeStyle = "#c296ed99";
      surface.lineWidth = 1;
      surface.setLineDash([5, 5]);
      surface.stroke();
      surface.setLineDash([]);
    }
    if (actor.pose < this.fade) {
      this.traceLasers(surface, this.laserArea(world, actor));
      surface.fillStyle = box ? "#bb79ff50" : "#9653d418";
      surface.fill();
      surface.strokeStyle = box ? "#edc6ff" : "#b98be777";
      surface.lineWidth = 1;
      if (!box) surface.setLineDash([5, 7]);
      surface.stroke();
      surface.setLineDash([]);
    }
    traceGroundEllipse(surface, area);
    surface.fillStyle = box ? "#bb79ff67" : "#2d1d5c63";
    surface.fill();
    surface.strokeStyle = box ? "#f5ccff" : "#a98aee";
    surface.lineWidth = box ? 2 : 1;
    if (actor.pose < 2) surface.setLineDash([3, 5]);
    surface.stroke();
    surface.restore();
  }

  drawEffect(world, actor, surface) {
    const phase = actor.pose - this.strike;
    const { x, y, rx, ry } = phase < 0 ? this.pullArea(world, actor) : this.area(world, actor);
    surface.save();
    if (phase < 0) {
      for (let arm = 0; arm < 3; arm += 1) {
        surface.beginPath();
        for (let step = 0; step <= 12; step += 1) {
          const progress = step / 12;
          const angle = arm * Math.PI * 2 / 3 + progress * 2.5 + actor.pose * .52;
          const radius = .14 + progress * .78;
          surface.lineTo(Math.round(x + Math.cos(angle) * rx * radius), Math.round(y + Math.sin(angle) * ry * radius));
        }
        surface.strokeStyle = "#b69aff";
        surface.lineWidth = 2;
        surface.stroke();
      }
      const core = Math.max(4, 11 - actor.pose);
      surface.fillStyle = "#120c28";
      surface.fillRect(x - core, y - 4, core * 2, 8);
      surface.fillStyle = "#f0d6ff";
      surface.fillRect(x - 3, y - 1, 6, 2);
    } else {
      surface.globalAlpha = Math.max(0, 1 - phase * .25);
      const beam = this.laserArea(world, actor);
      // Four cardinal rays share one hit area with the original circular core.
      surface.lineCap = "butt";
      surface.shadowColor = "#b65cff";
      surface.shadowBlur = 16;
      for (const [width, color] of [[beam.beamHalfWidth * 2, "#9745ef"],
        [beam.beamHalfWidth, "#e0a8ff"], [Math.max(2, beam.beamHalfWidth * .35), "#fff5ff"]]) {
        surface.beginPath();
        surface.moveTo(x - beam.beamLength, y);
        surface.lineTo(x + beam.beamLength, y);
        surface.moveTo(x, y - beam.beamVerticalLength);
        surface.lineTo(x, y + beam.beamVerticalLength);
        surface.strokeStyle = color;
        surface.lineWidth = width;
        surface.stroke();
      }
      surface.shadowBlur = 0;
      surface.globalAlpha = Math.max(.12, 1 - phase * .2);
      const scale = Math.min(1, .4 + phase * .16);
      traceGroundEllipse(surface, { x, y, rx, ry }, scale);
      surface.strokeStyle = "#fbe5ff";
      surface.lineWidth = 3;
      surface.stroke();
      for (let i = 0; i < 10; i += 1) {
        const angle = i * Math.PI / 5;
        const px = Math.round(x + Math.cos(angle) * rx * scale);
        const py = Math.round(y + Math.sin(angle) * ry * scale) - 5 - i % 3 * 3;
        surface.fillStyle = i % 2 ? "#c897ff" : "#fff6ff";
        surface.fillRect(px - 2, py, i % 2 ? 3 : 5, 3);
        surface.fillRect(px, py - 3, 1, 7);
      }
    }
    surface.restore();
  }
}

class ArrowRainAction extends GroundSuperAction {
  constructor() {
    super(ACTION.ARROW_RAIN, { name:"화살비", rx:90, ry:55, strike:4, fade:9, knockback:42,
      poses:[[0,75],[1,80],[2,85],[3,90],[4,85],[5,85],[5,85],[6,85],[6,85],[7,85],[7,90],[0,100]] });
  }
  start(world, actor) {
    super.start(world, actor);
    const [dx,dy] = world.directionVector(actor.direction);
    const scale = (actor.surgeScale ?? 1) * (world.attackRangeScale?.(actor) ?? 1);
    actor.sequence.center.x += dx * 130 * scale;
    actor.sequence.center.y += dy * 130 * scale;
    actor.sequence.radiusScale = 1 + world.upgradeRank(actor,"rain") * .12;
  }
  invulnerable(actor) { return actor.pose < this.fade; }
  drawGround(world, actor, surface) {
    const area = this.area(world,actor), active = actor.pose >= this.strike && actor.pose < this.fade;
    surface.save(); traceGroundEllipse(surface,area);
    surface.fillStyle = active ? "#9ac46538" : "#97af4e18"; surface.fill();
    surface.strokeStyle = active ? "#e0eea4" : "#c0cb7e99"; surface.lineWidth = 1.5;
    if (!active) surface.setLineDash([4,5]); surface.stroke(); surface.restore();
  }
  drawEffect(world, actor, surface) {
    const phase = actor.pose - this.strike;
    if (phase < 0 || actor.pose > this.fade) return;
    const {x,y,rx,ry} = this.area(world,actor);
    surface.save(); surface.globalAlpha = actor.pose >= this.fade ? .3 : 1;
    for (let i=0;i<32;i++) {
      const angle=i*2.39996, radius=Math.sqrt((i+.5)/32)*.88;
      const px=x+Math.cos(angle)*rx*radius, py=y+Math.sin(angle)*ry*radius;
      const height=Math.max(0,60-((phase*23+i*17)%83));
      surface.beginPath(); surface.moveTo(px+9,py-height-27); surface.lineTo(px,py-height);
      surface.strokeStyle="#c7a66f"; surface.lineWidth=2; surface.stroke();
      surface.beginPath(); surface.moveTo(px,py-height+3); surface.lineTo(px-2,py-height-5); surface.lineTo(px+5,py-height-3);
      surface.closePath(); surface.fillStyle="#fff3c9"; surface.fill();
      if (height<8) {surface.fillStyle="#d3e79b";surface.fillRect(px-4,py,8,1);surface.fillRect(px,py-3,1,7);}
    }
    surface.restore();
  }
}

class SanctuaryAction extends GroundSuperAction {
  constructor() {
    super(ACTION.SANCTUARY, {
      name: "심판의 성역", rx: 56, ry: 40, strike: 4, fade: 7, knockback: 42,
      poses: [[0, 75], [1, 80], [2, 80], [3, 85], [4, 80], [5, 70],
        [5, 65], [6, 65], [6, 65], [7, 75], [7, 80], [0, 90]],
    });
  }

  frame(world, actor) {
    if (actor.pose >= this.strike && actor.pose < this.fade && !actor.sequence.healed) {
      actor.sequence.healed = true;
      world.castHeal(actor, Math.floor(actor.maxHP / 5));
    }
    super.frame(world, actor);
  }

  drawGround(world, actor, surface) {
    const box = this.hitbox(world, actor);
    const area = this.area(world, actor, box ?? this.bounds);
    const phase = actor.pose - this.strike;
    surface.save();
    surface.globalAlpha = Math.min(1, 1.55 - Math.max(0, phase) * .16);
    traceGroundEllipse(surface, area);
    surface.fillStyle = box ? "#ffd88160" : "#f3bb501f";
    surface.fill();
    surface.strokeStyle = "#ffe9a4";
    surface.lineWidth = 2;
    surface.stroke();
    traceGroundEllipse(surface, area, .78);
    surface.lineWidth = 1;
    surface.stroke();
    for (let i = 0; i < 8; i += 1) {
      const angle = i * Math.PI / 4;
      const x = Math.round(area.x + Math.cos(angle) * area.rx * .88);
      const y = Math.round(area.y + Math.sin(angle) * area.ry * .88);
      surface.fillStyle = "#fff3c6";
      surface.fillRect(x - 3, y, 7, 1);
      surface.fillRect(x, y - 2, 1, 5);
    }
    surface.restore();
  }

  drawEffect(world, actor, surface) {
    const phase = actor.pose - this.strike;
    const { x, y, rx, ry } = this.area(world, actor);
    if (phase < 0) return;
    if (phase > 4) return;
    surface.save();
    surface.globalAlpha = Math.max(0, 1 - phase * .2);
    surface.shadowColor = "#ffd46b";
    surface.shadowBlur = 14;
    // One central judgment pillar gives the small sanctuary a clear focal point.
    for (const [width, color] of [[26, "#f4bb5144"], [13, "#ffda7caa"], [4, "#fffce8"]]) {
      surface.fillStyle = color;
      surface.fillRect(x - width / 2, y - 110, width, 110);
    }
    surface.shadowBlur = 0;
    surface.fillStyle = "#fff9d6";
    surface.fillRect(x - 2, y - 107, 4, 26);
    surface.fillRect(x - 13, y - 99, 26, 4);
    surface.strokeStyle = "#fff3b6";
    surface.lineWidth = 2;
    traceGroundEllipse(surface, { x, y, rx, ry }, .55 + phase * .1);
    surface.stroke();
    for (let i = 0; i < 8; i++) {
      const angle = i * Math.PI / 4;
      const px = x + Math.cos(angle) * rx * .65;
      const py = y + Math.sin(angle) * ry * .65;
      const lift = 8 + phase * 7 + (i % 3) * 6;
      surface.fillStyle = i % 2 ? "#fff8c4" : "#baffdb";
      surface.fillRect(px - 1, py - lift, 3, 7);
    }
    surface.restore();
  }
}

class ShadowDanceAction extends GroundSuperAction {
  constructor() {
    super(ACTION.SHADOW_DANCE,{ name:"그림자 난무",rx:52,ry:35,strike:3,fade:8,knockback:32,
      poses:[[0,55],[1,55],[2,60],[4,65],[5,65],[6,65],[4,65],[6,65],[7,80],[0,100]] });
  }
  drawGround(world,actor,surface) {
    const area=this.area(world,actor); surface.save();traceGroundEllipse(surface,area);
    surface.fillStyle="#b63d7333";surface.fill();surface.strokeStyle="#e08ba5";surface.stroke();surface.restore();
  }
  drawEffect(world,actor,surface) {
    if(actor.pose<this.strike||actor.pose>=this.fade)return;
    const {x,y,rx,ry}=this.area(world,actor);surface.save();surface.translate(x,y-12);
    surface.strokeStyle="#ffbdd5";surface.lineWidth=3;
    for(let i=0;i<3;i++){surface.beginPath();const a=actor.pose*.9+i*Math.PI*2/3;
      surface.ellipse(0,0,rx*.9,ry*.85,a*.25,a,a+1.8);surface.stroke();}
    surface.restore();
  }
}

class AegisAction extends GroundSuperAction {
  constructor() {
    super(ACTION.AEGIS,{ name:"수호의 결계",rx:72,ry:48,strike:4,fade:7,knockback:42,
      poses:[[0,75],[1,80],[2,80],[3,85],[4,80],[5,80],[6,80],[7,85],[7,90],[0,100]] });
  }
  frame(world,actor) {
    if(actor.pose>=this.strike&&actor.pose<this.fade&&!actor.sequence.guarded){actor.sequence.guarded=true;world.castGuard(actor);}
    super.frame(world,actor);
  }
  drawGround(world,actor,surface) { const area=this.area(world,actor);surface.save();traceGroundEllipse(surface,area);
    surface.fillStyle="#5a9be842";surface.fill();surface.strokeStyle="#9ddcff";surface.lineWidth=2;surface.stroke();surface.restore(); }
  drawEffect(world,actor,surface) { if(actor.pose<this.strike)return; const {x,y}=this.area(world,actor);
    surface.save();surface.strokeStyle="#d7efff";surface.lineWidth=3;surface.beginPath();surface.moveTo(x-17,y-46);
    surface.lineTo(x+17,y-46);surface.lineTo(x+14,y-22);surface.lineTo(x,y-12);surface.lineTo(x-14,y-22);surface.closePath();surface.stroke();surface.restore(); }
}

class SpiritLegionAction extends AegisAction {
  constructor() {
    super();this.id=ACTION.SPIRIT_LEGION;this.name="정령 군단";this.bounds={x:-48,y:-32,width:96,height:64};this.fade=6;
    this.poses=[[0,75],[1,80],[2,80],[3,85],[4,80],[5,85],[6,85],[7,85],[7,90],[0,100]];
  }
  frame(world,actor) {
    if(actor.pose>=this.strike&&actor.pose<this.fade&&!actor.sequence.summoned){actor.sequence.summoned=true;callSpirits(actor,3,8000);}
    GroundSuperAction.prototype.frame.call(this,world,actor);
  }
  drawGround(world,actor,surface) { const area=this.area(world,actor);surface.save();traceGroundEllipse(surface,area);
    surface.fillStyle="#52d9b52a";surface.fill();surface.strokeStyle="#8fffe2";surface.lineWidth=2;surface.stroke();surface.restore(); }
  drawEffect() {}
}

const actionBehaviors = new Map([
  new BattleAction(ACTION.IDLE),
  new BattleAction(ACTION.WALK),
  new DashAction(ACTION.DASH),
  new RollAction(),
  new DashAttackAction(),
  new DashAttackAction(ACTION.DASH_VERTICAL, verticalAttack),
  new DashAttackAction(ACTION.DASH_LIFT, liftAttack),
  new JumpAction(ACTION.JUMP),
  new MeleeAction(ACTION.AIR_ATTACK, { variant: quickAirAttack, interrupt: ACTION.JUMP }),
  new MeleeAction(ACTION.AIR_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.AIR_ATTACK }),
  new MeleeAction(ACTION.AIR_FINISH, { variant: liftAttack, baseMotion: ACTION.AIR_ATTACK }),
  new MeleeAction(ACTION.ATTACK),
  new MeleeAction(ACTION.ATTACK_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.ATTACK }),
  new MeleeAction(ACTION.ATTACK_LIFT, { variant: liftAttack, baseMotion: ACTION.ATTACK }),
  new MeleeAction(ACTION.LAUNCH, { variant: liftAttack, baseMotion: ACTION.ATTACK, cooldown: combatPacing.launchCooldown }),
  new WindupMeleeAction(ACTION.ULTIMATE, { cooldown: 2000 }),
  new WhirlwindAction(),
  new ThunderSlamAction(),
  new GravityWellAction(),
  new SanctuaryAction(),
  new ArrowRainAction(),
  new ShadowDanceAction(),
  new AegisAction(),
  new SpiritLegionAction(),
  new BattleAction(ACTION.HIT),
  new BattleAction(ACTION.KNOCKBACK),
  new BattleAction(ACTION.DOWN),
].map(action => [action.id, action]));

class CharacterCombat {
  constructor({ overrides = [], superMove = null } = {}) {
    this.overrides = new Map(overrides.map(action => [action.id, action]));
    this.superMove = superMove;
  }

  action(id) { return this.overrides.get(id) ?? actionBehaviors.get(id); }
  clip(actions, id, direction, role) {
    const override = this.overrides.get(id);
    if (override?.variant || (override instanceof LaserCannonAction || override instanceof DivineProtectionAction || override instanceof ChargeStrikeAction)) return override.clip(actions, direction, role);
    if (id === ACTION.AIR_ATTACK) return quickAirAttack.clip(actions);
    const derived = id === this.superMove || id === ACTION.LAUNCH || id === ACTION.ROLL || comboSteps.has(id);
    return actions[id] ?? (derived ? this.action(id).clip?.(actions, direction, role) : undefined);
  }
  input(button, actor) {
    if (button === ACTION.ATTACK && actor.air) return ACTION.AIR_ATTACK;
    return button === ACTION.SUPER ? this.superMove : button;
  }
}

class SwordsmanCombat extends CharacterCombat {
  constructor() { super({ superMove: ACTION.WHIRLWIND, overrides: [new RisingSlashAction()] }); }

  input(button, actor) {
    if (button === ACTION.ATTACK && actor.motion === ACTION.DASH) return ACTION.DASH_ATTACK;
    return super.input(button, actor);
  }
}

const characterCombat = Object.freeze({
  assassin: new CharacterCombat({ superMove: ACTION.SHADOW_DANCE, overrides: [new StealthAction()] }),
  guardian: new CharacterCombat({ superMove: ACTION.AEGIS, overrides: [new ChargeStrikeAction()] }),
  summoner: new CharacterCombat({ superMove: ACTION.SPIRIT_LEGION, overrides: [
    new SummonSpiritAction(),
    new ProjectileAction(ACTION.ATTACK),
    new ProjectileAction(ACTION.ATTACK_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.ATTACK_LIFT, { variant: liftAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.AIR_ATTACK, { variant: quickAirAttack, interrupt: ACTION.JUMP }),
    new ProjectileAction(ACTION.AIR_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.AIR_ATTACK }),
    new ProjectileAction(ACTION.AIR_FINISH, { variant: liftAttack, baseMotion: ACTION.AIR_ATTACK }),
  ] }),
  archer: new CharacterCombat({ superMove: ACTION.ARROW_RAIN, overrides: [
    new ProjectileAction(ACTION.ATTACK),
    new ProjectileAction(ACTION.ATTACK_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.ATTACK_LIFT, { variant: liftAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.AIR_ATTACK, { variant: quickAirAttack, interrupt: ACTION.JUMP }),
    new ProjectileAction(ACTION.AIR_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.AIR_ATTACK }),
    new ProjectileAction(ACTION.AIR_FINISH, { variant: liftAttack, baseMotion: ACTION.AIR_ATTACK }),
    new ProjectileAction(ACTION.LAUNCH, { variant: liftAttack, baseMotion: ACTION.ATTACK, cooldown: combatPacing.launchCooldown }),
    new PiercingShotAction(),
  ] }),
  swordsman: new SwordsmanCombat(),
  mage: new CharacterCombat({ superMove: ACTION.GRAVITY_WELL, overrides: [
    new ProjectileAction(ACTION.ATTACK),
    new ProjectileAction(ACTION.ATTACK_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.ATTACK_LIFT, { variant: liftAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.AIR_ATTACK, { variant: quickAirAttack, interrupt: ACTION.JUMP }),
    new ProjectileAction(ACTION.AIR_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.AIR_ATTACK }),
    new ProjectileAction(ACTION.AIR_FINISH, { variant: liftAttack, baseMotion: ACTION.AIR_ATTACK }),
    new LaserCannonAction(),
  ] }),
  monk: new CharacterCombat({ superMove: ACTION.THUNDER_SLAM, overrides: [new RisingPunchAction()] }),
  saint: new CharacterCombat({ superMove: ACTION.SANCTUARY, overrides: [new DivineProtectionAction()] }),
});
