const swordsmanSkillMultipliers = Object.freeze({
  [ACTION.ULTIMATE]: 1.8,
  [ACTION.WHIRLWIND]: 3,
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
    if (actor.motion === ACTION.ULTIMATE) [radius, degrees] = [76, 65];
    else if (basic) [radius, degrees] = [actor.motion === ACTION.ATTACK_LIFT ? 56 : 42, 70];
  } else if (actor.role === "saint") {
    if (actor.motion === ACTION.ULTIMATE) [radius, degrees] = [52, 180];
    else if (basic) [radius, degrees] = [50, 60];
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

class UltimateProjectileAction extends ProjectileAction {
  invulnerable(actor) { return !actor.sequence.launched; }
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
    actor.air = { elapsed: 0, duration: actor.sequence.clip.frames.reduce((sum, frame) => sum + frame.ms, 0) };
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
      name: "천둥 강타", rx: 72, ry: 48, strike: 4, fade: 9,
      poses: [[0, 75], [1, 80], [2, 85], [3, 90], [5, 70], [5, 60],
        [5, 60], [6, 65], [6, 65], [7, 70], [7, 75], [0, 95]],
    });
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
    traceGroundEllipse(surface, area);
    surface.fillStyle = box ? "#41c7fb43" : "#2c499323";
    surface.fill();
    surface.lineWidth = box ? 2 : 1;
    surface.strokeStyle = box ? "#9fefff" : phase < 0 ? "#74d1eb8c" : "#94cee66b";
    if (phase < 0) surface.setLineDash([4, 5]);
    surface.stroke();

    const ripple = phase < 0 ? .16 + actor.pose * .09 : Math.min(1, .23 + phase * .15);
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
    surface.globalAlpha = Math.max(.13, 1 - phase * .16);
    for (let i = 0; i < 8; i += 1) {
      const angle = (i + .5) * Math.PI / 4;
      const px = Math.round(x + Math.cos(angle) * rx * .86);
      const py = Math.round(y + Math.sin(angle) * ry * .86);
      surface.fillStyle = "#93e9ff";
      surface.fillRect(px - 4, py, 9, 2);
      surface.fillRect(px - 1, py - 2, 3, 5);
      surface.fillStyle = "#faf3c4";
      surface.fillRect(px + (i % 2 ? 4 : -5), py - 5 - phase, 2, 2);
      if (phase > 3 || (phase > 0 && (i + phase) % 3 === 0)) continue;

      const zig = (i + phase) % 2 ? 1 : -1;
      const height = 33 + (i * 7 + phase * 3) % 16;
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
    if (phase < 3) {
      surface.fillStyle = "#fff6cb";
      surface.fillRect(x - 5 + phase, y - 2, 11 - 2 * phase, 3);
      surface.fillRect(x - 1, y - 7 + phase, 3, 9 - phase);
    }
    surface.restore();
  }
}

class GravityWellAction extends GroundSuperAction {
  constructor() {
    super(ACTION.GRAVITY_WELL, {
      name: "중력 우물", rx: 60, ry: 42, strike: 6, fade: 8,
      poses: [[0, 60], [1, 65], [2, 80], [3, 80], [4, 85], [4, 85],
        [5, 70], [5, 65], [6, 65], [6, 65], [7, 75], [0, 90]],
    });
  }

  step(world, actor, elapsed) {
    if (actor.pose >= 2 && actor.pose < this.strike) {
      const speed = 155 * (1 + world.upgradeRank(actor, "pull") * .35);
      world.pullGroundVictims(actor, this.area(world, actor), speed * elapsed / 1000);
    }
    return true;
  }

  drawGround(world, actor, surface) {
    const box = this.hitbox(world, actor);
    const area = this.area(world, actor, box ?? this.bounds);
    surface.save();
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
    const { x, y, rx, ry } = this.area(world, actor, this.hitbox(world, actor) ?? this.bounds);
    const phase = actor.pose - this.strike;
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

class SanctuaryAction extends GroundSuperAction {
  constructor() {
    super(ACTION.SANCTUARY, {
      name: "성역", rx: 66, ry: 46, strike: 4, fade: 7, knockback: 29,
      poses: [[0, 75], [1, 80], [2, 80], [3, 85], [4, 80], [5, 70],
        [5, 65], [6, 65], [6, 65], [7, 75], [7, 80], [0, 90]],
    });
  }

  frame(world, actor) {
    if (actor.pose === this.strike) world.castHeal(actor, 18);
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
    if (phase < 0 || phase > 4) return;
    const { x, y, rx, ry } = this.area(world, actor, this.hitbox(world, actor) ?? this.bounds);
    surface.save();
    surface.globalAlpha = 1 - phase * .19;
    for (let i = 0; i < 6; i += 1) {
      const angle = (i + .5) * Math.PI / 3;
      const px = Math.round(x + Math.cos(angle) * rx * .72);
      const py = Math.round(y + Math.sin(angle) * ry * .72);
      const height = 18 + i % 3 * 5 + phase * 2;
      surface.fillStyle = "#ffcd62";
      surface.fillRect(px - 3, py - height, 6, height);
      surface.fillStyle = "#fff9d1";
      surface.fillRect(px - 1, py - height - 5, 2, height + 5);
      surface.fillRect(px - 5, py - height + 3, 10, 2);
    }
    surface.fillStyle = "#fff9d1";
    surface.fillRect(x - 1, y - 49 - phase * 3, 3, 15);
    surface.fillRect(x - 5, y - 45 - phase * 3, 11, 3);
    surface.restore();
  }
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
    if (override?.variant) return override.clip(actions, direction, role);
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
  swordsman: new SwordsmanCombat(),
  mage: new CharacterCombat({ superMove: ACTION.GRAVITY_WELL, overrides: [
    new ProjectileAction(ACTION.ATTACK),
    new ProjectileAction(ACTION.ATTACK_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.ATTACK_LIFT, { variant: liftAttack, baseMotion: ACTION.ATTACK }),
    new ProjectileAction(ACTION.AIR_ATTACK, { variant: quickAirAttack, interrupt: ACTION.JUMP }),
    new ProjectileAction(ACTION.AIR_VERTICAL, { variant: verticalAttack, baseMotion: ACTION.AIR_ATTACK }),
    new ProjectileAction(ACTION.AIR_FINISH, { variant: liftAttack, baseMotion: ACTION.AIR_ATTACK }),
    new UltimateProjectileAction(ACTION.ULTIMATE, { cooldown: actionBehaviors.get(ACTION.ULTIMATE).cooldown }),
  ] }),
  monk: new CharacterCombat({ superMove: ACTION.THUNDER_SLAM }),
  saint: new CharacterCombat({ superMove: ACTION.SANCTUARY }),
});
