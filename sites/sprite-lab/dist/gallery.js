const assets = [
  {
    file: "party.png",
    title: "모험가 파티",
    description: "서로 다른 길에서 만난 모험가 네 명.",
  },
  {
    file: "amber-courier.png",
    title: "호박빛 배달부",
    description: "황토색 우비와 청록색 목도리를 두른 작은 여행자.",
  },
  {
    file: "bell-keeper.png",
    title: "종지기",
    description: "남색 두건을 쓰고 구리 종을 든 모험가.",
  },
  {
    file: "moss-apothecary.png",
    title: "이끼 약초사",
    description: "녹색 앞치마에 약병과 작은 주머니를 챙긴 약초사.",
  },
  {
    file: "tide-cartographer.png",
    title: "파도 지도사",
    description: "산호색 재킷을 입고 두루마리 지도를 휴대한 탐험가.",
  },
  {
    file: "swordsman.png",
    title: "검사",
    description: "청록색 목도리를 두르고 가벼운 갑옷과 한손검을 갖춘 검사.",
    source: "amber-courier.png",
  },
  {
    file: "mage.png",
    title: "마법사",
    description: "남색 로브를 입고 보랏빛 결정이 달린 마법봉을 든 마법사.",
    source: "bell-keeper.png",
  },
  {
    file: "monk.png",
    title: "몽크",
    description: "이끼색 도복을 입고 천을 감은 두 주먹으로 겨루는 무도가.",
    source: "moss-apothecary.png",
  },
  {
    file: "saint.png",
    title: "성자",
    description: "옅은 상아색 망토를 두르고 햇살 장식이 달린 치유 지팡이를 든 성자.",
    source: "tide-cartographer.png",
  },
];

const stage = document.querySelector("#stage");
const stageInner = document.querySelector("#stage-inner");
const preview = document.querySelector("#preview");
const effectPreview = document.querySelector("#effect-preview");
const download = document.querySelector("#download");
const dimensions = document.querySelector("#asset-dimensions");
const error = document.querySelector("#image-error");
const sourceLabel = document.querySelector("#asset-source");
const sourceLink = document.querySelector("#source-link");
const classes = document.querySelector("#classes");
const masters = document.querySelector("#masters");
const buttons = new Map();
const zoomLabel = document.querySelector("#zoom-label");
const zoomOut = document.querySelector("#zoom-out");
const zoomIn = document.querySelector("#zoom-in");
const backgrounds = document.querySelector("#backgrounds");
const combatControls = document.querySelector("#combat-controls");
const combatActions = document.querySelector("#combat-actions");
const effectControls = document.querySelector("#effect-controls");
const effectToggle = document.querySelector("#effect-toggle");
const effectDownload = document.querySelector("#effect-download");
const zoomLevels = [1, 1.5, 2, 3, 4];
const actionLabels = {
  idle: "기본 자세",
  attack: "기본 공격",
  guard: "방어",
  hit: "피격",
  knockback: "넉백",
  down: "쓰러짐",
  ultimate: "필살기",
};
let zoomIndex = 0;
let combatClasses = {};
let controlsFile;

function fitImage() {
  if (!preview.naturalWidth) return;
  const padding = getComputedStyle(stageInner);
  const width = stage.clientWidth - parseFloat(padding.paddingLeft) - parseFloat(padding.paddingRight);
  const height = stage.clientHeight - parseFloat(padding.paddingTop) - parseFloat(padding.paddingBottom);
  const fit = Math.min(width / preview.naturalWidth, height / preview.naturalHeight);
  preview.width = Math.round(preview.naturalWidth * fit * zoomLevels[zoomIndex]);
  preview.height = Math.round(preview.naturalHeight * fit * zoomLevels[zoomIndex]);
  effectPreview.width = preview.width;
  effectPreview.height = preview.height;
}

function setZoom(index) {
  zoomIndex = index;
  zoomOut.disabled = index === 0;
  zoomIn.disabled = index === zoomLevels.length - 1;
  zoomLabel.value = zoomLevels[index] * 100 + "%";
  fitImage();
}

function assetHash(file) {
  return "#" + file.replace(/\.png$/, "");
}

function updateEffectVisibility() {
  effectPreview.hidden = effectControls.hidden || !effectToggle.checked || preview.hidden ||
    !effectPreview.complete || !effectPreview.naturalWidth;
}

function renderCombatControls(asset, motions, selectedId) {
  combatControls.hidden = !motions;
  if (!motions) return;

  if (controlsFile !== asset.file) {
    controlsFile = asset.file;
    combatActions.replaceChildren();
    for (const [id, label] of Object.entries(actionLabels)) {
      if (id !== "idle" && !motions[id]) continue;
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = label;
      button.dataset.action = id;
      button.addEventListener("click", () => {
        window.location.hash = assetHash(asset.file) + (id === "idle" ? "" : "/" + id);
      });
      combatActions.append(button);
    }
  }
  for (const button of combatActions.children) {
    button.setAttribute("aria-pressed", String(button.dataset.action === selectedId));
  }
}

function selectAsset(asset, motions, actionId) {
  const action = motions?.[actionId];
  for (const [file, button] of buttons) {
    button.setAttribute("aria-pressed", String(file === asset.file));
  }
  const master = assets.find(candidate => candidate.file === asset.source);
  sourceLabel.hidden = !master;
  if (master) {
    sourceLink.href = assetHash(master.file);
    sourceLink.textContent = master.title;
  }
  document.querySelector("#asset-title").textContent = action ? asset.title + " · " + actionLabels[actionId] : asset.title;
  document.querySelector("#asset-description").textContent = action?.name ?? asset.description;
  dimensions.textContent = "";
  const file = action?.sprite ?? asset.file;
  download.href = "assets/" + file;
  download.download = file.split("/").pop();
  download.hidden = true;
  error.hidden = true;
  preview.hidden = true;
  preview.alt = action ? asset.title + " " + actionLabels[actionId] : asset.title;
  preview.src = download.href;
  renderCombatControls(asset, motions, action ? actionId : "idle");
  effectControls.hidden = !action?.fx;
  effectPreview.hidden = true;
  if (action?.fx) {
    effectDownload.href = "assets/" + action.fx;
    effectDownload.download = action.fx.split("/").pop();
    effectPreview.src = effectDownload.href;
  } else {
    effectPreview.removeAttribute("src");
  }
  setZoom(0);
  stage.scrollTo(0, 0);
}

function selectFromHash() {
  const [hash, action] = window.location.hash.split("/");
  const asset = assets.find(candidate => assetHash(candidate.file) === hash) ?? assets[0];
  selectAsset(asset, combatClasses[asset.file], action);
}

preview.addEventListener("load", () => {
  dimensions.textContent = preview.naturalWidth + " × " + preview.naturalHeight + " px · 투명 PNG";
  preview.hidden = false;
  download.hidden = false;
  fitImage();
  updateEffectVisibility();
});
preview.addEventListener("error", () => {
  error.hidden = false;
  preview.hidden = true;
  download.hidden = true;
  updateEffectVisibility();
});
effectPreview.addEventListener("load", updateEffectVisibility);
effectPreview.addEventListener("error", updateEffectVisibility);
effectToggle.addEventListener("change", updateEffectVisibility);

for (const asset of assets) {
  const button = document.createElement("button");
  const thumbnail = document.createElement("img");
  thumbnail.src = "assets/" + asset.file;
  thumbnail.alt = "";
  button.type = "button";
  button.append(thumbnail, asset.title);
  button.addEventListener("click", () => { window.location.hash = assetHash(asset.file); });
  const gallery = asset.source ? classes : masters;
  gallery.append(button);
  buttons.set(asset.file, button);
}

for (const button of backgrounds.children) {
  button.addEventListener("click", () => {
    stage.dataset.background = button.dataset.background;
    for (const option of backgrounds.children) {
      option.setAttribute("aria-pressed", String(option === button));
    }
  });
}

zoomOut.addEventListener("click", () => setZoom(zoomIndex - 1));
zoomIn.addEventListener("click", () => setZoom(zoomIndex + 1));
new ResizeObserver(fitImage).observe(stage);
window.addEventListener("hashchange", selectFromHash);
selectFromHash();
fetch("assets/combat/manifest.json", { cache: "no-cache" })
  .then(response => {
    if (!response.ok) throw new Error("Could not load the combat manifest");
    return response.json();
  })
  .then(manifest => {
    combatClasses = manifest.classes;
    selectFromHash();
  })
  .catch(error => console.error(error));
