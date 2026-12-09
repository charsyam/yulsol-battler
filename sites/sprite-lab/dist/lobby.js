const roomModeLabels = Object.freeze({ survival: "생존전", scenario: "시나리오", pvp: "PvP" });
const scenarioDescriptions = Object.freeze({
  fortress: "공성추를 호위하고 두 봉인을 해제한 뒤 성채 지휘관을 쓰러뜨리세요. 동료 구조와 구간 재도전을 지원합니다.",
  ruins: "일곱 구역을 돌파해 유적 수호자를 쓰러뜨리세요.",
  marsh: "갈대 나루에서 가라앉은 제단까지 다섯 구역을 지나 수렁 거신을 쓰러뜨리세요.",
  eclipse: "꺼진 등불길에서 황혼의 성소까지 다섯 구역을 지나 봉인을 지키는 유적 수호자에게 도전하세요.",
  glacier: "설원 초소에서 빙결 왕좌까지 다섯 구역을 지나 빙하 파수왕을 쓰러뜨리세요.",
});

class RoomLobby {
  constructor() {
    this.recent = document.querySelector("#recent-room");
    this.rooms = document.querySelector("#lobby-rooms");
    this.roomCount = document.querySelector("#room-count");
    this.bestScore = document.querySelector("#lobby-best-score");
    this.bestChain = document.querySelector("#lobby-best-chain");
    this.numberFormat = new Intl.NumberFormat("ko");
    this.listStatus = document.querySelector("#room-list-status");
    this.feedback = document.querySelector("#lobby-feedback");
    this.reloadButton = document.querySelector("#reload-rooms");
    this.form = document.querySelector("#create-room-form");
    this.scenarioButton = document.querySelector("#start-scenario");
    this.scenarioSelect = document.querySelector("#scenario-select");
    this.scenarioDescription = document.querySelector("#scenario-description");
    const query = new URLSearchParams(location.search);
    this.invited = query.get("room");
    const requested = query.get("scenario");
    if (this.scenarioSelect && Object.hasOwn(scenarioDescriptions, requested)) {
      this.scenarioSelect.value = requested;
      this.scenarioDescription.textContent = scenarioDescriptions[requested];
    }
  }

  async start() {
    const account = await spriteAccount.requireSession();
    if (!account) return;
    spriteAccount.showGameAccount(account);
    const submit = this.form.querySelector("button");
    this.form.addEventListener("submit", event => {
      event.preventDefault();
      const { title, mode } = this.form.elements;
      this.openRoom("/api/rooms", submit, { title: title.value, mode: mode.value });
    });
    if (this.scenarioSelect) {
      this.scenarioSelect.disabled = false;
      this.scenarioSelect.addEventListener("change", () => {
        this.scenarioDescription.textContent = scenarioDescriptions[this.scenarioSelect.value];
      });
    }
    this.scenarioButton.addEventListener("click", () => {
      const choice = this.scenarioSelect?.selectedOptions[0];
      const body = { title: choice?.textContent ?? "잠든 유적", mode: "scenario" };
      if (choice) body.scenario = choice.value;
      this.openRoom("/api/rooms", this.scenarioButton, body);
    });
    this.reloadButton.addEventListener("click", () => this.load());
    window.addEventListener("pageshow", event => {
      if (!event.persisted) return;
      this.entering = false;
      submit.disabled = false;
      this.scenarioButton.disabled = false;
      this.signature = undefined;
      this.load();
    });
    document.addEventListener("visibilitychange", () => { if (!document.hidden) this.load(); });
    this.reloadButton.disabled = submit.disabled = this.scenarioButton.disabled = false;
    await this.load();
    window.setInterval(() => { if (!document.hidden) this.load(); }, 3000);
  }

  gameURL(id, mode) {
    return "/play.html?" + new URLSearchParams({ online: "1", room: id, join: "1", mode });
  }

  async request(url, options) {
    let response = await fetch(url, options);
    if (response.status === 401 && await spriteAccount.requireSession()) response = await fetch(url, options);
    return response;
  }

  async load() {
    if (this.loading || this.entering) return;
    this.loading = true;
    this.reloadButton.disabled = true;
    try {
      const response = await this.request("/api/rooms", { cache: "no-store" });
      if (!response.ok) throw new Error();
      const { record, ...directory } = await response.json();
      if (this.entering) return;
      if (record) {
        this.bestScore.textContent = this.numberFormat.format(record.score);
        this.bestChain.textContent = this.numberFormat.format(record.longestChain);
      }
      const signature = JSON.stringify(directory);
      if (this.signature !== signature) {
        this.render(directory);
        this.signature = signature;
      }
      const invitationMissing = this.invited && !directory.rooms.some(room => room.id === this.invited);
      this.setStatus(this.listStatus, invitationMissing ? "초대받은 방이 닫혔습니다." : directory.rooms.length ? "" : "열린 방이 없습니다.");
    } catch {
      this.setStatus(this.listStatus, "방 목록을 불러오지 못했습니다. 다시 시도해 주세요.");
    } finally {
      this.loading = false;
      this.reloadButton.disabled = false;
    }
  }

  setStatus(node, message) {
    if (node.textContent !== message) node.textContent = message;
    node.hidden = !message;
  }

  render({ rooms, recent, maxPlayers }) {
    this.roomCount.textContent = String(rooms.length);
    const rows = rooms.map(room => {
      const row = document.createElement("li");
      if (room.id === this.invited) row.setAttribute("data-invited", "");
      row.append(this.roomCard(room, maxPlayers));
      return row;
    });
    this.rooms.replaceChildren(...rows);
    if (recent) {
      const listed = rooms.find(room => room.id === recent.id);
      this.recent.replaceChildren(this.roomCard(listed ?? recent, maxPlayers, !listed));
    } else {
      const empty = document.createElement("p");
      empty.className = "lobby-muted";
      empty.textContent = "최근에 플레이한 방이 없습니다.";
      this.recent.replaceChildren(empty);
    }
  }

  roomCard(room, maxPlayers, closed = false) {
    const row = document.createElement("div");
    row.className = "lobby-room";
    const info = document.createElement("div");
    const title = document.createElement("h3");
    const status = document.createElement("p");
    title.textContent = room.title;
    status.className = "lobby-muted";
    const mode = roomModeLabels[room.mode] ?? roomModeLabels.survival;
    status.textContent = mode + " · " + (closed ? "닫힌 방" : `${room.players} / ${maxPlayers}명`);
    info.append(title, status);
    const available = !closed && room.players < maxPlayers;
    const action = document.createElement(available ? "a" : "button");
    action.className = "lobby-action";
    if (available) {
      action.href = this.gameURL(room.id, room.mode);
      action.textContent = "입장";
    } else {
      action.type = "button";
      action.disabled = !closed;
      action.textContent = closed ? "다시 열기" : "가득 참";
      if (closed) action.addEventListener("click", () => this.openRoom("/api/rooms/reopen", action));
    }
    row.append(info, action);
    return row;
  }

  async openRoom(url, button, body) {
    if (this.entering) return;
    this.entering = true;
    button.disabled = true;
    this.setStatus(this.feedback, "");
    const messages = {
      invalid_title: "방 이름을 1~24자로 입력해 주세요.",
      room_full: "방이 가득 찼습니다.",
      room_limit: "열 수 있는 방이 가득 찼습니다. 잠시 뒤 다시 시도해 주세요.",
      room_pending: "입장 대기 중인 방이 있습니다. 방 목록에서 먼저 입장해 주세요.",
      no_recent_room: "최근에 플레이한 방이 없습니다.",
    };
    try {
      const response = await this.request(url, {
        method: "POST",
        ...(body && { headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }),
      });
      const result = await response.json();
      if (response.ok) {
        location.assign(this.gameURL(result.id, result.mode));
        return;
      }
      this.setStatus(this.feedback, messages[result.error] ?? "방을 열지 못했습니다. 다시 시도해 주세요.");
    } catch {
      this.setStatus(this.feedback, "방을 열지 못했습니다. 다시 시도해 주세요.");
    }
    this.entering = false;
    button.disabled = false;
    this.load();
  }
}

const roomLobby = new RoomLobby();
roomLobby.start().catch(() => {
  roomLobby.setStatus(roomLobby.listStatus, "온라인 방을 불러오지 못했습니다. 페이지를 새로고침해 주세요.");
});
