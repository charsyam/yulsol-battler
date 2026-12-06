const comboSteps = new Map();
const comboNames = ["가로 공격", "세로 공격", "띄워올리기"];
for (const chain of [
  [ACTION.ATTACK, ACTION.ATTACK_VERTICAL, ACTION.ATTACK_LIFT],
  [ACTION.DASH_ATTACK, ACTION.DASH_VERTICAL, ACTION.DASH_LIFT],
]) {
  for (const [index, id] of chain.entries()) {
    comboSteps.set(id, { index, name: comboNames[index], next: chain[index + 1], dash: chain[0] === ACTION.DASH_ATTACK });
  }
}

class AttackCombo {
  constructor(windowMs) {
    this.windowMs = windowMs;
    this.reset();
  }

  reset() {
    this.action = null;
    this.chain = null;
    this.cast = null;
    this.remaining = 0;
    this.recovering = false;
  }

  start(action, continuation, cast) {
    if (!comboSteps.has(action)) {
      this.reset();
      return null;
    }
    this.action = action;
    this.chain = continuation ?? {};
    this.cast = cast;
    this.remaining = 0;
    this.recovering = false;
    return this.chain;
  }

  confirmed(continuation) { return continuation === this.chain && Boolean(this.cast?.hit); }

  missed(cast) { return Boolean(cast && cast === this.cast && !cast.hit); }

  finish(action) {
    if (action !== this.action) return;
    if (comboSteps.get(action).next) {
      this.remaining = this.windowMs;
      this.recovering = true;
    } else this.reset();
  }

  advance(elapsed, queued) {
    if (!this.recovering) return;
    this.remaining = Math.max(0, this.remaining - elapsed);
    if (!this.remaining && !queued) this.reset();
  }

  canContinue(actor) {
    if (this.remaining > 0) return true;
    if (!this.action || actor.motion !== this.action || !actor.sequence) return false;
    if (actor.sequence.behavior.projectile) return Boolean(actor.sequence.launched);
    const first = actor.sequence.clip.frames.findIndex(frame => frame.boxes.hitbox);
    return first >= 0 && actor.pose >= first;
  }

  input(actor, firstAction) {
    const step = comboSteps.get(this.action);
    if (!step) return { action: firstAction };
    if (step.next && this.canContinue(actor)) return { action: step.next, continuation: this.chain, dash: step.dash };
    return actor.motion === this.action && actor.sequence ? null : { action: firstAction };
  }
}

class ComboVariant {
  constructor(style, { poses, durations, dashDurations, spread, reach, lift = null }) {
    this.style = style;
    this.poses = poses;
    this.durations = durations;
    this.dashDurations = dashDurations;
    this.spread = spread;
    this.reach = reach;
    this.lift = lift;
    this.clips = new WeakMap();
  }

  clip(actions, direction, role, baseMotion) {
    if (!actions[baseMotion]) return undefined;
    if (!this.clips.has(actions)) this.clips.set(actions, new Map());
    const clips = this.clips.get(actions);
    if (!clips.has(baseMotion)) {
      const source = actions[ACTION.ULTIMATE];
      const base = actions[baseMotion];
      const authored = base.frames.flatMap(frame => frame.boxes.hitbox ? [frame.boxes.hitbox] : []);
      const peak = authored.reduce((largest, box) => !largest || box.width * box.height > largest.width * largest.height ? box : largest, null);
      const box = this.hitbox(peak, direction);
      const durations = baseMotion === ACTION.DASH_ATTACK ? this.dashDurations : this.durations;
      const frames = this.poses.map((spritePose, pose) => ({
        spritePose, ms: durations[pose], fx: pose > 0,
        boxes: { ...source.frames[spritePose].boxes, hitbox: pose === 1 || pose === 2 ? box : null },
      }));
      clips.set(baseMotion, { sheet: source.sheet, frames, comboFx: { style: this.style, role } });
    }
    return clips.get(baseMotion);
  }

  hitbox(box, direction) {
    const horizontal = direction === "east" || direction === "west";
    const width = Math.round(box.width * (horizontal ? this.reach : this.spread));
    const height = Math.round(box.height * (horizontal ? this.spread : this.reach));
    const x = horizontal ? box.x + (direction === "west" ? box.width - width : 0) : box.x + (box.width - width) / 2;
    const y = horizontal ? box.y + (box.height - height) / 2 : box.y + (direction === "north" ? box.height - height : 0);
    return { x: Math.round(x), y: Math.round(y), width, height };
  }
}

const verticalAttack = new ComboVariant("vertical", {
  poses: [1, 3, 5, 6], durations: [84, 73, 89, 110], dashDurations: [53, 64, 76, 55], spread: .78, reach: 1.42,
});
const liftAttack = new ComboVariant("lift", {
  poses: [2, 4, 6, 7], durations: [94, 77, 97, 116], dashDurations: [55, 69, 82, 60], spread: 1.05, reach: 1.33,
  lift: { duration: 365, peak: 22 },
});

const comboColors = {
  swordsman: ["#e58944", "#fff0b5"], mage: ["#9653d4", "#f4dfff"],
  monk: ["#f18c47", "#fff2bc"], saint: ["#efb446", "#fffdd7"],
};

function makeComboEffect({ style, role }, { width, height }) {
  const atlas = document.createElement("canvas");
  atlas.width = width * 4;
  atlas.height = height;
  const ctx = atlas.getContext("2d");
  const [edge, core] = comboColors[role];
  for (let pose = 1; pose <= 3; pose += 1) {
    ctx.save();
    ctx.translate(pose * width, 0);
    ctx.scale(width / 64, height / 64);
    ctx.globalAlpha = pose === 3 ? .46 : 1;
    ctx.beginPath();
    if (style === "vertical") {
      ctx.moveTo(39 + pose * 2, 5);
      ctx.quadraticCurveTo(41, 29, 24 - pose * 3, 59);
    } else {
      ctx.moveTo(7, 51 - pose);
      ctx.quadraticCurveTo(37 + pose * 4, 57, 52 - pose * 3, 8);
    }
    ctx.lineCap = "round";
    ctx.strokeStyle = edge;
    ctx.lineWidth = 13;
    ctx.stroke();
    ctx.strokeStyle = core;
    ctx.lineWidth = 6;
    ctx.stroke();
    ctx.fillStyle = core;
    ctx.fillRect(12 + pose * 4, 45 - pose * 3, 4, 3);
    ctx.fillRect(43 - pose * 2, 17 - pose * 2, 3, 4);
    ctx.restore();
  }
  return atlas;
}
