const params = new URLSearchParams(window.location.search);
const styles = { refined: "assets/refined/", retro: "assets/retro/", detail: "assets/topdown/" };
const requestedStyle = params.get("style");
const style = Object.hasOwn(styles, requestedStyle) ? requestedStyle : "refined";
const base = styles[style];
const directionLabels = { south: "아래", north: "위", west: "왼쪽", east: "오른쪽",
  northeast: "오른쪽 위", northwest: "왼쪽 위", southeast: "오른쪽 아래", southwest: "왼쪽 아래" };
const ui = Object.fromEntries([
  "gallery", "load-error", "classes", "directions", "actions", "frames", "play", "sprite",
  "fx", "show-fx", "fx-label", "sprite-title", "sprite-meta", "sheet-link", "master-link",
  "frame-link", "fx-link", "sprite-style", "gallery-title", "manifest-link",
  "diagonal-box-note",
].map(id => [id, document.getElementById(id)]));

document.body.dataset.spriteStyle = style;
ui["gallery-title"].textContent = style === "detail" ? "SD 탑뷰 스프라이트" : "레트로 SD 탑뷰 스프라이트";
ui["sprite-style"].value = style;
ui["manifest-link"].href = base + "manifest.json";

let manifest;
let clip;
let frame = 0;
let timer = null;
let playing = false;
let selectedDirection;
let selectedRole;
let selectedMaster;
let selectedPalette = defaultPalette;
let previewRevision = 0;
const decodedFrames = new Map();
const collision = createCollisionEditor({
  stage: document.querySelector("#stage"), sprite: ui.sprite, fx: ui.fx, stop, jump: display,
});
const appearance = palettePicker(document.querySelector("#gallery-palette"), palette => {
  if (!selectedRole) return;
  spritePalettes.save(selectedRole, palette);
  applyAppearance(palette);
});

function buttons(container, choices, active, onSelect) {
  container.replaceChildren();
  for (const [id, label] of choices) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = label;
    button.dataset.choice = id;
    button.setAttribute("aria-pressed", String(id === active));
    button.addEventListener("click", () => onSelect(id));
    container.append(button);
  }
}

function navigate(role, direction, action) {
  window.location.hash = [role, direction, action].join("/");
}

function decodedFrame(file) {
  const saved = decodedFrames.get(file);
  if (saved) return saved;
  const image = new Image();
  image.src = base + file;
  const loading = image.decode().then(() => image).catch(error => {
    decodedFrames.delete(file);
    throw error;
  });
  if (decodedFrames.size >= 80) decodedFrames.delete(decodedFrames.keys().next().value);
  decodedFrames.set(file, loading);
  return loading;
}

async function downloadProjection(file, name, { lean = 0, angle = 0, role, palette } = {}) {
  const source = await decodedFrame(file);
  const bitmap = palette ? spritePalettes.bitmap(base + file, source, role, palette) : source;
  const { width, height, origin: [x, y] } = manifest.canvas;
  const canvas = document.createElement("canvas");
  canvas.width = source.naturalWidth;
  canvas.height = source.naturalHeight;
  const ctx = canvas.getContext("2d");
  ctx.imageSmoothingEnabled = false;
  for (let top = 0; top < canvas.height; top += height) {
    for (let left = 0; left < canvas.width; left += width) {
      const pivotY = angle ? y - width * 15 / 64 : y;
      ctx.save();
      ctx.translate(left, top);
      ctx.beginPath();
      ctx.rect(0, 0, width, height);
      ctx.clip();
      ctx.translate(x, pivotY);
      ctx.rotate(angle);
      ctx.transform(1, 0, lean, 1, 0, 0);
      ctx.drawImage(bitmap, left, top, width, height, -x, -pivotY, width, height);
      ctx.restore();
    }
  }
  const blob = await new Promise(resolve => canvas.toBlob(resolve));
  if (!blob) return;
  const url = URL.createObjectURL(blob);
  const save = document.createElement("a");
  save.href = url;
  save.download = name;
  save.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function setLink(link, file, projection) {
  link.hidden = !file;
  link.onclick = null;
  if (!file) return;
  link.href = base + file;
  link.download = file.split("/").slice(-3).join("-");
  if (!projection) return;
  const colors = projection.palette;
  const prefix = colors ? [selectedDirection, colors.outfit, colors.trim].join("-") : selectedDirection;
  const name = prefix + "-" + link.download;
  link.download = name;
  link.onclick = event => {
    event.preventDefault();
    downloadProjection(file, name, projection).catch(error => {
      console.error(error);
      ui["load-error"].hidden = false;
    });
  };
}

function spriteProjection() {
  const orientation = diagonalFacing[selectedDirection];
  if (spritePalettes.isOriginal(selectedPalette)) return orientation ? { lean: orientation.lean } : undefined;
  return { lean: orientation?.lean ?? 0, role: selectedRole, palette: selectedPalette };
}

function previewSprite(file) {
  const revision = ++previewRevision;
  const projection = spriteProjection();
  if (!projection?.palette) {
    ui.sprite.src = base + file;
    return;
  }
  decodedFrame(file).then(image => {
    if (revision !== previewRevision) return;
    ui.sprite.src = spritePalettes.bitmap(base + file, image, projection.role, projection.palette).toDataURL();
  }).catch(() => {
    if (revision === previewRevision) ui.sprite.src = base + file;
  });
}

function applyAppearance(palette) {
  selectedPalette = palette;
  appearance.select(palette);
  const projection = spriteProjection();
  setLink(ui["sheet-link"], clip.sheet, projection);
  setLink(ui["master-link"], selectedMaster, projection);
  display(frame);
}

function display(index) {
  frame = index;
  const image = clip.frames[index];
  previewSprite(image.sprite);
  ui.fx.hidden = !image.fx || !ui["show-fx"].checked;
  if (image.fx) ui.fx.src = base + image.fx;
  setLink(ui["frame-link"], image.sprite, spriteProjection());
  for (const button of ui.frames.children) {
    button.setAttribute("aria-pressed", String(Number(button.dataset.choice) === index));
  }
  collision.showFrame(index);
}

function stop() {
  clearTimeout(timer);
  timer = null;
  playing = false;
  ui.play.textContent = "재생";
}

function advance() {
  if (!playing) return;
  timer = setTimeout(() => {
    if (frame + 1 === clip.frames.length && !clip.loop) {
      stop();
      return;
    }
    display((frame + 1) % clip.frames.length);
    advance();
  }, combatPacing.realTime(clip.frames[frame].ms));
}

function play() {
  if (!clip) return;
  playing = true;
  ui.play.textContent = "일시정지";
  advance();
}

function preload(animation) {
  for (const image of animation.frames) {
    decodedFrame(image.sprite).catch(() => {});
    if (image.fx) new Image().src = base + image.fx;
  }
}

function render() {
  if (!manifest) return;
  stop();
  const [roleHash, directionHash, actionHash] = window.location.hash.slice(1).split("/");
  const role = Object.hasOwn(manifest.classes, roleHash) ? roleHash : Object.keys(manifest.classes)[0];
  const directions = manifest.classes[role].directions;
  const direction = Object.hasOwn(directionLabels, directionHash) ? directionHash : "south";
  const sourceDirection = spriteDirection(direction);
  const variant = directions[sourceDirection];
  const orientation = diagonalFacing[direction];
  const action = Object.hasOwn(variant.actions, actionHash) ? actionHash : "idle";
  clip = variant.actions[action];
  selectedRole = role;
  selectedDirection = direction;
  selectedMaster = variant.master;
  const fxAngle = action === ACTION.WHIRLWIND ? 0 : (orientation?.angle ?? 0);
  const { width, height, origin: [x, y] } = manifest.canvas;
  ui.sprite.style.transformOrigin = (100 * x / width) + "% " + (100 * y / height) + "%";
  ui.sprite.style.transform = orientation ? "matrix(1,0," + orientation.lean + ",1,0,0)" : "";
  ui.fx.style.transformOrigin = (100 * x / width) + "% " + (100 * (y - width * 15 / 64) / height) + "%";
  ui.fx.style.transform = fxAngle ? "rotate(" + fxAngle + "rad)" : "";
  ui["diagonal-box-note"].hidden = !orientation;
  collision.select(role, direction, action, clip, sourceDirection);
  ui.fx.dataset.layer = clip.fxLayer ?? "front";
  buttons(ui.classes, Object.entries(manifest.classes).map(([key, value]) => [key, value.title]), role,
    chosen => navigate(chosen, direction, action));
  buttons(ui.directions, Object.entries(directionLabels), direction, chosen => navigate(role, chosen, action));
  buttons(ui.actions, Object.entries(variant.actions).map(([key, value]) => [key, value.label]), action,
    chosen => navigate(role, direction, chosen));
  buttons(ui.frames, clip.frames.map((value, index) => [String(index), String(index + 1)]), "0", chosen => {
    stop();
    display(Number(chosen));
  });
  ui["sprite-title"].textContent = clip.name ?? clip.label;
  ui.sprite.alt = [manifest.classes[role].title, directionLabels[direction], clip.label].join(" · ");
  ui["sprite-meta"].textContent = [
    directionLabels[direction], clip.frames.length + "프레임",
    manifest.canvas.width + " × " + manifest.canvas.height + " px",
  ].join(" · ");
  setLink(ui["fx-link"], clip.fxSheet, fxAngle ? { angle: fxAngle } : undefined);
  ui["fx-label"].hidden = !clip.fxSheet;
  frame = 0;
  applyAppearance(spritePalettes.player(role));
  preload(clip);
}

ui.play.addEventListener("click", () => {
  if (playing) {
    stop();
  } else {
    if (!clip.loop && frame === clip.frames.length - 1) display(0);
    play();
  }
});
ui["show-fx"].addEventListener("change", () => display(frame));
ui["sprite-style"].addEventListener("change", () => {
  const url = new URL(window.location.href);
  url.searchParams.set("style", ui["sprite-style"].value);
  if (document.querySelector("#collision-editor").open) url.searchParams.set("boxes", "1");
  else url.searchParams.delete("boxes");
  window.location.assign(url);
});
window.addEventListener("hashchange", render);
window.addEventListener("storage", event => {
  if (event.key !== spritePalettes.storageKey || !selectedRole) return;
  spritePalettes.choices = spritePalettes.read();
  applyAppearance(spritePalettes.player(selectedRole));
});

fetch(base + "manifest.json", { cache: "no-cache" })
  .then(response => {
    if (!response.ok) throw new Error("Failed to load the sprite manifest");
    return response.json();
  })
  .then(data => {
    manifest = data;
    collision.setManifest(manifest);
    render();
    ui.gallery.hidden = false;
    if (params.get("boxes") === "1") collision.open();
  })
  .catch(error => {
    ui["load-error"].hidden = false;
    console.error(error);
  });
