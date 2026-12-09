const comboSteps = new Map();
const comboNames = ["가로 공격", "세로 공격", "띄워올리기"];
const airComboNames = ["공중 첫 공격", "공중 이어치기", "공중 마무리"];
const airOpenerFrames = [20, 34, 16, 12];
const comboFollowFrames = airOpenerFrames.map(ms => Math.round(ms / combatPacing.comboFollowSpeed));
const airBoltFlight = 18;
const comboBoltSpeed = 440;
for (const chain of [
  [ACTION.ATTACK, ACTION.ATTACK_VERTICAL, ACTION.ATTACK_LIFT],
  [ACTION.DASH_ATTACK, ACTION.DASH_VERTICAL, ACTION.DASH_LIFT],
  [ACTION.AIR_ATTACK, ACTION.AIR_VERTICAL, ACTION.AIR_FINISH],
]) {
  const air = chain[0] === ACTION.AIR_ATTACK;
  for (const [index, id] of chain.entries()) {
    comboSteps.set(id, { index, name: (air ? airComboNames : comboNames)[index], next: chain[index + 1],
      dash: chain[0] === ACTION.DASH_ATTACK, air });
  }
}

class AttackCombo {
  constructor() { this.reset(); }

  reset() {
    this.action = null;
    this.chain = null;
    this.cast = null;
    this.heading = null;
    this.followMs = null;
    this.windowMs = null;
    this.requested = false;
  }

  start(action, continuation, cast, heading) {
    if (!comboSteps.has(action)) {
      this.reset();
      return null;
    }
    this.action = action;
    this.chain = continuation ?? {};
    this.cast = cast;
    this.heading = heading;
    this.followMs = null;
    this.windowMs = null;
    this.requested = false;
    return this.chain;
  }

  confirmed(continuation) { return continuation === this.chain && Boolean(this.cast?.hit); }

  missed(cast) { return Boolean(cast && cast === this.cast && !cast.hit); }

  confirm(cast) {
    const step = comboSteps.get(this.action);
    if (cast !== this.cast || !step?.next) return;
    this.windowMs ??= combatPacing.comboInputWindow;
    this.followMs = step.air || step.dash
      ? combatPacing.mobileComboInterval - combatPacing.realTime(comboFollowFrames[0])
      : combatPacing.comboLinkDelay;
  }

  finish(action) {
    if (action !== this.action) return;
    if (!comboSteps.get(action).next || (!this.cast?.hit && !this.cast?.inFlight)) this.reset();
  }

  request() {
    if(!this.cast?.hit || !comboSteps.get(this.action)?.next || !(this.windowMs>0) || this.requested)return false;
    this.requested=true;
    return true;
  }

  advance(elapsed) {
    if(this.windowMs!==null){
      this.windowMs=Math.max(0,this.windowMs-elapsed);
      if(!this.windowMs&&!this.requested){this.reset();return;}
    }
    if(this.followMs===null)return;
    this.followMs=Math.max(0,this.followMs-elapsed);
    if(this.followMs>0||!this.requested)return;
    this.followMs=null;
    return {action:comboSteps.get(this.action).next,continuation:this.chain,direction:this.heading};
  }

}

const quickAirAttack = {
  clips: new WeakMap(),
  clip(actions) {
    if (!this.clips.has(actions)) {
      const source = actions[ACTION.AIR_ATTACK] ?? actions[ACTION.ATTACK];
      this.clips.set(actions, { ...source, frames: source.frames.map((frame, pose) => ({ ...frame, ms: airOpenerFrames[pose] })) });
    }
    return this.clips.get(actions);
  },
};

class ComboVariant {
  constructor(style, { poses, spread, reach, lift = null, durations = null }) {
    this.style = style;
    this.poses = poses;
    this.spread = spread;
    this.reach = reach;
    this.lift = lift;
    this.durations = durations;
    this.clips = new WeakMap();
  }

  clip(actions, direction, role, baseMotion, motion) {
    const base = actions[baseMotion] ?? (baseMotion === ACTION.AIR_ATTACK ? actions[ACTION.ATTACK] : undefined);
    if (!base) return undefined;
    if (!this.clips.has(actions)) this.clips.set(actions, new Map());
    const clips = this.clips.get(actions);
    if (!clips.has(motion)) {
      const source = actions[ACTION.ULTIMATE];
      const authored = base.frames.flatMap(frame => frame.boxes.hitbox ? [frame.boxes.hitbox] : []);
      const peak = authored.reduce((largest, box) => !largest || box.width * box.height > largest.width * largest.height ? box : largest, null);
      const box = baseMotion === ACTION.AIR_ATTACK ? peak : this.hitbox(peak, direction);
      let durations = comboFollowFrames;
      if (this.durations) durations = this.durations;
      else if (motion === ACTION.LAUNCH) durations = [94, 77, 97, 116];
      else if (baseMotion === ACTION.ATTACK) {
        const average = base.frames.reduce((sum, frame) => sum + frame.ms, 0) / this.poses.length;
        durations = this.poses.map((_, pose) => (base.frames.length === this.poses.length
          ? base.frames[pose].ms : average) / combatPacing.comboFollowSpeed);
      }
      const frames = this.poses.map((spritePose, pose) => ({
        spritePose, ms: durations[pose], fx: pose > 0,
        boxes: { ...source.frames[spritePose].boxes, hitbox: pose === 1 || pose === 2 ? box : null },
      }));
      clips.set(motion, { sheet: source.sheet, frames, comboFx: { style: this.style, role } });
    }
    return clips.get(motion);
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
  poses: [1, 3, 5, 6],
  spread: .78, reach: 1.42,
});
const liftAttack = new ComboVariant("lift", {
  poses: [2, 4, 6, 7],
  spread: 1.05, reach: 1.33,
  lift: { duration: 365, peak: 22 },
});

const comboColors = {
  assassin: ["#a44370", "#ffd3e3"], guardian: ["#578ac0", "#e2f6ff"], summoner: ["#42c5ae", "#d6fff1"],
  archer: ["#709450", "#f1e3a3"],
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
    if (style === "rising") {
      ctx.moveTo(16, 58 - pose * 2);
      ctx.quadraticCurveTo(54, 48 - pose * 4, 35, 10 - pose * 2);
    } else if (style === "vertical") {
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
    if (style === "rising") {
      ctx.fillRect(30 + pose, 19 - pose * 3, 3, 5);
      ctx.fillRect(43 - pose, 31 - pose * 5, 2, 4);
    } else {
      ctx.fillRect(12 + pose * 4, 45 - pose * 3, 4, 3);
      ctx.fillRect(43 - pose * 2, 17 - pose * 2, 3, 4);
    }
    ctx.restore();
  }
  return atlas;
}

const risingSlashTimeScale = 1.5;

const risingSlashVariant = new ComboVariant("rising", {
  poses: [2, 4, 5, 7], spread: 1.05, reach: 1.33,
  durations: [60, 100, 140, 120].map(ms => ms * risingSlashTimeScale),
  lift: { duration: 365, peak: 22 },
});
