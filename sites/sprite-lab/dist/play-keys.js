const potionKeyActions = Object.freeze(["item1", "item2", "item3", "item4"]);
const playKeyActions = Object.freeze({
  north: ["위로 이동", ["ArrowUp", "KeyW"]],
  west: ["왼쪽 이동", ["ArrowLeft", "KeyQ"]],
  south: ["아래로 이동", ["ArrowDown", "KeyX"]],
  east: ["오른쪽 이동", ["ArrowRight", "KeyR"]],
  [ACTION.ATTACK]: ["기본 공격", ["KeyA"]],
  [ACTION.LAUNCH]: ["띄워올리기", ["KeyF"]],
  [ACTION.ULTIMATE]: ["필살기", ["KeyS"]],
  [ACTION.SUPER]: ["초필살기", ["KeyD"]],
  [ACTION.TRANSFORM]: ["변신", ["KeyG"]],
  [ACTION.JUMP]: ["점프", ["Space"]],
  [ACTION.ROLL]: ["구르기", ["Shift"]],
  chat: ["채팅 열기", ["Enter"]],
  pause: ["일시정지", ["Escape"]],
  ...Object.fromEntries(potionKeyActions.map((action, index) =>
    [action, ["아이템 슬롯 " + (index + 1), ["Digit" + (index + 1)]]])),
});
const playKeyStorage = "sprite-lab:key-bindings-v1";
const playKeyNames = Object.freeze({
  ArrowUp: "↑", ArrowLeft: "←", ArrowDown: "↓", ArrowRight: "→",
  Space: "Space", Escape: "Esc", Shift: "Shift", Enter: "Enter",
  Comma: ",", Period: ".", Slash: "/", Semicolon: ";", Quote: "'", BracketLeft: "[",
  BracketRight: "]", Backslash: "\\", Minus: "-", Equal: "=", Backquote: "`",
});
const playKoreanKeys = Object.fromEntries(Array.from("ㅂㅈㄷㄱㅅㅛㅕㅑㅐㅔㅁㄴㅇㄹㅎㅗㅓㅏㅣㅋㅌㅊㅍㅠㅜㅡ",
  (letter, index) => [letter, "Key" + "QWERTYUIOPASDFGHJKLZXCVBNM"[index]]));
Object.assign(playKoreanKeys, { "ㅃ": "KeyQ", "ㅉ": "KeyW", "ㄸ": "KeyE", "ㄲ": "KeyR",
  "ㅆ": "KeyT", "ㅒ": "KeyO", "ㅖ": "KeyP" });

function isPlayKey(code) {
  return Object.hasOwn(playKeyNames, code) || /^(?:Key[A-Z]|Digit[0-9])$/.test(code);
}

function playKeyCode(event) {
  if (event.code === "ShiftLeft" || event.code === "ShiftRight") return "Shift";
  if (isPlayKey(event.code)) return event.code;
  const key = event.key;
  if (/^[a-z]$/i.test(key)) return "Key" + key.toUpperCase();
  if (/^[0-9]$/.test(key)) return "Digit" + key;
  if (key === " " || key === "Spacebar") return "Space";
  if (isPlayKey(key)) return key;
  return playKoreanKeys[key] ?? Object.keys(playKeyNames).find(code => playKeyNames[code] === key);
}

function playKeyLabel(code) {
  return playKeyNames[code] ?? code.replace(/^(Key|Digit)/, "");
}

class PlayKeyBindings {
  constructor(online, release) {
    this.online = online;
    this.release = release;
    this.editor = document.querySelector("#play-key-settings");
    this.rows = this.editor.querySelector(".key-setting-rows");
    this.status = this.editor.querySelector("output");
    this.bindings = this.defaults();

    try {
      const saved = JSON.parse(sessionStorage.getItem(playKeyStorage));
      const used = new Set();
      const optional = [ACTION.TRANSFORM, ...potionKeyActions];
      const savedActions = Object.entries(this.bindings)
        .filter(([action]) => !optional.includes(action) || Object.hasOwn(saved ?? {}, action));
      const valid = savedActions.every(([action, defaults]) => Array.isArray(saved?.[action]) &&
        saved[action].length === defaults.length && saved[action].every(code => {
          if (typeof code !== "string" || !isPlayKey(code) || used.has(code)) return false;
          used.add(code);
          return true;
        }));
      if (valid) {
        for (const [action] of savedActions) this.bindings[action] = saved[action];
        const spare = Array.from("1234567890ABCDEFGHIJKLMNOPQRSTUVWXYZ", key => /^[0-9]$/.test(key) ? "Digit" + key : "Key" + key);
        for (const action of optional.filter(action => !Object.hasOwn(saved, action))) {
          const available = [...this.bindings[action], ...spare].find(code => !used.has(code));
          this.bindings[action] = [available];
          used.add(available);
        }
      }
    } catch {
      // Keep defaults when storage is unavailable or the saved data is invalid.
    }

    this.buildEditor();
    this.refresh();
  }

  defaults() {
    return Object.fromEntries(Object.entries(playKeyActions).map(([action, [, defaults]]) => [action, [...defaults]]));
  }

  action(code) {
    return this.lookup.get(code);
  }

  label(action) {
    return this.bindings[action].map(playKeyLabel).join(" / ");
  }

  buildEditor() {
    for (const [action, [label, defaults]] of Object.entries(playKeyActions)) {
      if (this.online ? action === "pause" : ["chat", ACTION.ROLL, ACTION.TRANSFORM].includes(action)) continue;
      const row = document.createElement("div");
      if (potionKeyActions.includes(action)) {
        row.dataset.potionBinding = "";
        row.hidden = true;
      }
      const name = document.createElement("span");
      name.textContent = label;
      row.append(name);
      for (let slot = 0; slot < defaults.length; slot += 1) {
        const button = document.createElement("button");
        button.type = "button";
        button.dataset.binding = action;
        button.dataset.slot = slot;
        button.addEventListener("click", () => {
          this.release();
          this.capture = this.capture === button ? null : button;
          button.focus({ preventScroll: true });
          this.status.textContent = this.capture ? label + " 키를 누르세요. Esc로 취소합니다." : "";
          this.refresh();
        });
        row.append(button);
      }
      this.rows.append(row);
    }
    this.editor.addEventListener("focusout", event => {
      if (this.capture && !this.editor.contains(event.relatedTarget)) {
        this.capture = null;
        this.status.textContent = "";
        this.refresh();
      }
    });
    this.editor.addEventListener("toggle", () => {
      if (this.editor.open) this.release();
      this.capture = null;
      this.status.textContent = "";
      this.refresh();
      if (!this.editor.open && this.editor.contains(document.activeElement)) {
        document.querySelector("#play-map").focus({ preventScroll: true });
      }
    });
    this.editor.addEventListener("keydown", event => {
      if (!this.capture) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.repeat) return;
      if (event.key === "Escape") {
        this.capture = null;
        this.status.textContent = "변경을 취소했습니다.";
        this.refresh();
        return;
      }
      const code = playKeyCode(event);
      if (!code || event.altKey || event.ctrlKey || event.metaKey) {
        this.status.textContent = "사용할 단일 키를 눌러 주세요.";
        return;
      }
      this.assign(this.capture.dataset.binding, Number(this.capture.dataset.slot), code);
    });
    this.editor.querySelector("#play-keys-reset").addEventListener("click", () => {
      this.release();
      this.capture = null;
      this.bindings = this.defaults();
      this.save("기본 키로 복원했습니다.");
    });
  }

  setPotionSlots(enabled) {
    for (const row of this.rows.querySelectorAll("[data-potion-binding]")) row.hidden = !enabled;
  }

  assign(action, slot, code) {
    const oldKey = this.bindings[action][slot];
    const occupied = this.lookup.get(code);
    let message = playKeyActions[action][0] + " · " + playKeyLabel(code);
    if (occupied && code !== oldKey) {
      const index = this.bindings[occupied].indexOf(code);
      this.bindings[occupied][index] = oldKey;
      message += " · " + playKeyActions[occupied][0] + "에 " + playKeyLabel(oldKey) + " 할당";
    }
    this.bindings[action][slot] = code;
    this.capture = null;
    this.release();
    this.save(message);
  }

  save(message) {
    try {
      sessionStorage.setItem(playKeyStorage, JSON.stringify(this.bindings));
    } catch {
      message += " · 현재 화면에만 적용됩니다.";
    }
    this.status.textContent = message;
    this.refresh();
  }

  refresh() {
    this.lookup = new Map(Object.entries(this.bindings).flatMap(([action, codes]) => codes.map(code => [code, action])));
    for (const button of this.rows.querySelectorAll("[data-binding]")) {
      const { binding, slot } = button.dataset;
      const text = playKeyLabel(this.bindings[binding][Number(slot)]);
      button.textContent = button === this.capture ? "키 입력" : text;
      button.setAttribute("aria-label", playKeyActions[binding][0] + " · " + text + " 변경");
      button.setAttribute("aria-pressed", String(button === this.capture));
    }
    for (const element of document.querySelectorAll("[data-keybind]")) {
      const action = element.dataset.keybind;
      const names = this.bindings[action].map(code => code.startsWith("Arrow") || code === "Escape" ? code : playKeyLabel(code));
      element.setAttribute("aria-keyshortcuts", names.join(" "));
      const key = element.querySelector("kbd");
      if (key) key.textContent = this.label(action);
    }
    const directions = ["north", "west", "south", "east"].map(direction => this.label(direction)).join(" · ");
    const roll = this.online ? " · " + this.label(ACTION.ROLL) + "로 구르기" : "";
    document.querySelector("#play-keys").textContent = "이동 " + directions + " · 같은 방향 두 번으로 대시"
      + roll + " · " + this.label(ACTION.JUMP) + "로 점프 · " + this.label(ACTION.ATTACK) + " 적중 후 다시 눌러 3연타";
    document.querySelector("#online-message").placeholder = this.label("chat") + "로 채팅";
    document.querySelector("#sword-combos").textContent = "대시 중 " + this.label(ACTION.ATTACK)
      + "로 돌진 베기 · 점프 중 " + this.label(ACTION.ATTACK) + "로 내려 베기 · 휠윈드 중 이동 가능";
  }
}
