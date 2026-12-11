const onlineTickMs = 1000 / 30;
const remoteExtrapolationMs = 180;
const localPredictionMs = 650;
const onlineRollSpeed = 5.2;
const onlineJumpSpeed = 2;

const clampOnline = (number, min, max) => Math.max(min, Math.min(max, number));

class OnlineClock {
  observe(tick, arrival) {
    const offset = arrival - tick * onlineTickMs;
    const elapsed = Math.max(0, arrival - (this.arrival ?? arrival));
    this.arrival = arrival;
    // Late packets increase the buffer without resetting the playback clock.
    this.offset = Math.min(offset, (this.offset ?? offset) + elapsed * .01);
    const late = offset - this.offset;
    this.jitter = Math.max(Math.min(180, late), (this.jitter ?? 0) * Math.exp(-elapsed / 3500));
  }

  age(tick, now) {
    return Math.max(0, now - this.offset - tick * onlineTickMs);
  }

  playTick(latestTick, now, elapsed) {
    const buffer = 100 + Math.min(130, (this.jitter ?? 0) * .85);
    const target = (now - this.offset - buffer) / onlineTickMs;
    const previous = this.presentation ?? target;
    const rate = clampOnline(1 + (target - previous) * .11, .68, 1.35);
    const limit = latestTick + remoteExtrapolationMs / onlineTickMs;
    const next = target - previous > 20 ? target : previous + elapsed / onlineTickMs * rate;
    this.presentation = Math.min(limit, next);
    return this.presentation;
  }
}

function onlineFree(view) {
  return view.motion === ACTION.IDLE || view.motion === ACTION.WALK;
}

function onlineRush(motion) {
  return motion === ACTION.DASH || Boolean(comboSteps.get(motion)?.dash);
}

function advanceOnlinePosition(state, dx, dy, sliced = true) {
  const slices = sliced ? Math.max(1, Math.ceil(Math.hypot(dx, dy) / 4)) : 1;
  const blocked = (cx, cy) => obstacles.some(prop =>
    obstacleElevation(prop)>(state.elevation??0)+.01 && overlaps(prop, { x: cx - 8, y: cy - 5, width: 16, height: 11 }));
  for (let step = 0; step < slices; step += 1) {
    const x = clampOnline(state.x + dx / slices, field.left + 8, field.right - 8);
    const y = clampOnline(state.y + dy / slices, field.top + 5, field.bottom - 6);
    if (!blocked(x, state.y)) state.x = x;
    if (!blocked(state.x, y)) state.y = y;
  }
}

const onlineClipTimings = new WeakMap();

function onlineMotionTiming(state) {
  const clip = clipFor(state);
  if (!onlineClipTimings.has(clip)) {
    let duration = 0;
    let activeUntil = 0;
    for (const frame of clip.frames) {
      duration += combatPacing.realTime(frame.ms);
      if (frame.boxes.hitbox) activeUntil = duration;
    }
    onlineClipTimings.set(clip, { duration, activeUntil });
  }
  return onlineClipTimings.get(clip);
}

class OnlinePrediction {
  constructor() {
    this.offsetX = 0;
    this.offsetY = 0;
    this.offsetMs = 0;
    this.observedSpeeds = new Map();
  }

  manaCost(action) {
    if (action === ACTION.ULTIMATE) return this.manaCosts?.ultimate ?? 0;
    if (action === ACTION.SUPER) return this.manaCosts?.superMove ?? 0;
    return 0;
  }

  canPay(view, action) {
    if (action === ACTION.ULTIMATE) return Boolean(view?.mana?.canUltimate);
    if (action === ACTION.SUPER) return Boolean(view?.mana?.canSuper);
    return true;
  }

  observeMovement(view) {
    const vector = vectors[view.moveIntent];
    if (view.motion !== ACTION.WALK || !vector || view.elevation || view.impulse?.some(Boolean)) return;
    const [dx, dy] = vector;
    const scale = (view.surge?.until ? this.surgeMultiplier : 1)*(view.terrainSpeedScale??1);
    const speed = (view.vx * dx + view.vy * dy) / scale;
    if (speed < 9.9 || speed > 240.1 || Math.abs(view.vx * dy - view.vy * dx) > .05) return;

    // A wall or a map edge may have shortened the last step.
    const distance = 240 * scale * onlineTickMs / 1000;
    const probe = { x: view.x, y: view.y };
    advanceOnlinePosition(probe, dx * distance, dy * distance);
    if (Math.hypot(probe.x - view.x, probe.y - view.y) >= distance - .05) {
      this.observedSpeeds.set(view.role, speed);
    }
  }

  predict(base, inputs, now, age, tick) {
    const state = {
      ...base,
      superMs: base.superMs ?? base.whirlwindMs ?? 0,
      launchCooldownMs: base.launchCooldownMs ?? 0,
      rollMs: base.rollMs ?? 0,
      speed: this.observedSpeeds.get(base.role) ?? this.walkSpeeds[base.role],
      growthMs: Math.max(0, (base.growthUntil ?? tick) - tick) * onlineTickMs,
      surgeMs: Math.max(0, (base.surge?.until ?? 0) - tick) * onlineTickMs,
      jumpMs: base.jumpMs ?? (base.motion === ACTION.JUMP ? base.motionMs : null),
      impulse: [...(base.impulse ?? [0, 0])],
    };
    if (!state.hp) return state;

    let cursor = now - age;
    const end = Math.min(now, cursor + localPredictionMs);
    let heading = Object.hasOwn(base, "moveIntent") ? base.moveIntent
      : onlineFree(base) && (base.vx || base.vy) ? base.direction : null;
    for (const input of inputs) {
      if (input.seq <= base.ack || input.sentAt > end) continue;
      const time = Math.max(cursor, input.sentAt);
      this.advance(state, heading, time - cursor);
      cursor = time;
      heading = input.direction;
      if (input.action) this.action(state, input.action, heading);
    }
    this.advance(state, heading, end - cursor);
    return state;
  }

  action(state, action, heading) {
    if (!this.canPay(state, action)) return;
    if (action === ACTION.ATTACK && (state.comboNext || comboSteps.has(state.motion))) {
      if(state.comboConfirmed&&state.comboNext&&(state.comboWindowMs??0)>0)state.comboRequested=true;
      return;
    }
    const free = onlineFree(state);
    const canEscape = free || state.motion === ACTION.HIT || state.motion === ACTION.KNOCKBACK;
    let motion;
    if (action === ACTION.ATTACK && state.motion === ACTION.DASH && state.role === "swordsman") {
      motion = ACTION.DASH_ATTACK;
      heading = state.direction;
    } else if (action === ACTION.ATTACK && (free || state.motion === ACTION.JUMP)) {
      if (state.jumpMs === null) motion = ACTION.ATTACK;
      else if (!state.airComboUsed) {
        motion = ACTION.AIR_ATTACK;
        state.airComboUsed = true;
      }
    } else if (action === ACTION.LAUNCH && free && state.launchCooldownMs <= 0) {
      motion = action;
      state.launchCooldownMs = combatPacing.launchCooldown;
    } else if (action === ACTION.ROLL && canEscape && state.jumpMs === null && state.rollMs <= 0) {
      motion = action;
      state.rollMs = 750;
      state.impulse = [0, 0];
      state.immune = true;
    } else if (state.jumpMs === null && (action === ACTION.DASH && free || action === ACTION.JUMP && canEscape)) {
      motion = action;
      if (motion === ACTION.JUMP) {
        beginTerrainJump(state);
        state.airComboUsed = false;
        state.impulse = [0, 0];
      }
    } else if (free && action === ACTION.ULTIMATE && state.ultimateMs <= 0) {
      motion = action;
      if (state.role === "saint") {
        state.protectionMs = Math.max(state.protectionMs ?? 0, 2000);
        state.ultimateMs = 6000;
        return;
      }
      if(state.role === "assassin") { state.stealthMs=3000;state.ultimateMs=8000;return; }
      if(state.role === "summoner") {
        callSpirits(state,1,6000);state.ultimateMs=6000;return;
      }
      state.ultimateMs = 2000;
    } else if (action === ACTION.SUPER && state.superMs <= 0 && canEscape) {
      motion = characterCombat[state.role].superMove;
      state.superMs = 5000;
      state.castCenter = [Math.round(state.x), Math.round(state.y)];
      if (state.role === "archer") {
        const [dx,dy] = vectors[heading ?? state.direction];
        const offset = 130 * (this.playerAttackRangeScale ?? .85) * (state.surgeMs > 0 ? this.surgeMultiplier : 1);
        state.castCenter[0] += dx * offset; state.castCenter[1] += dy * offset;
      }
      state.impulse = [0, 0];
      state.immune = true;
    }
    if (motion) {
      state.motion = motion;
      state.motionMs = 0;
      state.direction = heading ?? state.direction;
      state.comboNext = comboSteps.get(motion)?.next ?? null;
      state.comboHeading = state.direction;
      state.comboConfirmed = false;
      state.comboRequested = false;
      state.comboWindowMs = 0;
      state.comboMs = 0;
      state.castSpread = state.growthMs > 0 && !comboSteps.get(motion)?.air && motion !== characterCombat[state.role].superMove
        && characterCombat[state.role].action(motion).attack;
    }
  }

  advance(state, heading, milliseconds) {
    for (let remaining = milliseconds; remaining > .01;) {
      const surgeScale = state.surgeMs > 0 ? this.surgeMultiplier : 1;
      const step = Math.min(remaining, onlineTickMs, state.surgeMs > .01 ? state.surgeMs : Infinity);
      remaining -= step;
      state.motionMs += step;
      state.ultimateMs -= step;
      state.protectionMs = Math.max(0, (state.protectionMs ?? 0) - step);
      state.stealthMs = Math.max(0,(state.stealthMs ?? 0)-step);
      state.guardMs = Math.max(0,(state.guardMs ?? 0)-step);
      state.summonMs = Math.max(0,(state.summonMs ?? 0)-step);
      state.summonPulseMs = Math.max(0,(state.summonPulseMs ?? 0)-step);
      state.rollMs -= step;
      state.superMs -= step;
      state.launchCooldownMs -= step;
      state.growthMs -= step;
      state.surgeMs = Math.max(0, state.surgeMs - step);
      if(state.comboConfirmed){
        state.comboWindowMs=Math.max(0,(state.comboWindowMs??0)-step);
        if(!state.comboWindowMs&&!state.comboRequested){state.comboNext=null;state.comboConfirmed=false;}
      }
      if (state.comboConfirmed && state.comboNext) {
        state.comboMs = Math.max(0, state.comboMs - step);
        if (!state.comboMs && state.comboRequested) {
          state.motion = state.comboNext;
          state.motionMs = 0;
          state.direction = state.comboHeading ?? state.direction;
          const combo = comboSteps.get(state.motion);
          state.comboNext = combo.next ?? null;
          state.comboConfirmed = false;
          state.comboRequested = false;
          state.comboWindowMs = 0;
          state.castSpread = state.growthMs > 0 && !combo.air;
        }
      }
      advanceTerrainHeight(state,step,obstacles);
      if(state.jumpMs===null&&comboSteps.get(state.motion)?.air){state.comboNext=null;state.comboConfirmed=false;state.comboRequested=false;state.comboWindowMs=0;}
      if(state.jumpMs===null && state.motion===ACTION.JUMP){state.motion=ACTION.IDLE;state.motionMs=0;}
      if (!onlineFree(state) && state.motion !== ACTION.DOWN) {
        const timing = onlineMotionTiming(state);
        if (state.motionMs >= timing.duration) {
          state.motion = ACTION.IDLE;
          state.motionMs = 0;
          state.castCenter = null;
          state.castSpread = false;
          state.immune = false;
        } else if (state.motion === characterCombat[state.role].superMove) {
          state.immune = state.motionMs < timing.activeUntil;
        }
      }
      if (onlineFree(state)) {
        const motion = heading ? ACTION.WALK : ACTION.IDLE;
        if (state.motion !== motion) state.motionMs = 0;
        state.motion = motion;
      }
      if (heading && (onlineFree(state) || state.motion === ACTION.JUMP)) state.direction = heading;
      const rising = ["swordsman", "monk"].includes(state.role) && state.motion === ACTION.ULTIMATE
        && state.motionMs >= combatPacing.realTime(60 * risingSlashTimeScale)
        && state.motionMs < combatPacing.realTime(180 * risingSlashTimeScale);
      const charging = state.role === "guardian" && state.motion === ACTION.ULTIMATE && state.motionMs < 310;
      const rush = onlineRush(state.motion) || rising || charging;
      const rolling = state.motion === ACTION.ROLL && state.motionMs < rollTravelMs;
      const airborne = state.jumpMs !== null;
      const steer = onlineFree(state) || state.motion === ACTION.WHIRLWIND || airborne;
      const direction = rush || rolling ? state.direction : steer ? heading : null;
      if (direction) {
        const [dx, dy] = vectors[direction];
        const stride = airborne ? onlineJumpSpeed : 1;
        const speedMultiplier = charging ? 3.2 : rising ? 5.8 / risingSlashTimeScale : rush ? kit.dash.speedMultiplier : rolling ? onlineRollSpeed : stride;
        const distance = state.speed * speedMultiplier * surgeScale * terrainSpeedScale(state,this.hazards??[]) * step / 1000;
        advanceOnlinePosition(state, dx * distance, dy * distance, surgeScale > 1);
      }
      const impulse = state.impulse;
      if (Math.abs(impulse[0]) + Math.abs(impulse[1]) > .04) {
        const decay = Math.pow(.66, step / onlineTickMs);
        const partial = (1 - decay) / (1 - .66);
        advanceOnlinePosition(state, impulse[0] * partial, impulse[1] * partial, false);
        impulse[0] *= decay;
        impulse[1] *= decay;
      }
      settleTerrainHeight(state,obstacles);
      if(state.jumpMs===null && state.motion===ACTION.JUMP){state.motion=ACTION.IDLE;state.motionMs=0;}
    }
  }

  frame(snapshot, inputs, clock, now, elapsed, halfTrip) {
    const project = anchor => this.predict(anchor.view, inputs, now, clock.age(anchor.tick, now) + halfTrip, anchor.tick);
    const state = project(snapshot);
    if (this.anchor !== snapshot) {
      const previous = this.anchor;
      this.anchor = snapshot;
      if (previous?.view.hp && state.hp && previous.view.role === state.role) {
        // Reproject both snapshots to the same instant so only the prediction error is eased out.
        const expected = project(previous);
        this.offsetX += expected.x - state.x;
        this.offsetY += expected.y - state.y;
        this.offsetMs = expected.motion === state.motion && !onlineFree(state)
          ? clampOnline(this.offsetMs + expected.motionMs - state.motionMs, -120, 120) : 0;
        const error = Math.hypot(this.offsetX, this.offsetY);
        if (error > 34) {
          this.offsetX *= 34 / error;
          this.offsetY *= 34 / error;
        }
      } else {
        this.offsetX = this.offsetY = 0;
        this.offsetMs = 0;
      }
    }
    const decay = Math.exp(-elapsed / 95);
    this.offsetX *= decay;
    this.offsetY *= decay;
    this.offsetMs *= decay;
    advanceOnlinePosition(state, this.offsetX, this.offsetY);
    if (!onlineFree(state)) state.motionMs = Math.max(0, state.motionMs + this.offsetMs);
    return state;
  }
}
