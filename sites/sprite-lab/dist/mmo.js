const guardianWarnings = Object.freeze({
  [ACTION.ENEMY_SWEEP]: "부채꼴 휩쓸기 · 수호자의 옆이나 뒤로 이동하세요",
  [ACTION.ENEMY_RING]: "고리 파동 · 고리 안쪽이나 바깥쪽으로 피하세요",
  [ACTION.ENEMY_FAULTS]: "연속 균열 · 표시된 선 사이로 피하세요",
});

class OnlineBattle {
  constructor(character) {
    const query = new URLSearchParams(location.search);
    const requested = query.get("room") || "training";
    this.room = /^[A-Za-z0-9_-]{1,24}$/.test(requested) ? requested : "training";
    this.fromLobby = query.get("join") === "1";
    this.roomTitle = this.room === "training" ? "훈련장" : this.room;
    this.status = document.querySelector("#online-status");
    this.hud = document.querySelector("#battle-hud");
    this.manaHud = document.querySelector(".battle-mana");
    this.surgeGauge = document.querySelector("#online-xp-gauge");
    this.transformAnnouncement = document.querySelector("#online-transform-status");
    this.transformButton = document.querySelector("#online-transform");
    this.transformCooldown = this.transformButton.querySelector(".skill-cooldown");
    this.roomScore = document.querySelector("#online-room-score");
    this.respawnHud = document.querySelector("#online-respawns");
    this.scenarioEnd = document.querySelector("#scenario-end");
    this.scenarioEndMessage = this.scenarioEnd.querySelector("p");
    this.scoreFormat = new Intl.NumberFormat("ko");
    this.entry = document.querySelector("#online-entry");
    this.join = document.querySelector("#online-join");
    this.nameLabel = document.querySelector("#online-name");
    this.nameLabel.textContent = character.name;
    this.joinStatus = document.querySelector("#online-join-status");
    this.joinButton = this.join.querySelector("button");
    this.chat = document.querySelector("#online-chat");
    this.message = document.querySelector("#online-message");
    this.announcement = document.querySelector("#online-chat-message");
    this.dashButton = document.querySelector("#online-dash");
    this.rollButton = document.querySelector("#online-roll");
    this.rollCooldown = this.rollButton.querySelector(".skill-cooldown");
    this.sendButton = this.chat.querySelector("button");
    this.companionButton=document.querySelector("#scenario-companion-call");
    this.companionPanel=document.querySelector("#scenario-companion");
    this.companionStatus=document.querySelector("#scenario-companion-status");
    this.peers = [];
    this.actors = new Map();
    this.snapshots = [];
    this.pending = [];
    this.sequence = 0;
    this.delay = 25;
    this.clock = new OnlineClock();
    this.prediction = new OnlinePrediction();
    this.chatTokens = new Map();
    this.desiredRole = Object.hasOwn(kit.classes, location.hash.slice(1)) ? location.hash.slice(1) : character.role;
  }

  start() {
    this.status.hidden = this.dashButton.hidden = this.rollButton.hidden = false;
    for (const selector of [".battle-formula", ".play-collision", "#play-palette", "#play-pause", "#battle-growth"]) {
      document.querySelector(selector).hidden = true;
    }
    document.querySelector("#battle-restart").textContent = "부활";
    this.dashButton.addEventListener("click", () => {
      this.input("dash");
      canvas.focus({ preventScroll: true });
    });
    this.rollButton.addEventListener("click", () => {
      this.input(ACTION.ROLL);
      canvas.focus({ preventScroll: true });
    });
    this.transformButton.addEventListener("click", () => {
      this.input(ACTION.TRANSFORM);
      canvas.focus({ preventScroll: true });
    });
    this.companionButton.addEventListener("click",()=>{
      if(this.companionButton.disabled)return;
      const npc=Object.values(this.snapshots.at(-1)?.world.players??{}).find(a=>a.npc);
      this.send({type:"companion",summon:!npc?.hp});
      canvas.focus({preventScroll:true});
    });
    this.message.addEventListener("focus", clearInputs);
    this.chat.addEventListener("submit", event => {
      event.preventDefault();
      const text = this.message.value.trim();
      if (!text || !this.send({ type: "chat", text })) return;
      this.message.value = "";
      canvas.focus({ preventScroll: true });
    });
    this.join.addEventListener("submit", event => {
      event.preventDefault();
      if (this.joinButton.disabled) return;
      this.joinStatus.textContent = "접속 중…";
      this.joinButton.disabled = true;
      this.connect();
    });
    this.showEntry();
    if (this.fromLobby) this.join.requestSubmit();
    window.setInterval(() => {
      if (this.heading()) this.input();
    }, 250);
    requestAnimationFrame(this.frame);
  }

  showEntry(message = "") {
    this.entered = false;
    this.entry.hidden = false;
    this.scenarioEnd.hidden = true;
    this.chat.hidden = this.hud.hidden = true;
    this.status.textContent = this.roomTitle;
    this.potionHint = null;
    this.setPotionSlots(false);
    showPotionFeedback("");
    this.joinStatus.textContent = message;
    this.joinButton.disabled = false;
    this.setControls(null);
    this.joinButton.focus({ preventScroll: true });
  }

  connect() {
    this.status.textContent = this.fromLobby && !this.id ? "방에 연결 중…" : this.roomTitle + " · 연결 중";
    const url = new URL("/ws", location.href);
    url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    url.searchParams.set("room", this.room);
    url.searchParams.set("layout", canvas.dataset.layoutVersion ?? "10");
    if (this.fromLobby) url.searchParams.set("listed", "1");
    const socket = new WebSocket(url);
    this.socket = socket;
    let entryError = "";
    socket.addEventListener("open", () => {
      socket.send(JSON.stringify({ type: "join" }));
    });
    socket.addEventListener("message", event => {
      const message = JSON.parse(event.data);
      if (message.type === "welcome") {
        this.roomTitle = message.roomTitle ?? this.roomTitle;
        this.mode = message.mode;
        const scenario = this.mode === "scenario";
        const pvp = this.mode === "pvp";
        this.transformButton.hidden = !scenario;
        stormPickupStatus.hidden = pvp;
        this.setPotionSlots(scenario);
        if (message.arena) installArena(message.arena, this.mode);
        this.prediction.hazards=message.arena?.hazards??[];
        if (scenario) {
          loadScenarioMonsters(message.arena?.theme);
          loadScenarioScenery();
        } else if (!pvp) {
          loadMonsterSprite(survivalBoss);
        }
        this.id = message.id;
        this.sequence = 0;
        this.pending.length = 0;
        this.sentRole = undefined;
        this.prediction.manaCosts = message.manaCosts;
        this.prediction.walkSpeeds = Object.fromEntries(message.walkSpeeds);
        this.prediction.surgeMultiplier = message.surgeMultiplier ?? 1;
        spriteAccount.trackExpiry(message, message.connection);
        this.nameLabel.textContent = message.name;
        this.entered = true;
        const wasEntering = !this.entry.hidden;
        this.entry.hidden = true;
        this.chat.hidden = this.hud.hidden = false;
        if (wasEntering) canvas.focus({ preventScroll: true });
      } else if (message.type === "snapshot") {
        this.receive(message.world, performance.now());
      } else if (message.type === "full") {
        entryError = "방이 가득 찼습니다. 잠시 뒤 다시 입장해 주세요.";
      } else if (message.type === "already_joined") {
        entryError = "이 계정이 이미 이 방에 접속해 있습니다. 다른 연결을 닫은 뒤 다시 입장해 주세요.";
      } else if (message.type === "room_closed") {
        entryError = "방이 닫혔습니다. 방 목록에서 다시 열 수 있습니다.";
      } else if (message.type === "entry_unavailable") {
        entryError = "입장 기록을 저장하지 못했습니다. 잠시 뒤 다시 입장해 주세요.";
      } else if (message.type === "update_required") {
        entryError = "입장하려면 게임을 새로고침해 주세요.";
      }
    });
    socket.addEventListener("close", async () => {
      this.id = undefined;
      this.snapshots.length = 0;
      this.pending.length = 0;
      this.rendered = undefined;
      this.clock = new OnlineClock();
      this.prediction = new OnlinePrediction();
      this.lastDraw = undefined;
      this.chatTokens.clear();
      this.actors.clear();
      this.peers = [];
      enemies = [];
      projectiles = [];
      player.role = null;
      clearInputs();
      this.setControls(null);
      spriteAccount.trackExpiry(null);
      try {
        const account = await spriteAccount.requireSession();
        if (!account) return;
        spriteAccount.trackExpiry(account);
      } catch {
        // A lost connection can also interrupt the account check.
      }
      if (entryError || !this.entered) {
        this.showEntry(entryError || "연결하지 못했습니다. 다시 입장해 주세요.");
      } else {
        this.status.textContent = this.roomTitle + " · 연결 끊김, 다시 접속 중";
        window.setTimeout(() => this.connect(), 1500);
      }
    });
  }

  send(message) {
    if (!this.id || this.socket?.readyState !== WebSocket.OPEN || this.socket.bufferedAmount > 8192) return false;
    this.socket.send(JSON.stringify(message));
    return true;
  }

  heading() {
    const movement = getInput();
    return movement.x || movement.y ? movement.direction : null;
  }

  setPotionSlots(enabled) {
    potionBar.hidden = !enabled;
    playKeyboard.setPotionSlots(enabled);
    recoveryPickupStatus.title = enabled ? "물약을 주우면 가방에 보관됩니다."
      : "HP 또는 MP가 부족하면 물약을 줍는 즉시 사용합니다.";
  }

  useItem(slot) {
    if (potionBar.hidden) return;
    const local = this.snapshots.at(-1)?.local.view;
    const kind = potionSlotKinds[slot - 1];
    if (!kind || !local?.hp || ["complete","retry"].includes(this.scenario?.phase)) return;
    const potion = potionKinds[kind];
    const full = kind === "health" ? local.hp === local.maxHp : local.mana?.percent === 100;
    const message = !local.inventory?.[kind] ? potion.name + "이 없습니다"
      : full ? potion.resource + "가 가득 찼습니다" : "";
    if (message) {
      this.potionHint = { message, until: performance.now() + 1500 };
      showPotionFeedback(message);
      return;
    }
    this.potionHint = null;
    this.send({ type: "use_item", seq: ++this.sequence, slot });
  }

  input(action = null) {
    const local = this.snapshots.at(-1)?.world.players[this.id];
    if (!local || ["complete","retry"].includes(this.scenario?.phase) || (action && !local.hp)) return;
    if (action === ACTION.TRANSFORM && !this.canTransform(local)) return;
    if (!this.prediction.canPay(local, action)) {
      this.missingMana = action;
      attackFeedback.textContent = "MP가 부족합니다. 필요한 MP " + this.prediction.manaCost(action);
      return;
    }
    const direction = this.heading();
    if (!this.send({ type: "input", seq: ++this.sequence, direction, action })) return;
    this.pending.push({ seq: this.sequence, direction, action, sentAt: performance.now() });
    if (this.pending.length > 100) this.pending.shift();
  }

  pressDirection(held) {
    const now = performance.now();
    const heading = this.heading();
    const dash = !held && heading && this.lastTap?.direction === heading && now - this.lastTap.time <= kit.dash.tapWindowMs;
    this.lastTap = held || dash || !heading ? null : { direction: heading, time: now };
    this.input(dash ? "dash" : null);
  }

  releaseInputs() {
    this.lastTap = null;
    this.input();
  }

  handleKey(event, binding) {
    if ((event.isComposing && binding !== ACTION.TRANSFORM) || event.altKey || event.ctrlKey || event.metaKey) return false;
    if (event.target === this.message && event.key === "Escape") {
      event.preventDefault();
      canvas.focus({ preventScroll: true });
      return true;
    }
    if (event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable]")) return false;
    const activatesControl = ["Enter", " "].includes(event.key) && event.target.closest?.("button, a, summary");
    if (binding === "chat" && !this.message.disabled && !activatesControl) {
      event.preventDefault();
      if (!event.repeat) this.message.focus();
      return true;
    }
    if (binding === ACTION.ROLL && this.id) {
      event.preventDefault();
      if (!event.repeat) this.input(ACTION.ROLL);
      return true;
    }
    if (binding === ACTION.TRANSFORM && this.id && !activatesControl) {
      event.preventDefault();
      if (!event.repeat) this.input(binding);
      return true;
    }
    return false;
  }

  attack(button) {
    if ([ACTION.ATTACK, ACTION.LAUNCH, ACTION.ULTIMATE].includes(button)) this.input(button);
    if (player.role && [ACTION.SUPER, characterCombat[player.role].superMove].includes(button)) this.input(ACTION.SUPER);
  }

  pickRole(role) {
    this.desiredRole = role;
    this.sentRole = undefined;
    this.requestRole(this.snapshots.at(-1)?.world.players[this.id]);
  }

  requestRole(local) {
    if (!local?.hp || local.role === this.desiredRole || !onlineFree(local)) return;
    if (this.sentRole && performance.now() - this.sentRole < 400) return;
    if (this.send({ type: "role", role: this.desiredRole })) this.sentRole = performance.now();
  }

  receive(world, arrival) {
    const local = world.players[this.id];
    const previous = this.snapshots.at(-1);
    if (!local || world.tick < (previous?.world.tick ?? -1)) return;
    if (local.surge?.until === previous?.local.view.surge?.until) this.prediction.observeMovement(local);
    const shotsById = new Map(world.shots.map(shot => [shot.id, shot]));
    const paused = onlineBattlePaused(world);
    const snapshot = { world, arrival, shotsById, paused, local: { tick: world.tick, view: local } };
    if (previous && paused !== previous.paused) {
      this.clock = new OnlineClock();
      this.snapshots.length = 0;
      this.clock.observe(world.tick, arrival);
    } else if (world.tick === previous?.world.tick) {
      this.snapshots.pop();
    } else {
      this.clock.observe(world.tick, arrival);
    }
    this.snapshots.push(snapshot);
    if (this.snapshots.length > 32) this.snapshots.shift();

    if (local.ack > (previous?.local.view.ack ?? 0)) {
      const acknowledged = this.pending.findLast(input => input.seq <= local.ack);
      if (acknowledged) {
        const halfTrip = clampOnline((arrival - acknowledged.sentAt - onlineTickMs) / 2, 0, 160);
        this.delay += (halfTrip - this.delay) * (halfTrip > this.delay ? .12 : .25);
      }
    }
    while (this.pending[0]?.sentAt < arrival - 2200 && this.pending[0].seq <= local.ack) this.pending.shift();
  }

  syncWorld(world, previous, paused) {
    const oldMission=this.scenario?.mission;
    this.scenario = world.scenario;
    const mission=this.scenario?.mission;
    if(mission&&oldMission&&mission.cart.attackSerial!==oldMission.cart.attackSerial)combatAudio.play(COMBAT_SOUND.SKILL);
    if(mission && oldMission && (mission.exposedTicks>oldMission.exposedTicks
      || mission.seals.some((s,i)=>s.progress===240&&oldMission.seals[i].progress<240))) combatAudio.play(COMBAT_SOUND.TEAM);
    const objectiveHud=document.querySelector("#scenario-objective");
    objectiveHud.hidden=!mission;
    if(mission) {
      const label=fortressSummary(this.scenario,world.roomTick??world.tick);
      if(objectiveHud.textContent!==label)objectiveHud.textContent=label;
    }
    if (this.scenario) setOpenGates(this.scenario.stage);
    this.basicReachScale = world.basicReachScale ?? 1;
    this.playerAttackRangeScale = world.playerAttackRangeScale ?? 1;
    this.prediction.playerAttackRangeScale = this.playerAttackRangeScale;
    const local = world.players[this.id];
    const terrainHud=document.querySelector("#terrain-status");
    terrainHud.hidden=!local.terrainEffect;
    const terrainLabel=local.terrainEffect==="damage"?"위험 지대 · 초당 HP -2 · 밖으로 이동하거나 점프로 피하세요":local.terrainEffect==="slow"?"감속 지대 · 이동 속도 -35% · 벗어나면 회복됩니다":"";
    if(terrainHud.textContent!==terrainLabel)terrainHud.textContent=terrainLabel;
    player.pathHint = local.pathHint;
    for (const [index, target] of (world.targets ?? []).entries()) targets[index].flash = target.flash;
    let rebuild = local.role !== player.role;
    if (rebuild) player.palette = spritePalettes.player(local.role);
    const hydrate = (views, peer) => Object.values(views).filter(view => view.id !== this.id).map(view => {
      let actor = this.actors.get(view.id);
      if (!actor) {
        actor = createActor(view.role, view, view.maxHp);
        actor.onlinePeer = peer;
        actor.palette = spritePalettes.enemy(view.id, 0, player.palette);
        this.actors.set(view.id, actor);
        rebuild = true;
      }
      return actor;
    });
    this.peers = hydrate(world.players, true);
    enemies = hydrate(world.enemies, false);
    for (const id of this.actors.keys()) {
      if (!world.players[id] && !world.enemies[id]) {
        this.actors.delete(id);
        this.chatTokens.delete(id);
        rebuild = true;
      }
    }
    const party = Object.values(world.players);
    const companion=scenarioCompanionState(world.scenario,party,local,world.roomTick??world.tick,world.companionReadyAt??0,world.companionRescue);
    this.companionPanel.hidden=!companion.visible;
    this.companionButton.disabled=companion.disabled;
    if(this.companionButton.textContent!==companion.label)this.companionButton.textContent=companion.label;
    if(this.companionStatus.textContent!==companion.hint)this.companionStatus.textContent=companion.hint;
    this.companionRescue=world.companionRescue;
    this.applyState(player, local, previous?.players[this.id]);
    for (const view of [...party.filter(view => view.id !== this.id), ...Object.values(world.enemies)]) {
      const actor = this.actors.get(view.id);
      if (actor.role !== view.role) rebuild = true;
      this.applyState(actor, view, previous?.players[view.id] ?? previous?.enemies[view.id]);
    }
    if (rebuild) renderHealthPanel();
    else for (const actor of healthViews.keys()) renderHP(actor);

    for (const view of party) {
      if (!view.bubble || this.chatTokens.get(view.id) === view.bubble.until) continue;
      this.chatTokens.set(view.id, view.bubble.until);
      this.announcement.textContent = (view.name ?? "P" + view.id) + " · " + view.bubble.text;
    }
    const live = Object.values(world.enemies).filter(enemy => enemy.hp);
    const status = this.roomTitle + " · 접속 " + party.filter(a=>!a.npc).length + " / 8" + (party.some(a=>a.npc)?" · 아군 NPC 1명":"");
    if (this.status.textContent !== status) this.status.textContent = status;
    if (this.mode === "pvp") {
      this.scenarioEnd.hidden = true;
      waveStatus.textContent = "PvP 개인전";
      const opponents = party.filter(peer => peer.id !== this.id);
      enemyCount.textContent = opponents.length ? "상대 " + opponents.filter(peer => peer.hp).length + "명"
        : "상대 입장 대기 중";
      nextReinforcement.textContent = "";
    } else if (this.scenario) {
      const { stage, phase, total, name, title } = this.scenario;
      const guardian = live.find(enemy => scenarioMonsters[enemy.encounter]?.boss);
      const enraged = guardian && guardian.hp * 2 <= guardian.maxHp;
      let warning = guardianWarnings[guardian?.motion];
      if (guardian && guardian.motion === ACTION.ENEMY_SEAL) {
        const marked = guardian.threat?.target === this.id;
        const key = playKeyboard.label(ACTION.ROLL);
        warning = marked && guardian.pose === 3 ? "봉인 충격파 · 지금 " + key + "로 구르세요"
          : marked && guardian.pose < 3 ? "봉인 표식 · 표식이 빛나면 " + key + "로 구르세요" : "봉인 충격파";
      }
      waveStatus.textContent = (stage + 1) + " / " + total + " · " + name;
      enemyCount.textContent = phase === "fight" ? "남은 몬스터 " + live.length + "마리" + (enraged ? " · 수호자 격노" : "") : "";
      nextReinforcement.textContent = phase === "complete" ? "원정 완료"
        : phase === "fight" ? (warning ?? (guardian
          ? scenarioMonsters[guardian.encounter].name + " 격파" : "몬스터를 정리하면 다음 길이 열립니다"))
        : "금빛 표식을 따라 이동하세요";
      if(this.scenario.mission && (stage < 2 || phase !== "fight"))nextReinforcement.textContent = phase === "complete" ? "원정 완료" : "동료 구조: 곁에서 3초간 멈추기";
      this.scenarioEnd.hidden = phase !== "complete";
      if (phase === "complete") {
        const message = (title ?? "잠든 유적") + " 클리어";
        if (this.scenarioEndMessage.textContent !== message) this.scenarioEndMessage.textContent = message;
      }
    } else {
      this.scenarioEnd.hidden = true;
      waveStatus.textContent = "증원 " + world.wave + "회";
      const encounters = [live.some(enemy => enemy.encounter === "elite") && "정예",
        live.some(enemy => enemy.encounter === "boss") && "보스 " + survivalBoss.name].filter(Boolean);
      enemyCount.textContent = ["적 " + live.length + "명", ...encounters].join(" · ");
      const wave = world.wave + 1;
      const next = [wave % 3 === 0 && "정예", wave % 5 === 0 && "보스"].filter(Boolean);
      const untilWave = world.nextWaveAt ?? world.tick + 300 - world.tick % 300;
      nextReinforcement.textContent = ["다음 증원 " + Math.ceil(Math.max(0, untilWave - world.tick) / 30) + "초", ...next].join(" · ");
    }
    if (this.mode !== "pvp") this.renderItemStatus(world, local);
    this.renderScore(world, local);
    this.setControls(local, world.tick, world.roomTick, paused);
    this.requestRole(local);
  }

  canTransform(local) {
    return Boolean(this.mode === "scenario" && local?.hp && local.surge && !local.surge.until && local.surge.xp >= this.surgeGauge.max);
  }

  renderScore(world, local) {
    if (this.mode === "pvp") {
      const { knockouts = 0, defeats = 0 } = local.pvpScore ?? {};
      this.resultScore = "격파 " + knockouts + " · 패배 " + defeats;
      if (this.roomScore.textContent !== this.resultScore) this.roomScore.textContent = this.resultScore;
      this.roomScore.hidden = false;
      return;
    }
    const scoring = world.scoring;
    if (scoring) {
      const points = this.scoreFormat.format(scoring.score) + "점";
      this.resultScore = points + " · 최고 연쇄 " + scoring.longestChain + "마리";
      const live = (this.scenario ? "원정 점수 " : "방 점수 ") + points + (scoring.chain > 1 ? " · " + scoring.chain + "연쇄" : "");
      if (this.roomScore.textContent !== live) this.roomScore.textContent = live;
      this.roomScore.hidden = false;
    }
  }

  updateTransformControls(local, tick) {
    const surge = this.mode === "scenario" ? local?.surge : null;
    this.transformButton.hidden = this.mode !== "scenario";
    this.transformAnnouncement.hidden = this.mode !== "scenario";
    const remaining = Math.max(0, (surge?.until ?? 0) - tick);
    const active = remaining > 0;
    const ready = this.canTransform(local);
    this.transformButton.disabled = !ready;
    this.transformButton.toggleAttribute("data-ready", ready);
    this.transformButton.toggleAttribute("data-active", active);
    this.transformCooldown.hidden = !active;
    const timeLabel = active ? "무적 " + (Math.ceil(remaining / 3) / 10).toFixed(1) + "초" : "";
    if (this.transformCooldown.textContent !== timeLabel) this.transformCooldown.textContent = timeLabel;
    this.surgeGauge.hidden = !surge;
    const value = active ? this.surgeGauge.max : surge?.xp ?? 0;
    if (this.surgeGauge.value !== value) this.surgeGauge.value = value;
    const announcement = active ? "변신 발동" : ready ? "변신 준비 완료" : "";
    if (this.transformAnnouncement.textContent !== announcement) this.transformAnnouncement.textContent = announcement;
  }

  renderItemStatus(world, local) {
    const items = world.powerPickups;
    if (!items) return;
    const count = items.storms.length;
    const untilStorm = world.nextStormAt ?? world.tick + 1800 - world.tick % 1800;
    const next = Math.ceil(Math.max(0, untilStorm - world.tick) / 30);
    const storm = (count ? "폭풍 결정 " + count + "개 · " : "") + "다음 번개 " + next + "초";
    stormPickupStatus.toggleAttribute("data-available", count > 0);
    if (stormPickupStatus.textContent !== storm) stormPickupStatus.textContent = storm;
    const buff = Math.ceil(Math.max(0, local.growthUntil - world.tick) / 30);
    const cooldown = Math.ceil(Math.max(0, local.growthCooldownUntil - world.tick) / 30);
    const growth = [buff && "3방향 공격 " + buff + "초", items.growth.length && "성장 결정 " + items.growth.length + "개",
      cooldown && "결정 쿨타임 " + cooldown + "초"].filter(Boolean).join(" · ");
    attackGrowthStatus.hidden = !growth;
    if (attackGrowthStatus.textContent !== growth) attackGrowthStatus.textContent = growth;
    const potions = items.potions ?? items.recovery ?? [];
    renderRecoveryPickupStatus(potions.length + Number(Boolean(world.pickup)));
    const receipt = local.lastPickup;
    const used = local.lastItemUse;
    const labels = { health: "회복 물약 획득", mana: "마나 물약 획득", heal: "회복약 획득", recovery: "회복약 획득",
      growth: "성장 결정 획득 · 3방향 공격", storm: "폭풍 결정 획득 · 전체 번개" };
    const itemMessage = this.potionHint?.until > performance.now() ? this.potionHint.message
      : used && world.tick - used.tick < 60 && used.tick >= (receipt?.tick ?? 0)
        ? potionKinds[used.kind].name + (potionBar.hidden ? " 자동 사용" : " 사용")
        : receipt && world.tick - receipt.tick < 60 ? labels[receipt.kind] : "";
    showPotionFeedback(itemMessage ?? "");
  }

  applyState(actor, view, previous) {
    actor.id = view.id;
    actor.npc=Boolean(view.npc);
    actor.terrainEffect=view.terrainEffect??null;
    actor.blessingPercent=view.blessingPercent??0;
    if(actor.blessingPercent>(previous?.blessingPercent??0)){
      actor.blessingUntil=performance.now()+1200;
      if(actor===player)damageNumbers.push({amount:"봉인의 축복 · 공격력 +"+actor.blessingPercent+"%",x:view.x,y:view.y-view.elevation-44,remaining:510,color:"#ffe4a0"});
    }
    actor.role = view.role;
    actor.hp = view.hp;
    actor.maxHP = view.maxHp;
    actor.flash = view.flash;
    actor.monster = view.encounter === "boss" ? survivalBoss : scenarioMonsters[view.encounter] ?? null;
    if(this.scenario?.id==="fortress"&&view.encounter==="ruinguardian")actor.monster={...actor.monster,name:"성채 지휘관"};
    if(this.scenario?.mission&&previous?.hp===0&&view.hp>0)combatAudio.play(COMBAT_SOUND.TEAM);
    actor.encounter = actor.monster ?? (view.encounter === "elite" ? ENCOUNTER.ELITE : null);
    actor.knockbackImmune = Boolean(view.knockbackImmune);
    if (actor === player && previous && previous.hitEvent !== view.hitEvent) {
      combatAudio.play(view.hitCritical ? COMBAT_SOUND.CRITICAL : COMBAT_SOUND.HIT);
    }
    const heal = view.sanctuaryHeal;
    if (heal && previous && previous.sanctuaryHeal?.tick !== heal.tick) {
      damageNumbers.push({ amount: "회복", x: view.x, y: view.y - view.elevation - 34,
        remaining: 510, color: "#aff9b2" });
    }
    const notice = view.combatNotice;
    const sameNotice = previous?.combatNotice?.tick === notice?.tick && previous?.combatNotice?.effect === notice?.effect;
    const effect = previous && notice && !sameNotice ? notice.effect : null;
    if (effect === "evade") {
      damageNumbers.push({ amount: "회피", x: view.x, y: view.y - view.elevation - 34,
        remaining: 460, color: "#9fe8ff" });
    }
    const playerHit = view.mana && previous && view.flash > previous.flash;
    const critical = effect === "critical";
    if (previous?.hp > view.hp || playerHit || critical) {
      actor.impact = { x: view.x, y: view.y - view.elevation - 20, critical };
      damageNumbers.push({
        amount: view.mana ? "피격" : previous.hp - view.hp, x: view.x, y: view.y - view.elevation - 34,
        remaining: critical ? criticalNumberLifetime : 450, critical, color: view.mana ? "#ffadad" : "#ffebaf",
      });
      if (actor === player) combatAudio.play(critical ? COMBAT_SOUND.CRITICAL : COMBAT_SOUND.HIT);
    }
    if (previous && view.teamHit && previous.teamHit?.tick !== view.teamHit.tick) {
      teamHitFeedback(actor,view);
    }
  }

  setControls(local, tick = 0, roomTick = tick, paused = false) {
    const alive = Boolean(local?.hp) && !["complete","retry"].includes(this.scenario?.phase);
    if (!potionBar.hidden) renderPotionBar(local?.inventory, alive);
    this.updateTransformControls(local, tick);
    this.manaHud.hidden = !local?.mana;
    if (local?.mana) renderMP(local.mana.percent, 100, true);
    if (this.missingMana && (!alive || this.prediction.canPay(local, this.missingMana))) {
      this.missingMana = null;
      attackFeedback.textContent = "";
    }
    this.message.disabled = this.sendButton.disabled = !local;
    for (const button of [...directionButtons, jumpButton, this.dashButton]) button.disabled = !alive;
    const rolling = local?.rollMs ?? 0;
    this.rollButton.disabled = !alive || rolling > 0;
    this.rollButton.toggleAttribute("data-active", local?.motion === ACTION.ROLL);
    this.rollCooldown.hidden = rolling === 0;
    const rollLabel = (Math.ceil(rolling / 100) / 10).toFixed(1) + "초";
    if (rolling && this.rollCooldown.textContent !== rollLabel) this.rollCooldown.textContent = rollLabel;
    for (const button of roleList.children) {
      button.disabled = local ? !alive : this.entered;
      button.setAttribute("aria-pressed", String(button.dataset.role === local?.role));
    }
    const superMove = characterCombat[local?.role]?.superMove;
    for (const button of attackButtons) {
      const action = button.dataset.action;
      const supported = action === ACTION.ATTACK || action === ACTION.LAUNCH || action === ACTION.ULTIMATE
        || action === superMove;
      const wait = action === ACTION.ULTIMATE ? local?.ultimateMs : action === ACTION.LAUNCH ? local?.launchCooldownMs
        : action === superMove ? local?.superMs ?? local?.whirlwindMs : 0;
      const skill = action === superMove ? ACTION.SUPER : action;
      const cost = this.prediction.manaCost(skill);
      const needsMana = !this.prediction.canPay(local, skill);
      button.hidden = !supported;
      button.disabled = !alive || Boolean(wait) || needsMana;
      const title = cost ? "MP " + cost + (needsMana ? " 필요" : " 소모") : "";
      if (button.title !== title) button.title = title;
      const shown = comboSteps.has(local?.motion) ? ACTION.ATTACK : local?.motion;
      button.toggleAttribute("data-active", shown === action);
      button.toggleAttribute("data-queued", action === ACTION.ATTACK && Boolean(local?.comboRequested && local?.comboNext));
      const label = button.querySelector(".skill-cooldown");
      if (label) {
        label.hidden = !wait;
        const text = wait && (Math.ceil(wait / 100) / 10).toFixed(1) + "초";
        if (text && label.textContent !== text) label.textContent = text;
      }
    }
    this.renderCombo(local);
    swordCombos.hidden = local?.role !== "swordsman";
    battleEnd.hidden = !local || alive || this.scenario?.phase === "complete";
    const remaining = local?.respawnsRemaining;
    if (this.respawnHud) {
      this.respawnHud.hidden = remaining === undefined;
      const label = remaining === undefined ? "" : "남은 부활 " + remaining + "회";
      if (this.respawnHud.textContent !== label) this.respawnHud.textContent = label;
    }
    const respawnWait = Math.max(0, (local?.respawnAt ?? roomTick) - roomTick);
    const exhausted = remaining === 0;
    const checkpointRetry=this.scenario?.phase === "retry";
    restartButton.disabled = checkpointRetry || exhausted || respawnWait > 0;
    const countdown = respawnWait ? " · " + (Math.ceil(respawnWait / 3) / 10).toFixed(1) + "초" : "";
    const respawnLabel = checkpointRetry ? "현재 구간 재시작 대기 중" : exhausted ? "부활 횟수 소진" : "부활" + countdown;
    if (restartButton.textContent !== respawnLabel) restartButton.textContent = respawnLabel;
    if (!battleEnd.hidden) {
      document.querySelector("#battle-result").textContent = battleEndMessage(this.snapshots.at(-1)?.world,local,this.resultScore,this.mode);
    }
  }

  renderCombo(local) {
    const step = comboSteps.get(local?.motion);
    const next = comboSteps.get(local?.comboNext);
    comboFeedback.hidden = !step && !next;
    if (comboFeedback.hidden) return;
    const stage = step ? (step.index + 1) + "/3 " + step.name : "다음 동작 · " + next.name;
    const attackKey=playKeyboard.label(ACTION.ATTACK);
    const timing = next || step?.next ? local?.comboRequested?" · 다음 타 입력됨":local?.comboConfirmed
      ? " · "+attackKey+"를 눌러 다음 타 · "+(Math.ceil((local.comboWindowMs??0)/100)/10).toFixed(1)+"초"
      : " · 적중 후 "+attackKey+"를 다시 눌러 연계" : "";
    const text = stage + timing;
    if (comboFeedback.textContent !== text) comboFeedback.textContent = text;
  }

  sample(first, second, tick) {
    if (!first) return second?.view;
    if (!second) return first.view;
    const span = second.tick - first.tick;
    const ratio = span > 0 ? Math.max(0, Math.min(1, (tick - first.tick) / span)) : 1;
    const { view: a } = first;
    const { view: b } = second;
    const visual = ratio < 1 ? a : b;
    const result = { ...visual };
    for (const key of ["x", "y", "elevation"]) result[key] = a[key] + (b[key] - a[key]) * ratio;
    if (a.motion === b.motion && b.motionMs >= a.motionMs) {
      result.motionMs = a.motionMs + (b.motionMs - a.motionMs) * ratio;
    } else {
      result.motionMs += Math.max(0, tick - (ratio < 1 ? first.tick : second.tick)) * onlineTickMs;
    }
    const late = Math.max(0, Math.min(remoteExtrapolationMs, (tick - second.tick) * onlineTickMs));
    if (late && (visual.hp !== 0 || visual.motion === ACTION.DOWN)) {
      if (b.impulse && [ACTION.HIT, ACTION.KNOCKBACK, ACTION.DOWN].includes(visual.motion)) {
        const steps = (1 - Math.pow(.66, late / onlineTickMs)) / (1 - .66);
        advanceOnlinePosition(result, b.impulse[0] * steps, b.impulse[1] * steps);
      } else if (visual.motion) advanceOnlinePosition(result, b.vx * late / 1000, b.vy * late / 1000);
      else {
        result.x += b.vx * late / 1000;
        result.y += b.vy * late / 1000;
      }
    }
    return result;
  }

  animateActor(actor, view, tick) {
    actor.x = view.x;
    actor.y = view.y;
    actor.elevation = view.elevation;
    actor.groundElevation = view.groundElevation ?? 0;
    actor.jumpOrigin = view.jumpOrigin ?? 0;
    actor.direction = view.direction;
    actor.motion = view.motion;
    actor.rollProgress = Math.min(1, view.motionMs / rollTravelMs);
    actor.onlineImmune = view.immune;
    actor.protectionMs = view.protectionMs ?? 0;
    actor.stealthMs = view.stealthMs ?? 0;
    actor.guardMs = view.guardMs ?? 0;
    actor.summonMs = view.summonMs ?? 0;
    actor.summonCount = view.summonCount ?? 0;
    actor.summonPulseMs = view.summonPulseMs ?? 0;
    actor.summonTarget = view.summonTarget ?? null;
    const surged = (view.surgeMs ?? ((view.surge?.until ?? 0) - tick)) > 0;
    actor.surgeScale = surged ? this.prediction.surgeMultiplier : 1;
    const clip = clipFor(actor);
    const time = combatPacing.animationTime(view.motionMs);
    actor.pose = onlineFree(view) ? timedFrame(clip, time) : this.onceFrame(clip, time);
    const behavior = characterCombat[actor.role].action(view.motion);
    if (actor.sequence?.behavior !== behavior || actor.sequence?.clip !== clip) {
      actor.sequence = { behavior, clip, center: {}, radiusScale: 1, cast: {} };
    }
    actor.sequence.cast.spread = view.castSpread;
    actor.sequence.radiusScale = actor.surgeScale;
    actor.sequence.threat = view.threat;
    actor.sequence.elapsed = time;
    const center = actor.sequence.center;
    center.x = view.castCenter?.[0] ?? actor.x;
    center.y = view.castCenter?.[1] ?? actor.y;
  }

  onceFrame(clip, elapsed) {
    for (const [index, frame] of clip.frames.entries()) {
      elapsed -= frame.ms;
      if (elapsed < 0) return index;
    }
    return clip.frames.length - 1;
  }

  frame = now => {
    requestAnimationFrame(this.frame);
    const latest = this.snapshots.at(-1);
    if (!latest) return;
    if (this.rendered !== latest) {
      this.syncWorld(latest.world, this.rendered?.world, latest.paused);
      this.rendered = latest;
    }
    const elapsed = clampOnline(now - (this.lastDraw ?? now - 16), 0, 50);
    this.lastDraw = now;
    const { world, arrival, paused } = latest;
    const stalled = now - arrival > 600;
    if (stalled !== this.stalled) {
      this.stalled = stalled;
      if (stalled) this.status.textContent = this.room + " 방 · 서버 응답 지연";
    }
    const tick = paused ? world.tick : this.clock.playTick(world.tick, now, elapsed);
    const localView = paused ? latest.local.view
      : this.prediction.frame(latest.local, this.pending, this.clock, now, elapsed, this.delay);
    this.animateActor(player, localView, world.tick);
    const previous = this.snapshots.findLast(item => item.world.tick <= tick) ?? this.snapshots[0];
    const next = this.snapshots.find(item => item.world.tick >= tick) ?? latest;
    for (const actor of [...this.peers, ...enemies]) {
      const key = actor.onlinePeer ? "players" : "enemies";
      const from = previous.world[key][actor.id];
      const to = next.world[key][actor.id];
      const sampled = this.sample(from && { view: from, tick: previous.world.tick },
        to && { view: to, tick: next.world.tick }, tick) ?? world[key][actor.id];
      const view = sampled?.role === actor.role ? sampled : world[key][actor.id];
      if (view) this.animateActor(actor, view, tick);
    }
    projectiles = world.shots.flatMap(shot => {
      const from = previous.shotsById.get(shot.id);
      const to = next.shotsById.get(shot.id);
      const view = this.sample(from && { view: from, tick: previous.world.tick },
        to && { view: to, tick: next.world.tick }, tick) ?? shot;
      const volley = shot.motion === ACTION.ENEMY_VOLLEY;
      const source = mageShot({ role: volley ? "mage" : (shot.role ?? "mage"), x: view.x, y: view.y, elevation: 0 },
        volley ? ACTION.ATTACK : shot.motion ?? ACTION.ATTACK, shot.direction);
      if (!source) return [];
      const speed = Math.hypot(shot.vx, shot.vy);
      return [{ ...source, x: view.x, y: view.y, width: shot.width ?? source.width, height: shot.height ?? source.height,
        dx: shot.vx / speed, dy: shot.vy / speed, angle: shot.angle ?? source.angle,
        volley, opacity: shot.side ? playerAttackSpread.sideOpacity : undefined }];
    });
    bursts = (world.spellBursts ?? []).map(burst => {
      const source = mageShot({ role: "mage", x: burst.x, y: burst.y, elevation: 0 }, ACTION.ULTIMATE, "east");
      return { remaining: Math.max(0, (burst.until - tick) * onlineTickMs), effect: {
        ...source.burst, blast: true, bounds: { x: burst.x - burst.radius, y: burst.y - burst.radius,
          width: 2 * burst.radius, height: 2 * burst.radius } } };
    });
    damageNumbers = damageNumbers.filter(number => (number.remaining -= elapsed) > 0);
    draw();
  };

  drawPickup() {
    const latest = this.snapshots.at(-1);
    if (!latest) return;
    const { world } = latest;
    const power = world.powerPickups;
    if (power) {
      const extrapolation = latest.paused ? 0 : Math.min(100, this.clock.age(world.tick, performance.now()));
      const age = drop => ({ ...drop, age: (world.tick - drop.born) * onlineTickMs
        + extrapolation });
      if (power.storms.length) stormPickups.draw(ctx, power.storms.map(age));
      for (const drop of power.growth) attackGrowth.draw(ctx, age(drop));
      const potions = power.potions ?? power.recovery ?? [];
      if (potions.length) recoveryPickups.draw(ctx, potions.filter(drop =>
        drop.x >= camera.x - 8 && drop.x <= camera.x + W + 8
        && drop.y >= camera.y - 5 && drop.y <= camera.y + H + 28).map(age));
    }
    const item = world.pickup;
    if (!item) return;
    recoveryPickups.draw(ctx, [{ ...item, kind: "health", age: world.tick * onlineTickMs + recoveryPickups.landingTime }]);
  }

  drawStorm() {
    const latest = this.snapshots.at(-1);
    const storm = latest?.world.powerPickups?.stormEffect;
    if (!storm) return;
    const { world, paused } = latest;
    const extrapolation = paused ? 0 : this.clock.age(world.tick, performance.now());
    const remaining = Math.min(stormPickups.stormDuration,
      (storm.until - world.tick) * onlineTickMs - extrapolation);
    if (remaining > 0) stormPickups.drawStorm(ctx, terrain.width, terrain.height, { ...storm, remaining });
  }

  drawWhirlwind(actor) {
    if (actor.pose === 0 || actor.pose === actor.sequence.clip.frames.length - 1) return;
    const active = Boolean(actor.sequence.clip.frames[actor.pose].boxes.hitbox);
    const phase = actor.pose * Math.PI * .53;
    const x = Math.round(actor.x);
    const y = Math.round(actor.y - actor.elevation) - 11;
    ctx.save();
    ctx.lineCap = "round";
    for (let arc = 0; arc < 2; arc += 1) {
      const start = phase + arc * Math.PI;
      ctx.beginPath();
      const scale = (actor.surgeScale ?? 1) * (window.attackRangeScale?.(actor) ?? 1);
      ctx.ellipse(x, y, (29 - arc * 5) * scale, (14 - arc * 2) * scale, 0, start, start + Math.PI * 1.2);
      ctx.lineWidth = 4;
      ctx.strokeStyle = active ? "#f4ac5099" : "#d8b68280";
      ctx.stroke();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = active ? "#fff1bc" : "#f8e0a6af";
      ctx.stroke();
    }
    ctx.restore();
  }

  drawLocalMarker() {
    if (!player.role || !player.hp) return;
    const x = Math.round(player.x);
    const y = Math.round(player.y) + 1;
    ctx.save();
    ctx.beginPath();
    ctx.ellipse(x, y, 12, 5, 0, 0, Math.PI);
    ctx.strokeStyle = "#202932";
    ctx.lineWidth = 3.5;
    ctx.stroke();
    ctx.strokeStyle = "#ffe08a";
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.restore();
  }

  drawOverhead() {
    const world = this.snapshots.at(-1)?.world;
    if (!world) return;
    for (const actor of this.peers) this.drawPlayerOverhead(actor, world.players[actor.id]);
    this.drawPlayerOverhead(player, world.players[this.id], world.tick);
  }

  playerHudY(actor) {
    const own = actor === player;
    return Math.max(camera.y + 13, Math.round(actor.y - actor.elevation) - (own ? 52 : 46));
  }

  drawChatBubbles() {
    const players = this.snapshots.at(-1)?.world.players;
    if (!players) return;
    for (const actor of [...this.peers, player]) {
      const own = actor === player;
      const view = players[own ? this.id : actor.id];
      if (view?.bubble && this.inOverheadView(actor)) {
        this.bubble(view.bubble.text, Math.round(actor.x), this.playerHudY(actor) - 13, view.name);
      }
    }
  }

  inOverheadView(actor) {
    return actor.x >= camera.x - 20 && actor.x <= camera.x + W + 20
      && actor.y >= camera.y - 20 && actor.y <= camera.y + H + 50;
  }

  drawPlayerOverhead(actor, view, tick = 0) {
    if (!view || !this.inOverheadView(actor)) return;
    const own = actor === player;
    const x = Math.round(actor.x);
    const y = this.playerHudY(actor);
    if (!own && !view.hp) return;
    const width = own ? 32 : 22;
    const height = own ? 5 : 4;
    const left = x - width / 2;
    const ratio = clampOnline(view.hp / view.maxHp, 0, 1);
    const health = ratio > 0 ? Math.max(1, Math.round((width - 2) * ratio)) : 0;
    const color = own ? (ratio <= .25 ? "#f88b88" : ratio <= .5 ? "#ffd387" : "#a9df91")
      : this.mode === "pvp" ? "#f88b88" : "#a7ddff";
    fill(ctx, "#202932", left, y, width, height);
    if (own) fill(ctx, "#ffe08a", left + 1, y, width - 2, 1);
    fill(ctx, color, left + 1, y + 1, health, height - 2);
    if (own && this.mode === "scenario" && view.hp && view.surge) this.drawExperience(view, tick, left, y + height + 1, width);
    const label = own ? (view.name ? "나 · " + view.name : "나") : view.name ?? "P" + view.id;
    ctx.save();
    ctx.font = "bold 9px sans-serif";
    const labelHalf = Math.min(84, ctx.measureText(label).width / 2);
    const labelX = clampOnline(x, camera.x + labelHalf + 3, camera.x + W - labelHalf - 3);
    ctx.textAlign = "center";
    ctx.textBaseline = "bottom";
    ctx.strokeStyle = "#202932";
    ctx.lineWidth = 3;
    ctx.lineJoin = "round";
    ctx.strokeText(label, labelX, y - 1, 168);
    ctx.fillStyle = own ? "#fff0bc" : "#eff6ff";
    ctx.fillText(label, labelX, y - 1, 168);
    ctx.restore();
  }

  drawExperience(view, tick, x, y, width) {
    const active = view.surge.until > tick;
    const ready = this.canTransform(view);
    const ratio = active ? 1 : clampOnline(view.surge.xp / this.surgeGauge.max, 0, 1);
    if (ready) {
      const glow = motionPreference.matches ? .65 : .55 + .25 * Math.cos(performance.now() * .005);
      fill(ctx, "rgba(255, 199, 94, " + glow + ")", x - 1, y - 1, width + 2, 6);
    }
    fill(ctx, "#2d2036", x, y, width, 4);
    const amount = ratio > 0 ? Math.max(1, Math.round((width - 2) * ratio)) : 0;
    if (amount) fill(ctx, ready || active ? "#ffd070" : "#c89af1", x + 1, y + 1, amount, 2);
  }

  bubble(text, x, y, name) {
    ctx.save();
    ctx.font = "11px sans-serif";
    const lines = [];
    let line = "";
    for (const character of text) {
      if (ctx.measureText(line + character).width > 146 && line) {
        lines.push(line);
        line = "";
      }
      line += character;
    }
    if (line) lines.push(line);
    const messageWidth = Math.max(...lines.map(part => ctx.measureText(part).width));
    const header = name ? 12 : 0;
    ctx.font = "bold 9px sans-serif";
    const nameWidth = name ? Math.min(146, ctx.measureText(name).width) : 0;
    const width = Math.ceil(Math.max(messageWidth, nameWidth)) + 12;
    const height = lines.length * 14 + 8 + header;
    const left = Math.max(camera.x + 3, Math.min(camera.x + W - width - 3, x - width / 2));
    const top = Math.max(camera.y + 2, y - height - 4);
    const tail = Math.max(left + 4, Math.min(left + width - 4, x));
    ctx.fillStyle = "#fbf5df";
    ctx.strokeStyle = "#342d30";
    ctx.beginPath();
    ctx.roundRect(left, top, width, height, 4);
    ctx.fill();
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(tail - 3, top + height - 1);
    ctx.lineTo(tail, top + height + 4);
    ctx.lineTo(tail + 3, top + height - 1);
    ctx.fill();
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    if (name) {
      ctx.fillStyle = "#725031";
      ctx.fillText(name, left + 6, top + 4, 146);
    }
    ctx.fillStyle = "#28232c";
    ctx.font = "11px sans-serif";
    lines.forEach((part, index) => ctx.fillText(part, left + 6, top + 4 + header + index * 14));
    ctx.restore();
  }
}
