function createCollisionEditor({ stage, sprite, fx, stop, jump }) {
  const editor = document.querySelector("#collision-editor");
  const canvas = document.querySelector("#collision-canvas");
  const kindInput = document.querySelector("#box-kind");
  const activeInput = document.querySelector("#box-active");
  const reset = document.querySelector("#box-reset");
  const status = document.querySelector("#box-status");
  const fields = Object.fromEntries(Array.from(document.querySelectorAll("[data-box-field]"), input =>
    [input.dataset.boxField, input]));
  const colors = { hitbox: "#ff8ca0", hurtbox: "#75e8ed", body: "#ffd48b" };
  const context = canvas.getContext("2d");
  const handleSize = 10;
  let manifest;
  let storageKey;
  let storageScale = 1;
  let selection;
  let index = 0;
  let overrides = {};
  let memoryOnly = false;
  let view;
  let gesture;

  function readStorage() {
    if (memoryOnly) return overrides;
    try {
      const data = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
      return data && typeof data === "object" && !Array.isArray(data) ? data : {};
    } catch {
      return overrides;
    }
  }

  function frameKey(frameIndex = index) {
    return selection.key + "/" + frameIndex;
  }

  function scaledPatch(key) {
    const patch = overrides[key] ?? {};
    return Object.fromEntries(Object.entries(patch).map(([kind, box]) => [kind, box && {
      x: Math.round(box.x * storageScale), y: Math.round(box.y * storageScale),
      width: Math.max(1, Math.round(box.width * storageScale)),
      height: Math.max(1, Math.round(box.height * storageScale)),
    }]));
  }

  function currentBoxes(frameIndex = index) {
    return { ...selection.clip.frames[frameIndex].boxes, ...scaledPatch(selection.sourceKey + "/" + frameIndex),
      ...scaledPatch(frameKey(frameIndex)) };
  }

  function fetchBox(kind) {
    return currentBoxes()[kind];
  }

  function updateFields() {
    const kind = kindInput.value;
    const box = fetchBox(kind);
    activeInput.checked = Boolean(box);
    for (const [field, input] of Object.entries(fields)) {
      input.value = box?.[field] ?? "";
      input.disabled = !box;
    }
    reset.disabled = !Object.hasOwn(overrides[frameKey()] ?? {}, kind);
  }

  function storeBox(box, restore = false) {
    const key = frameKey();
    const kind = kindInput.value;
    overrides = readStorage();
    const patch = { ...overrides[key] };
    if (restore) delete patch[kind];
    else patch[kind] = box && Object.fromEntries(Object.entries(box).map(([field, value]) => [field, value / storageScale]));
    if (Object.keys(patch).length) overrides[key] = patch;
    else delete overrides[key];
    try {
      localStorage.setItem(storageKey, JSON.stringify(overrides));
      memoryOnly = false;
      status.textContent = "이 브라우저에 저장됨";
    } catch {
      memoryOnly = true;
      status.textContent = "현재 화면에 적용됨";
    }
    updateFields();
    draw();
  }

  function fit(width, height, boxes) {
    const { origin: [ox, oy], width: sw, height: sh } = manifest.canvas;
    const bounds = { left: -ox, top: -oy, right: sw - ox, bottom: sh - oy };
    for (const box of Object.values(boxes)) {
      if (!box) continue;
      bounds.left = Math.min(bounds.left, box.x);
      bounds.top = Math.min(bounds.top, box.y);
      bounds.right = Math.max(bounds.right, box.x + box.width);
      bounds.bottom = Math.max(bounds.bottom, box.y + box.height);
    }
    const spanX = bounds.right - bounds.left;
    const spanY = bounds.bottom - bounds.top;
    const padding = 18;
    const scale = Math.min((width - padding * 2) / spanX, (height - padding * 2) / spanY);
    return { scale, x: (width - spanX * scale) / 2 - bounds.left * scale,
      y: (height - spanY * scale) / 2 - bounds.top * scale };
  }

  function drawImage(image, x, y, width, height) {
    if (image.complete && image.naturalWidth > 0 && !image.hidden) {
      context.drawImage(image, x, y, width, height);
    }
  }

  function draw() {
    if (!editor.open || !selection || !context) return;
    const { width, height } = canvas.getBoundingClientRect();
    if (width <= 36 || height <= 36) return;
    const dpr = window.devicePixelRatio || 1;
    const pixelWidth = Math.round(width * dpr);
    const pixelHeight = Math.round(height * dpr);
    if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
      canvas.width = pixelWidth;
      canvas.height = pixelHeight;
    }
    context.setTransform(pixelWidth / width, 0, 0, pixelHeight / height, 0, 0);
    context.clearRect(0, 0, width, height);
    context.imageSmoothingEnabled = false;
    const boxes = currentBoxes();
    if (gesture?.draft) boxes[kindInput.value] = gesture.draft;
    view = gesture?.view ?? fit(width, height, boxes);
    const { scale, x, y } = view;
    const { origin: [ox, oy], width: sw, height: sh } = manifest.canvas;
    const imageRect = [x - ox * scale, y - oy * scale, sw * scale, sh * scale];
    if (fx.dataset.layer === "behind") drawImage(fx, ...imageRect);
    drawImage(sprite, ...imageRect);
    if (fx.dataset.layer !== "behind") drawImage(fx, ...imageRect);

    const selected = kindInput.value;
    const order = Object.keys(colors).filter(kind => kind !== selected).concat(selected);
    for (const kind of order) {
      const box = boxes[kind];
      if (!box) continue;
      const rect = [x + box.x * scale, y + box.y * scale, box.width * scale, box.height * scale];
      context.fillStyle = colors[kind] + (kind === selected ? "30" : "20");
      context.fillRect(...rect);
      context.strokeStyle = colors[kind];
      context.lineWidth = kind === selected ? 2 : 1;
      context.strokeRect(...rect);
      if (kind === selected) {
        context.fillStyle = colors[kind];
        context.fillRect(rect[0] + rect[2] - handleSize / 2, rect[1] + rect[3] - handleSize / 2, handleSize, handleSize);
      }
    }
    context.strokeStyle = "#ffffff";
    context.lineWidth = 1.5;
    context.beginPath();
    context.moveTo(x - 5, y);
    context.lineTo(x + 5, y);
    context.moveTo(x, y - 5);
    context.lineTo(x, y + 5);
    context.stroke();
  }

  function pointerPosition(event, transform) {
    const points = canvas.getBoundingClientRect();
    return {
      x: (event.clientX - points.left - transform.x) / transform.scale,
      y: (event.clientY - points.top - transform.y) / transform.scale,
    };
  }

  function startGesture(event) {
    if (!view || !event.isPrimary || event.button !== 0) return;
    stop();
    const { x, y } = pointerPosition(event, view);
    const box = fetchBox(kindInput.value);
    let mode = "draw";
    if (box) {
      const tolerance = handleSize / view.scale;
      const right = box.x + box.width;
      const bottom = box.y + box.height;
      if (Math.abs(x - right) <= tolerance && Math.abs(y - bottom) <= tolerance) mode = "resize";
      else if (x >= box.x && x <= right && y >= box.y && y <= bottom) mode = "move";
    }
    gesture = { id: event.pointerId, x, y, box, mode, view };
    canvas.setPointerCapture(event.pointerId);
  }

  function moveGesture(event) {
    if (gesture?.id !== event.pointerId) return;
    const { x, y } = pointerPosition(event, gesture.view);
    const { x: startX, y: startY, box, mode } = gesture;
    const dx = Math.round(x - startX);
    const dy = Math.round(y - startY);
    if (mode === "move") gesture.draft = { ...box, x: box.x + dx, y: box.y + dy };
    else if (mode === "resize") {
      gesture.draft = { ...box, width: Math.max(1, box.width + dx), height: Math.max(1, box.height + dy) };
    } else {
      gesture.draft = { x: Math.round(Math.min(x, startX)), y: Math.round(Math.min(y, startY)),
        width: Math.max(1, Math.abs(dx)), height: Math.max(1, Math.abs(dy)) };
    }
    draw();
  }

  function finishGesture(event) {
    if (gesture?.id !== event.pointerId) return;
    const draft = gesture.draft;
    gesture = undefined;
    if (draft && event.type === "pointerup") storeBox(draft);
    else draw();
  }

  function setOpenState() {
    canvas.hidden = !editor.open;
    stage.toggleAttribute("data-editing", editor.open);
    if (!editor.open || !selection) return;
    if (kindInput.value === "hitbox" && !fetchBox("hitbox")) {
      const active = selection.clip.frames.findIndex((_, i) => currentBoxes(i).hitbox);
      if (active >= 0) jump(active);
    }
    updateFields();
    draw();
  }

  kindInput.addEventListener("change", () => {
    stop();
    gesture = undefined;
    updateFields();
    draw();
  });
  activeInput.addEventListener("change", () => {
    stop();
    const scale = manifest.canvas.width / 48;
    const size = Math.round(12 * scale);
    const defaults = selection.clip.frames[index].boxes[kindInput.value];
    storeBox(activeInput.checked ? defaults ?? { x: -Math.round(6 * scale), y: -size, width: size, height: size } : null);
  });
  const fieldGroup = document.querySelector("#box-fields");
  fieldGroup.addEventListener("focusin", stop);
  fieldGroup.addEventListener("change", () => {
    const box = Object.fromEntries(Object.entries(fields).map(([name, input]) => [name, input.valueAsNumber]));
    if (!Object.values(box).every(Number.isSafeInteger) || box.width <= 0 || box.height <= 0) {
      status.textContent = "정수 좌표와 1 이상의 크기를 입력하세요.";
      return;
    }
    storeBox(box);
  });
  reset.addEventListener("click", () => {
    stop();
    storeBox(null, true);
  });
  editor.addEventListener("toggle", setOpenState);
  canvas.addEventListener("pointerdown", startGesture);
  canvas.addEventListener("pointermove", moveGesture);
  canvas.addEventListener("pointerup", finishGesture);
  canvas.addEventListener("pointercancel", finishGesture);
  canvas.addEventListener("lostpointercapture", finishGesture);
  sprite.addEventListener("load", draw);
  fx.addEventListener("load", draw);
  new ResizeObserver(draw).observe(canvas);

  window.addEventListener("storage", event => {
    if (event.key !== storageKey || !selection) return;
    overrides = readStorage();
    updateFields();
    draw();
  });
  document.querySelector("#box-download").addEventListener("click", () => {
    const exported = structuredClone(manifest);
    overrides = readStorage();
    for (const [role, character] of Object.entries(exported.classes)) {
      for (const [direction, facing] of Object.entries(diagonalFacing)) {
        character.directions[direction] = { ...structuredClone(character.directions[facing.source]), projection: facing };
      }
      for (const [direction, variant] of Object.entries(character.directions)) {
        for (const [action, clip] of Object.entries(variant.actions)) {
          clip.frames.forEach((frame, i) => {
            Object.assign(frame.boxes, scaledPatch([role, spriteDirection(direction), action, i].join("/")),
              scaledPatch([role, direction, action, i].join("/")));
          });
        }
      }
    }
    const url = URL.createObjectURL(new Blob([JSON.stringify(exported, null, 2) + "\n"], { type: "application/json" }));
    const link = document.createElement("a");
    link.href = url;
    link.download = "sprite-collision-" + manifest.canvas.width + "px.json";
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  });

  return {
    setManifest(data) {
      manifest = data;
      const storageWidth = data.collision?.storageCanvasWidth ?? data.canvas.width;
      storageKey = "sprite-lab:boxes-v1:" + storageWidth;
      storageScale = data.canvas.width / storageWidth;
      overrides = readStorage();
    },
    select(role, direction, action, clip, sourceDirection) {
      selection = { key: [role, direction, action].join("/"), sourceKey: [role, sourceDirection, action].join("/"), clip };
      gesture = undefined;
      kindInput.value = [ACTION.ATTACK, ACTION.ULTIMATE, ACTION.WHIRLWIND, ACTION.DASH_ATTACK, ACTION.AIR_ATTACK].includes(action) ? "hitbox" : "body";
      status.textContent = "";
    },
    showFrame(frameIndex) {
      index = frameIndex;
      gesture = undefined;
      if (!editor.open) return;
      updateFields();
      draw();
    },
    open() {
      editor.open = true;
    },
  };
}
