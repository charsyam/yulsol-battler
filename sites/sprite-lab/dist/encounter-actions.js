class WarningAction extends BattleAction {
  constructor(id, { durations, strike = 4, recovery = 6, knockback }) {
    super(id, { attack: true });
    this.durations = durations;
    this.strike = strike;
    this.recovery = recovery;
    this.windup = durations.slice(0, strike).reduce((total, ms) => total + ms, 0);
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
    if (actor.pose >= this.recovery) return;
    const area = actor.sequence.threat.area;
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
    if (actor.pose >= this.strike) return;
    const x = Math.round(actor.x);
    const y = Math.round(actor.y) - 42;
    surface.fillStyle = "#522821";
    surface.fillRect(x - 4, y - 2, 8, 12);
    surface.fillStyle = "#ffe4a4";
    surface.fillRect(x - 1, y, 2, 5);
    surface.fillRect(x - 1, y + 7, 2, 2);
  }

  drawHitbox(world, actor, surface) {
    if (!this.active(actor)) return;
    this.trace(surface, actor.sequence.threat.activeArea ?? actor.sequence.threat.area);
    surface.strokeStyle = "#ff8ca0";
    surface.stroke();
  }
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

  trace(surface, { x, y, dx, dy, from, to, halfWidth }, scale = 1) {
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
    const area = actor.sequence.threat.activeArea;
    if (!this.active(actor) || !area) return;
    this.trace(surface, area);
    surface.fillStyle = "#ffe98a9c";
    surface.fill();
  }
}

class QuakeWarningAction extends WarningAction {
  constructor() {
    super(ACTION.ENEMY_QUAKE, { durations: [210, 210, 210, 210, 90, 90, 145, 155], knockback: 34 });
  }

  plan(world, actor) { return { area: { x: actor.x, y: actor.y, rx: 62, ry: 41 } }; }
  trace(surface, area, scale) { traceGroundEllipse(surface, area, scale); }
}

const encounterActions = new Map([
  new LaneWarningAction(ACTION.ENEMY_CLEAVE, { durations: [160, 160, 160, 160, 75, 75, 100, 125],
    length: 46, halfWidth: 16, knockback: 20 }),
  new ChargeWarningAction(),
  new QuakeWarningAction(),
].map(action => [action.id, action]));
for (const action of encounterActions.values()) actionBehaviors.set(action.id, action);

const ENCOUNTER = Object.freeze({
  ELITE: Object.freeze({ name: "정예 파수꾼", role: "monk", hp: 28, armor: 3, ward: 2, speed: 45, rest: 1550,
    patterns: [ACTION.ENEMY_CLEAVE], reward: true, color: "#ffd387" }),
  BOSS: Object.freeze({ name: "훈련장 수호자", role: "swordsman", hp: 76, int: 6, armor: 4, ward: 3, speed: 47, rest: 1550,
    patterns: [ACTION.ENEMY_CHARGE, ACTION.ENEMY_QUAKE], color: "#ff9f91" }),
});
