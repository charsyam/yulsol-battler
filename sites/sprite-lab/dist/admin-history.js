const historyRoleNames = { assassin: "암살자", guardian: "수호기사", summoner: "소환사", swordsman: "검사", mage: "마법사", monk: "몽크", saint: "성자", archer: "궁수" };
const historyModeNames = { survival: "생존전", scenario: "시나리오", pvp: "PvP" };
const historyScenarioNames = { fortress: "성채 탈환", ruins: "잠든 유적", marsh: "안개의 수렁", glacier: "서리의 성채", eclipse: "황혼의 성소" };
const historyDateFormat = new Intl.DateTimeFormat("ko-KR", { dateStyle: "medium", timeStyle: "medium", timeZone: "Asia/Seoul" });

class RoomEntryHistory {
  constructor() {
    this.form = document.querySelector("#history-search");
    this.rows = document.querySelector("#history-rows");
    this.table = document.querySelector("#history-table");
    this.status = document.querySelector("#history-status");
    this.pages = document.querySelector("#history-pages");
    this.previous = document.querySelector("#history-previous");
    this.next = document.querySelector("#history-next");
    this.reload = document.querySelector("#history-reload");
    this.cursors = [""];
    this.term = this.mode = "";
    this.nextCursor = null;
  }

  async start() {
    const account = await spriteAccount.requireSession();
    if (!account) return;
    spriteAccount.showGameAccount(account);
    const refresh = () => this.load(this.form.elements.q.value.trim(), this.form.elements.mode.value, [""]);
    this.form.addEventListener("submit", event => { event.preventDefault(); refresh(); });
    this.reload.addEventListener("click", refresh);
    this.previous.addEventListener("click", () => this.load(this.term, this.mode, this.cursors.slice(0, -1)));
    this.next.addEventListener("click", () => this.load(this.term, this.mode, [...this.cursors, this.nextCursor]));
    await this.load("", "", [""]);
  }

  async load(term, mode, cursors) {
    if (this.loading) return;
    this.loading = true;
    for (const input of this.form.elements) input.disabled = true;
    this.previous.disabled = this.next.disabled = true;
    this.status.textContent = "입장 기록을 불러오는 중…";
    try {
      const query = new URLSearchParams({ q: term });
      if (mode) query.set("mode", mode);
      if (cursors.at(-1)) query.set("before", cursors.at(-1));
      const response = await spriteAccount.fetchWithSession("/api/admin/history?" + query, { cache: "no-store" });
      if (response.status === 403) throw new Error("입장 기록을 볼 수 있는 관리자 권한이 없습니다.");
      if (response.status === 400) throw new Error("검색어는 64자 이내로 입력해 주세요.");
      if (!response.ok) throw new Error("입장 기록을 불러오지 못했습니다. 다시 시도해 주세요.");
      const { entries, next } = await response.json();
      this.rows.replaceChildren(...entries.map(entry => this.row(entry)));
      this.table.hidden = entries.length === 0;
      this.status.textContent = entries.length ? "표시 " + entries.length + "건 · " + cursors.length + "페이지 · 최신순" : "입장 기록이 없습니다.";
      this.term = term; this.mode = mode; this.cursors = cursors; this.nextCursor = next;
      this.pages.hidden = cursors.length === 1 && !next;
    } catch (error) {
      this.rows.replaceChildren(); this.table.hidden = true;
      this.status.textContent = error.message;
    } finally {
      this.loading = false;
      for (const input of this.form.elements) input.disabled = false;
      this.previous.disabled = this.cursors.length === 1;
      this.next.disabled = !this.nextCursor;
    }
  }

  row(entry) {
    const row = document.createElement("tr");
    const time = document.createElement("time"), date = new Date(entry.enteredAt);
    time.dateTime = date.toISOString(); time.textContent = historyDateFormat.format(date);
    row.insertCell().append(time);
    const details = (cell, title, extra) => {
      const primary = document.createElement("span"), secondary = document.createElement("span");
      primary.textContent = title; secondary.textContent = extra; secondary.className = "admin-history-detail";
      cell.append(primary, secondary);
    };
    const account = document.createElement("th"); account.scope = "row";
    details(account, entry.username, entry.displayName); row.append(account);
    details(row.insertCell(), entry.characterName, historyRoleNames[entry.role] ?? entry.role);
    details(row.insertCell(), entry.roomTitle, entry.roomId);
    const mode = historyModeNames[entry.mode] ?? entry.mode;
    row.insertCell().textContent = entry.scenario ? mode + " · " + (historyScenarioNames[entry.scenario] ?? entry.scenario) : mode;
    return row;
  }
}

const roomEntryHistory = new RoomEntryHistory();
roomEntryHistory.start().catch(() => {
  roomEntryHistory.status.textContent = "입장 기록을 불러오지 못했습니다. 새로고침해 주세요.";
});
