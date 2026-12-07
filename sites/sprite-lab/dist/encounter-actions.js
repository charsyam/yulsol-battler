const encounterColors = {
  steel: ["#e0804d", "#fff1bf"],
  stone: ["#c0825f", "#ffca9a"],
  crystal: ["#53a6e2", "#c7f9ff"],
  spore: ["#ac56d4", "#eaceff"],
  spirit: ["#996af0", "#ebdbff"],
  fault: ["#f45c72", "#ffe0b5"],
  seal: ["#e263a7", "#fff0c5"],
};

function encounterStroke(surface, [edge, core], width) {
  surface.lineCap = "round";
  surface.lineJoin = "round";
  surface.strokeStyle = edge;
  surface.lineWidth = width;
  surface.stroke();
  surface.strokeStyle = core;
  surface.lineWidth = Math.max(1, width * .32);
  surface.stroke();
}

function encounterSparks(surface, x, y, rx, ry, progress, [edge, core], count = 12) {
  const particles = motionPreference.matches ? 4 : count;
  const lift = Math.sin(Math.PI * progress);
  for (let i = 0; i < particles; i += 1) {
    const angle = i * 2.399963;
    const travel = (.26 + .74 * progress) * (.63 + .12 * (i % 4));
    const px = Math.round(x + Math.cos(angle) * rx * travel);
    const py = Math.round(y + Math.sin(angle) * ry * travel - (5 + i % 5 * 4) * lift);
    const size = 2 + i % 3;
    fill(surface, edge, px, py, size, size);
    fill(surface, core, px + 1, py, size - 1, 1);
  }
}

function encounterPulse(surface, { x, y, rx, ry, inner = .16 }, progress, colors, width = 7) {
  const radius = inner + (.99 - inner) * (1 - (1 - progress) ** 2);
  surface.beginPath();
  surface.ellipse(x, y, rx * radius, ry * radius, 0, 0, 2 * Math.PI);
  encounterStroke(surface, colors, width * (1 - progress * .6));
  encounterSparks(surface, x, y, rx, ry, progress, colors);
}

function encounterCrescent(surface, { x, y, dx, dy, radius, angle }, progress, width) {
  const aim = Math.atan2(dy, dx);
  const start = aim - angle;
  const arc = 2 * angle;
  const tip = start + arc * Math.min(1, .16 + progress * 1.65);
  const tail = Math.max(start, tip - arc * .67);
  surface.beginPath();
  surface.arc(x, y - 7, radius, tail, tip);
  encounterStroke(surface, encounterColors.steel, width * (1 - progress * .7));
  surface.beginPath();
  surface.arc(x, y - 7, radius * .82, tail, tip - (tip - tail) * .23);
  encounterStroke(surface, encounterColors.steel, 2.5);
  if (progress < .55) encounterSparks(surface, x + Math.cos(tip) * radius, y + Math.sin(tip) * radius - 7,
    18, 12, progress, encounterColors.steel, 6);
}

function encounterCrack(surface, { x, y, dx, dy, from, to, halfWidth }, progress, colors) {
  const end = from + (to - from) * Math.min(1, .38 + progress * 2.3);
  const steps = 8;
  surface.beginPath();
  surface.moveTo(x + dx * from, y + dy * from);
  for (let i = 1; i <= steps; i += 1) {
    const distance = from + (end - from) * i / steps;
    const shift = i === steps ? 0 : (i % 2 ? 1 : -1) * halfWidth * (.28 + .12 * (i % 3));
    surface.lineTo(x + dx * distance - dy * shift, y + dy * distance + dx * shift);
  }
  encounterStroke(surface, colors, 8 * (1 - progress * .65));
}

class WarningAction extends BattleAction {
  constructor(id, { durations, strike = 4, recovery = 6, knockback }) {
    super(id, { attack: true });
    this.durations = durations;
    this.strike = strike;
    this.recovery = recovery;
    this.windup = durations.slice(0, strike).reduce((total, ms) => total + ms, 0);
    this.poseStarts = durations.map((_, index) => durations.slice(0, index).reduce((total, ms) => total + ms, 0));
    this.knockback = knockback;
    this.clips = new WeakMap();
  }

  clip(actions) {
    if (!this.clips.has(actions)) {
      const source = actions[ACTION.ULTIMATE];
      const frames = this.durations.map((ms, spritePose) => ({
        ms, spritePose, boxes: { ...source.frames[spritePose].boxes, hitbox: null },
      }));
      this.clips.set(actions, { sheet: source.sheet, frames });
    }
    return this.clips.get(actions);
  }

  start(world, actor) { actor.sequence.threat = this.plan(world, actor, actor.direction); }
  canReach(world, actor, direction, victim) { return world.insideGround(victim, this.plan(world, actor, direction).area); }
  active(actor) { return actor.pose >= this.strike && actor.pose < this.recovery; }

  frame(world, actor) {
    if (this.active(actor)) world.groundHits(actor, actor.sequence.threat.area, this.knockback);
  }

  drawGround(world, actor, surface) {
    const area = actor.sequence.threat?.area;
    if (!area || actor.pose >= this.recovery) return;
    const active = this.active(actor);
    const progress = Math.min(1, actor.sequence.elapsed / this.windup);
    surface.save();
    this.trace(surface, area);
    surface.globalAlpha = .18 + .22 * progress;
    surface.fillStyle = active ? "#ff954f" : "#e85745";
    surface.fill();
    surface.globalAlpha = 1;
    surface.strokeStyle = active ? "#fff2b0" : "#ffbf82";
    surface.lineWidth = 2;
    surface.stroke();
    if (!active) {
      surface.setLineDash([3, 4]);
      surface.strokeStyle = "#ffd39b";
      surface.lineWidth = 1;
      this.trace(surface, area, .2 + .76 * progress);
      surface.stroke();
    }
    surface.restore();
  }

  drawEffect(world, actor, surface) {
    if (actor.pose >= this.strike) {
      const threat = actor.sequence.threat;
      const progress = this.releaseProgress(actor);
      if (!threat || progress < 0 || progress >= 1) return;
      surface.save();
      surface.globalAlpha = 1 - progress * .8;
      this.drawRelease(surface, actor, threat, progress);
      surface.restore();
      return;
    }
    const x = Math.round(actor.x);
    const y = Math.round(actor.y) - (actor.monster?.boss ? actor.monster.height + 26 : 42);
    surface.fillStyle = "#522821";
    surface.fillRect(x - 4, y - 2, 8, 12);
    surface.fillStyle = "#ffe4a4";
    surface.fillRect(x - 1, y, 2, 5);
    surface.fillRect(x - 1, y + 7, 2, 2);
  }

  releaseProgress(actor, pose = this.strike, duration = 345) {
    return (actor.sequence.elapsed - this.poseStarts[pose]) / duration;
  }

  drawRelease() {}

  drawHitbox(world, actor, surface) {
    const threat = actor.sequence.threat;
    if (!threat || !this.active(actor)) return;
    this.trace(surface, threat.activeArea ?? threat.area);
    surface.strokeStyle = "#ff8ca0";
    surface.stroke();
  }
}

function traceWarningLane(surface, { x, y, dx, dy, from, to, halfWidth }, scale = 1) {
  const center = (from + to) / 2;
  const span = (to - from) / 2 * scale;
  const width = halfWidth * scale;
  const start = center - span;
  const end = center + span;
  surface.beginPath();
  surface.moveTo(x + dx * start - dy * width, y + dy * start + dx * width);
  surface.lineTo(x + dx * end - dy * width, y + dy * end + dx * width);
  surface.lineTo(x + dx * end + dy * width, y + dy * end - dx * width);
  surface.lineTo(x + dx * start + dy * width, y + dy * start - dx * width);
  surface.closePath();
}

class LaneWarningAction extends WarningAction {
  constructor(id, options) {
    super(id, options);
    this.length = options.length;
    this.halfWidth = options.halfWidth;
  }

  plan(world, actor, direction) {
    const lane = world.threatLane(actor, direction, this.length, this.halfWidth);
    return { ...lane, area: world.laneArea(lane, 0, lane.distance) };
  }

  trace(surface, area, scale) { traceWarningLane(surface, area, scale); }

  drawRelease(surface, actor, { area }, progress) {
    const radius = area.to - area.from;
    if (radius < 1) return;
    encounterCrescent(surface, { ...area, radius, angle: Math.atan2(area.halfWidth, radius) },
      progress, actor.encounter?.elite || actor.encounter === ENCOUNTER.ELITE ? 10 : 7);
  }
}

class ChargeWarningAction extends LaneWarningAction {
  constructor() {
    super(ACTION.ENEMY_CHARGE, { durations: [175, 175, 175, 175, 120, 120, 130, 150],
      length: 112, halfWidth: 16, knockback: 28 });
  }

  frame() {}

  step(world, actor, elapsed) {
    if (this.active(actor)) world.advanceCharge(actor, elapsed / (this.durations[4] + this.durations[5]), this.knockback);
    return true;
  }

  drawGround(world, actor, surface) {
    super.drawGround(world, actor, surface);
    const area = actor.sequence.threat?.activeArea;
    if (!this.active(actor) || !area) return;
    this.trace(surface, area);
    surface.fillStyle = "#ffe98a9c";
    surface.fill();
  }

  drawRelease(surface, actor, { area }, progress) {
    const { x, y, dx, dy, to, halfWidth } = area;
    const front = Math.max(0, Math.min(to, (actor.x - x) * dx + (actor.y - y) * dy));
    const trail = Math.min(front, 44 + halfWidth);
    const tipX = x + dx * front;
    const tipY = y + dy * front;
    for (const side of [-1, 0, 1]) {
      surface.beginPath();
      surface.moveTo(tipX - dx * trail - dy * side * halfWidth, tipY - dy * trail + dx * side * halfWidth - 5);
      surface.lineTo(tipX - dy * side * halfWidth * .58, tipY + dx * side * halfWidth * .58 - 6);
      encounterStroke(surface, encounterColors.steel, side ? 3 : 7);
    }
    encounterSparks(surface, tipX - dx * trail * .55, tipY - dy * trail * .55, 24, 14, progress, encounterColors.stone);
  }
}

class QuakeWarningAction extends WarningAction {
  constructor() {
    super(ACTION.ENEMY_QUAKE, { durations: [210, 210, 210, 210, 90, 90, 145, 155], knockback: 34 });
  }

  plan(world, actor) { return { area: { x: actor.x, y: actor.y, rx: 62, ry: 41 } }; }
  trace(surface, area, scale) { traceGroundEllipse(surface, area, scale); }

  drawRelease(surface, actor, { area }, progress) {
    encounterPulse(surface, area, progress, encounterColors.stone, 10);
    encounterSparks(surface, area.x, area.y, area.rx * .8, area.ry * .72, progress, encounterColors.steel, 9);
  }
}

class ScenarioWarningAction extends WarningAction {
  constructor(id, durations, tint, recovery = 6, release) {
    super(id, { durations, recovery });
    this.tint = tint;
    if (release) this.drawRelease = release;
  }

  drawGround(world, actor, surface) {
    const area = actor.sequence.threat?.area;
    if (!area || actor.pose >= this.recovery) return;
    this.paintWarning(surface, area, this.active(actor));
  }

  paintWarning(surface, area, active, queued = false) {
    surface.save();
    this.trace(surface, area);
    surface.globalAlpha = active ? .43 : queued ? .1 : .19;
    surface.fillStyle = this.tint;
    surface.fill();
    surface.globalAlpha = queued ? .58 : 1;
    surface.strokeStyle = this.tint;
    surface.lineWidth = active ? 3 : 1.5;
    if (!active) surface.setLineDash([5, 4]);
    surface.stroke();
    surface.restore();
  }

  trace(surface, area) {
    surface.beginPath();
    if (area.centers) {
      for (const [x, y] of area.centers) {
        surface.moveTo(x + area.rx, y);
        surface.ellipse(x, y, area.rx, area.ry, 0, 0, Math.PI * 2);
      }
    } else if (area.spread !== undefined) {
      const { x, y, dx, dy, reach, spread } = area;
      const aim = Math.atan2(dy, dx);
      const spacing = Math.atan(spread);
      for (const offset of [-spacing, 0, spacing]) {
        const vx = Math.cos(aim + offset);
        const vy = Math.sin(aim + offset);
        const start = 13, end = reach + start, width = 5;
        surface.moveTo(x + vx * start - vy * width, y + vy * start + vx * width);
        surface.lineTo(x + vx * end - vy * width, y + vy * end + vx * width);
        surface.lineTo(x + vx * end + vy * width, y + vy * end - vx * width);
        surface.lineTo(x + vx * start + vy * width, y + vy * start - vx * width);
        surface.closePath();
      }
    } else if (area.reach !== undefined) {
      const { x, y, reach: r, halfWidth: w } = area;
      surface.moveTo(x - w, y - r);
      for (const [dx, dy] of [[w,-r],[w,-w],[r,-w],[r,w],[w,w],[w,r],[-w,r],[-w,w],[-r,w],[-r,-w],[-w,-w]]) {
        surface.lineTo(x + dx, y + dy);
      }
      surface.closePath();
    } else {
      surface.ellipse(area.x, area.y, area.rx, area.ry, 0, 0, Math.PI * 2);
    }
  }
}

class SweepWarningAction extends ScenarioWarningAction {
  constructor() { super(ACTION.ENEMY_SWEEP, [155, 175, 195, 210, 105, 110, 165, 160], "#ffac68"); }

  trace(surface, { x, y, dx, dy, radius, angle }) {
    const aim = Math.atan2(dy, dx);
    surface.beginPath();
    surface.moveTo(x, y);
    surface.arc(x, y, radius, aim - angle, aim + angle);
    surface.closePath();
  }

  drawRelease(surface, actor, { area }, progress) {
    encounterCrescent(surface, area, progress, 15);
  }
}

class RingWarningAction extends ScenarioWarningAction {
  constructor() { super(ACTION.ENEMY_RING, [230, 225, 235, 230, 115, 130, 160, 140], "#df92f0"); }

  trace(surface, { x, y, rx, ry, inner }) {
    const circle = Math.PI * 2;
    surface.beginPath();
    surface.ellipse(x, y, rx, ry, 0, 0, circle);
    surface.closePath();
    surface.moveTo(x + rx * inner, y);
    surface.ellipse(x, y, rx * inner, ry * inner, 0, 0, -circle, true);
    surface.closePath();
  }

  drawGround(world, actor, surface) {
    super.drawGround(world, actor, surface);
    const area = actor.sequence.threat?.area;
    if (!area || actor.pose >= this.recovery) return;
    const { x, y, rx, ry, inner } = area;
    surface.save();
    surface.strokeStyle = "#b8f5d7";
    surface.lineWidth = 1.5;
    surface.beginPath();
    surface.ellipse(x, y, rx * inner, ry * inner, 0, 0, Math.PI * 2);
    surface.stroke();
    surface.restore();
  }

  drawRelease(surface, actor, { area }, progress) {
    encounterPulse(surface, area, progress, encounterColors.spirit, 11);
  }
}

class FaultWarningAction extends ScenarioWarningAction {
  constructor() { super(ACTION.ENEMY_FAULTS, [195, 200, 205, 220, 180, 220, 240, 180], "#ff8974", 7); }

  lane(area, index) {
    const shift = [0, -area.laneSpacing, area.laneSpacing][index];
    return { ...area, x: area.x - area.dy * shift, y: area.y + area.dx * shift };
  }

  trace(surface, lane) { traceWarningLane(surface, lane); }

  releaseProgress(actor) {
    return actor.pose < this.recovery ? super.releaseProgress(actor, actor.pose, this.durations[actor.pose]) : 1;
  }

  drawRelease(surface, actor, { area }, progress) {
    const lane = this.lane(area, actor.pose - this.strike);
    encounterCrack(surface, lane, progress, encounterColors.fault);
    const distance = lane.to * (.25 + progress * .38);
    encounterSparks(surface, lane.x + lane.dx * distance, lane.y + lane.dy * distance,
      35, 23, progress, encounterColors.fault, 9);
  }

  drawGround(world, actor, surface) {
    const area = actor.sequence.threat?.area;
    if (!area || actor.pose >= this.recovery) return;
    const first = Math.max(0, actor.pose - this.strike);
    for (let index = 2; index >= first; index -= 1) {
      this.paintWarning(surface, this.lane(area, index), actor.pose === this.strike + index, index !== first);
    }
  }

  drawHitbox(world, actor, surface) {
    const area = actor.sequence.threat?.area;
    if (!area || !this.active(actor)) return;
    this.trace(surface, this.lane(area, actor.pose - this.strike));
    surface.strokeStyle = "#ff8ca0";
    surface.stroke();
  }
}

class SealWarningAction extends WarningAction {
  constructor() { super(ACTION.ENEMY_SEAL, { durations: [300, 300, 280, 190, 80, 95, 180, 160] }); }

  markedActor(actor) {
    const id = actor.sequence.threat?.target;
    if (!id || !onlineBattle) return null;
    return id === onlineBattle.id ? player : onlineBattle.actors.get(id);
  }

  drawGround(world, actor, surface) {
    const target = this.markedActor(actor);
    if (!target?.hp || actor.pose >= this.recovery) return;
    const ready = actor.pose === this.strike - 1;
    const released = actor.pose >= this.strike;
    const radius = released ? 34 + (actor.pose - this.strike) * 7 : 28 - actor.pose * 3;
    surface.save();
    surface.beginPath();
    surface.ellipse(target.x, target.y, radius, radius * .63, 0, 0, Math.PI * 2);
    surface.fillStyle = ready ? "#ffcf7d70" : released ? "#fff5ce54" : "#c82d7850";
    surface.fill();
    surface.strokeStyle = ready || released ? "#fff0ac" : "#ff8cb9";
    surface.lineWidth = ready ? 3 : 2;
    if (!ready && !released) surface.setLineDash([5, 4]);
    surface.stroke();
    surface.restore();
  }

  drawEffect(world, actor, surface) {
    if (actor.pose >= this.strike) return super.drawEffect(world, actor, surface);
    const target = this.markedActor(actor);
    if (!target?.hp) return;
    const ready = actor.pose === this.strike - 1;
    const text = ready && target === player ? playKeyboard.label(ACTION.ROLL) + " 구르기" : "봉인 표식";
    const x = Math.round(target.x);
    const y = Math.round(target.y - target.elevation - 72);
    surface.save();
    surface.font = "bold 12px sans-serif";
    surface.textAlign = "center";
    surface.strokeStyle = "#351e31";
    surface.lineWidth = 3;
    surface.strokeText(text, x, y);
    surface.fillStyle = ready ? "#fff0ac" : "#ffc1da";
    surface.fillText(text, x, y);
    surface.restore();
  }

  drawRelease(surface, actor, threat, progress) {
    const target = this.markedActor(actor);
    if (!target) return;
    encounterPulse(surface, { x: target.x, y: target.y, rx: 38, ry: 24 }, progress, encounterColors.seal, 10);
    surface.beginPath();
    surface.moveTo(target.x - 2, target.y - 41 * (1 - progress));
    surface.lineTo(target.x + 5, target.y - 15 * (1 - progress));
    surface.lineTo(target.x, target.y);
    encounterStroke(surface, encounterColors.seal, 8 * (1 - progress));
  }

  drawHitbox() {}
}

function releaseSpores(surface, actor, { area }, progress) {
  for (const [x, y] of area.centers) {
    encounterPulse(surface, { x, y, rx: area.rx, ry: area.ry }, progress, encounterColors.spore, 5);
  }
}

function releaseBurrow(surface, actor, { area }, progress) {
  encounterPulse(surface, area, progress, encounterColors.stone);
  encounterSparks(surface, area.x, area.y - 9, area.rx * .64, area.ry, progress, encounterColors.steel, 9);
}

function releaseVolley(surface, actor, { area: { x, y, dx, dy } }, progress) {
  encounterSparks(surface, x + dx * 16, y + dy * 16 - 14, 25, 16, progress, encounterColors.crystal, 9);
}

function releaseCross(surface, actor, { area: { x, y, reach, halfWidth } }, progress) {
  for (const [dx, dy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) {
    encounterCrack(surface, { x, y, dx, dy, from: 0, to: reach, halfWidth }, progress, encounterColors.fault);
  }
  encounterSparks(surface, x, y, 38, 38, progress, encounterColors.fault);
}

const encounterActions = new Map([
  new LaneWarningAction(ACTION.ENEMY_CLEAVE, { durations: [160, 160, 160, 160, 75, 75, 100, 125],
    length: 46, halfWidth: 16, knockback: 20 }),
  new ChargeWarningAction(),
  new QuakeWarningAction(),
  new ScenarioWarningAction(ACTION.ENEMY_SPORES, [210, 200, 210, 210, 160, 170, 180, 130], "#c186ec", 7, releaseSpores),
  new ScenarioWarningAction(ACTION.ENEMY_BURROW, [180, 145, 160, 175, 105, 100, 130, 140], "#e4a575", 6, releaseBurrow),
  new ScenarioWarningAction(ACTION.ENEMY_VOLLEY, [170, 155, 155, 145, 105, 105, 120, 150], "#72e9ea", 6, releaseVolley),
  new ScenarioWarningAction(ACTION.ENEMY_CROSS, [225, 240, 225, 240, 95, 100, 180, 160], "#ff927e", 6, releaseCross),
  new SweepWarningAction(),
  new RingWarningAction(),
  new FaultWarningAction(),
  new SealWarningAction(),
].map(action => [action.id, action]));
for (const action of encounterActions.values()) actionBehaviors.set(action.id, action);

const ENCOUNTER = Object.freeze({
  ELITE: Object.freeze({ name: "정예 파수꾼", role: "monk", hp: 36, armor: 3, ward: 2, speed: 45, rest: 1430,
    patterns: [ACTION.ENEMY_CLEAVE], reward: true, color: "#ffd387" }),
  BOSS: Object.freeze({ name: "훈련장 수호자", role: "swordsman", hp: 96, int: 6, armor: 4, ward: 3, speed: 47, rest: 1430,
    knockbackImmune: true, patterns: [ACTION.ENEMY_CHARGE, ACTION.ENEMY_QUAKE], color: "#ff9f91" }),
});
