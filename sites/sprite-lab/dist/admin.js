const statFields = [
  ["hp", "최대 HP", 1, 2000], ["mp", "최대 MP", 1, 1000],
  ["strength", "힘", 0, 250], ["intelligence", "지능", 0, 250],
  ["luck", "행운", 0, 100], ["speed", "이동 속도", 10, 240],
  ["armor", "방어력", 0, 250], ["ward", "항마력", 0, 250],
];
const adminRoles = { assassin: "암살자", guardian: "수호기사", summoner: "소환사", swordsman: "검사", mage: "마법사", monk: "몽크", saint: "성자", archer: "궁수" };
const statFormat = new Intl.NumberFormat("ko", { maximumFractionDigits: 2 });
const adminErrors = {
  admin_required: "관리 페이지에 접근할 수 없습니다.",
  invalid_stats: "능력치 입력 범위를 확인해 주세요.",
  invalid_settings: "전투 설정의 입력 범위를 확인해 주세요.",
  character_not_found: "캐릭터를 찾을 수 없습니다.",
  stale_revision: "다른 변경이 먼저 저장되었습니다. 저장값을 다시 불러와 주세요.",
};

async function requestAdmin(path, options) {
  const response = await spriteAccount.fetchWithSession("/api/admin/" + path, options);
  const body = await response.json().catch(() => null);
  if (!response.ok) throw new Error(adminErrors[body?.error] ?? "요청을 처리하지 못했습니다. 다시 시도해 주세요.", { cause: body?.error });
  return body;
}

const gameSettingFields = {
  combat: [
    ["criticalPerLuck", "행운 1당 치명타 (%)", 0, 100, "any"],
    ["criticalCap", "최대 치명타 (%)", 0, 100, "any"],
    ["evasionPerLuck", "행운 1당 회피 (%)", 0, 100, "any"],
    ["evasionCap", "최대 회피 (%)", 0, 100, "any"],
  ],
  drops: [
    ["survival", "생존전·연습 일반 적 (%)", 0, 100, "any"],
    ["scenario", "시나리오 일반 적 (%)", 0, 100, "any"],
    ["elite", "정예 (%)", 0, 100, "any"], ["boss", "보스 (%)", 0, 100, "any"],
  ],
  waveWeights: Array.from({ length: 8 }, (_, index) => [index, (index + 3) + "명", index === 0 ? 1 : 0, 1000]),
  timings: [
    ["respawnLimit", "방당 플레이어 부활 횟수", 0, 100],
    ["respawnDelayMs", "부활 대기 (밀리초)", 0, 60000],
    ["respawnProtectionMs", "부활 후 보호 (밀리초)", 0, 10000],
    ["stormSeconds", "번개 투하 주기 (초)", 1, 3600],
    ["waveSeconds", "증원 주기 (초)", 1, 300],
    ["recoverySeconds", "회복 물약 재생성 (초)", 1, 3600],
    ["growthDurationSeconds", "성장 효과 지속 (초)", 1, 300],
    ["growthCooldownSeconds", "성장 결정 재생성 대기 (초)", 0, 3600],
  ],
};

class GameSettingsAdmin {
  constructor() {
    this.form = document.querySelector("#admin-game-settings");
    this.feedback = document.querySelector("#admin-settings-feedback");
    this.reload = document.querySelector("#admin-settings-reload");
    this.submit = this.form.querySelector("[type=submit]");
    this.fields = Object.fromEntries(Object.entries(gameSettingFields).map(([group, fields]) => {
      const section = this.form.querySelector(`[data-settings-group="${group}"]`);
      return [group, fields.map(([key, title, min, max, step = 1]) => {
        const label = document.createElement("label");
        const input = document.createElement("input");
        input.name = group + "." + key;
        input.type = "number";
        input.required = true;
        input.min = min;
        input.max = max;
        input.step = step;
        label.append(title, input);
        section.append(label);
        return [key, input];
      })];
    }));
    this.reload.addEventListener("click", () => this.load());
    this.form.addEventListener("submit", event => {
      event.preventDefault();
      this.save();
    });
  }

  status(message, error = false) {
    this.feedback.textContent = message;
    this.feedback.hidden = !message;
    this.feedback.toggleAttribute("data-error", error);
  }

  busy(busy) {
    this.reload.disabled = busy;
    for (const item of this.form.elements) item.disabled = busy;
  }

  show({ revision, settings }) {
    this.revision = revision;
    for (const [group, fields] of Object.entries(this.fields)) {
      for (const [key, input] of fields) {
        const value = settings[group][key];
        input.parentElement.hidden = value === undefined;
        input.required = value !== undefined;
        input.value = value ?? "";
      }
    }
    this.form.hidden = false;
  }

  async load() {
    this.busy(true);
    this.status("설정을 불러오는 중…");
    try {
      this.show(await requestAdmin("game-settings"));
      this.status("");
    } catch (error) {
      this.status(error.message, true);
    } finally {
      this.busy(false);
    }
  }

  async save() {
    if (this.submit.disabled) return;
    const settings = Object.fromEntries(Object.entries(this.fields).map(([group, fields]) => [
      group, group === "waveWeights" ? fields.map(([, input]) => input.valueAsNumber)
        : Object.fromEntries(fields.filter(([, input]) => !input.parentElement.hidden)
          .map(([key, input]) => [key, input.valueAsNumber])),
    ]));
    this.busy(true);
    this.status("");
    try {
      this.show(await requestAdmin("game-settings", {
        method: "PUT", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ revision: this.revision, settings }),
      }));
      this.status("전투 설정을 저장했습니다.");
    } catch (error) {
      this.status(error.message, true);
    } finally {
      this.busy(false);
    }
  }
}

class CharacterAdmin {
  constructor() {
    this.search = document.querySelector("#admin-search");
    this.list = document.querySelector("#admin-characters");
    this.listStatus = document.querySelector("#admin-list-status");
    this.detailStatus = document.querySelector("#admin-detail-status");
    this.form = document.querySelector("#admin-stats");
    this.rows = document.querySelector("#admin-stat-rows");
    this.clear = document.querySelector("#admin-clear");
    this.saveButton = this.form.querySelector("[type=submit]");
    this.feedback = document.querySelector("#admin-feedback");
    this.reload = document.querySelector("#admin-load-again");
    this.pages = document.querySelector("#admin-pages");
    this.previous = document.querySelector("#admin-previous");
    this.next = document.querySelector("#admin-next");
    this.cursors = [""];
    const params = new URLSearchParams(location.search);
    const searchTerm = params.get("q")?.trim() ?? "";
    this.preferredCharacter = params.get("character");
    this.term = Array.from(searchTerm).slice(0, 32).join("");
    this.search.elements.q.value = this.term;
    this.listRequest = 0;
    this.detailRequest = 0;
  }

  async start() {
    const account = await spriteAccount.requireSession();
    if (!account) return;
    spriteAccount.showGameAccount(account);
    this.search.addEventListener("submit", event => {
      event.preventDefault();
      this.term = this.search.elements.q.value.trim();
      this.cursors = [""];
      this.loadList();
    });
    this.previous.addEventListener("click", () => {
      this.cursors.pop();
      this.loadList();
    });
    this.next.addEventListener("click", () => {
      this.cursors.push(this.nextCursor);
      this.loadList();
    });
    this.reload.addEventListener("click", () => this.open(this.activeId));
    this.clear.addEventListener("click", () => {
      for (const [key] of statFields) this.form.elements[key].value = "";
    });
    this.form.addEventListener("submit", event => {
      event.preventDefault();
      this.save();
    });
    await Promise.all([this.loadList(this.preferredCharacter), gameSettingsAdmin?.load()]);
  }

  request(path, options) { return requestAdmin("characters" + path, options); }

  setFeedback(message = "", error = false) {
    this.feedback.textContent = message;
    this.feedback.hidden = !message;
    this.feedback.toggleAttribute("data-error", error);
  }

  async loadList(preferredCharacter) {
    const request = ++this.listRequest;
    const params = new URLSearchParams({ q: this.term });
    if (this.cursors.at(-1)) params.set("after", this.cursors.at(-1));
    this.listStatus.textContent = "불러오는 중…";
    this.pages.hidden = true;
    try {
      const result = await this.request("?" + params);
      if (request !== this.listRequest) return;
      this.nextCursor = result.next;
      this.previous.disabled = this.cursors.length === 1;
      this.next.disabled = !result.next;
      this.pages.hidden = this.previous.disabled && this.next.disabled;
      this.list.replaceChildren(...result.characters.map(character => {
        const row = document.createElement("li");
        const button = document.createElement("button");
        const name = document.createElement("strong");
        const meta = document.createElement("span");
        button.type = "button";
        button.dataset.id = character.id;
        name.textContent = character.name;
        meta.textContent = character.username + " · " + adminRoles[character.role];
        button.append(name, meta);
        button.addEventListener("click", () => this.open(character.id));
        row.append(button);
        return row;
      }));
      this.listStatus.textContent = result.characters.length ? "" : "검색 결과가 없습니다.";
      const first = result.characters[0];
      if (/^[1-9]\d{0,19}$/.test(preferredCharacter ?? "")) {
        this.open(preferredCharacter);
      } else if (result.characters.some(character => character.id === this.activeId)) {
        this.markSelection();
      } else if (first) {
        this.open(first.id);
      } else {
        ++this.detailRequest;
        this.activeId = this.character = null;
        this.form.hidden = this.reload.hidden = true;
        document.querySelector("#admin-detail-heading").textContent = "능력치";
        this.detailStatus.textContent = "캐릭터를 선택하세요.";
        this.setFeedback();
      }
    } catch (error) {
      if (request === this.listRequest) this.listStatus.textContent = error.message;
    }
  }

  markSelection() {
    for (const item of this.list.querySelectorAll("button")) {
      item.setAttribute("aria-pressed", String(item.dataset.id === this.activeId));
    }
  }

  async open(id) {
    const request = ++this.detailRequest;
    this.activeId = id;
    this.character = null;
    this.form.hidden = this.reload.hidden = true;
    this.detailStatus.textContent = "능력치를 불러오는 중…";
    this.setFeedback();
    this.markSelection();
    try {
      const character = await this.request("/" + id);
      if (request === this.detailRequest) this.show(character);
    } catch (error) {
      if (request === this.detailRequest) {
        this.detailStatus.textContent = error.message;
        this.reload.hidden = false;
      }
    }
  }

  show(character) {
    this.character = character;
    document.querySelector("#admin-detail-heading").textContent = character.name;
    document.querySelector("#admin-identity").textContent = character.username + " · " + adminRoles[character.role];
    this.detailStatus.textContent = "";
    this.rows.replaceChildren(...statFields.map(([key, title, min, max]) => {
      const row = document.createElement("tr");
      const label = document.createElement("th");
      const generated = document.createElement("td");
      const effective = document.createElement("td");
      const field = document.createElement("td");
      const input = document.createElement("input");
      label.scope = "row";
      label.textContent = title;
      generated.textContent = statFormat.format(character.generated[key]);
      effective.textContent = statFormat.format(character.effective[key]);
      input.type = "number";
      input.name = key;
      input.min = min;
      input.max = max;
      input.step = key === "speed" ? "any" : "1";
      input.setAttribute("aria-label", title + " 보정값");
      input.value = character.overrides[key] ?? "";
      field.append(input);
      row.append(label, generated, effective, field);
      return row;
    }));
    this.form.hidden = false;
  }

  async save() {
    if (!this.character || this.saveButton.disabled) return;
    const { id, revision } = this.character;
    const request = this.detailRequest;
    const overrides = Object.fromEntries(statFields.map(([key]) => {
      const field = this.form.elements[key];
      return [key, field.value === "" ? null : field.valueAsNumber];
    }));
    const controls = [...this.form.elements];
    for (const field of controls) field.disabled = true;
    this.setFeedback();
    try {
      const character = await this.request("/" + id, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ revision, overrides }),
      });
      if (request === this.detailRequest) {
        this.show(character);
        this.setFeedback("능력치를 저장했습니다.");
      }
    } catch (error) {
      if (request === this.detailRequest) {
        this.setFeedback(error.message, true);
        this.reload.hidden = error.cause !== "stale_revision";
      }
    } finally {
      for (const field of controls) field.disabled = false;
    }
  }
}

const gameSettingsAdmin = document.querySelector("#admin-game-settings") ? new GameSettingsAdmin() : null;
const characterAdmin = new CharacterAdmin();
characterAdmin.start().catch(() => {
  characterAdmin.listStatus.textContent = "관리 페이지를 불러오지 못했습니다. 새로고침해 주세요.";
});
