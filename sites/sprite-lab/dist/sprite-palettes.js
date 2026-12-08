const OUTFIT_COLORS = Object.freeze({
  original: { title: "원본" },
  teal: { title: "청록", tone: [48, 174, 166] },
  plum: { title: "자주", tone: [186, 69, 145] },
  moss: { title: "초록", tone: [114, 161, 67] },
  ochre: { title: "황토", tone: [209, 128, 48] },
  blue: { title: "남색", tone: [67, 111, 204] },
  red: { title: "적갈색", tone: [199, 70, 65] },
});

const TRIM_COLORS = Object.freeze({
  original: { title: "원본" },
  silver: { title: "은색", tone: [185, 193, 201] },
  copper: { title: "구리색", tone: [196, 110, 77] },
  frost: { title: "하늘색", tone: [127, 201, 245] },
  gold: { title: "금색", tone: [232, 181, 65] },
});

const defaultPalette = Object.freeze({ outfit: "original", trim: "original" });
const enemyPalettes = [
  { outfit: "teal", trim: "silver" }, { outfit: "plum", trim: "copper" },
  { outfit: "moss", trim: "gold" }, { outfit: "ochre", trim: "frost" },
  { outfit: "blue", trim: "gold" }, { outfit: "red", trim: "silver" },
];

const outfitPixels = {
  assassin: (r,g,b) => r > g * 1.2 && r > b * 1.05,
  guardian: (r,g,b) => b > r * 1.2 && b > g * 1.1,
  summoner: (r,g,b) => g > r * 1.2 && b > r * 1.2,
  archer: (r,g,b) => g > r * 1.1 && g > b * 1.15,
  swordsman: (r, g, b) => r - g > 11 && r - b > 6 && g - b < 19 && r < 225,
  mage: (r, g, b) => b - g > 12 && b >= r - 4 && r - g > 5,
  monk: (r, g, b) => r > 34 && r < 214 && g >= r - 13 && g - b > 14,
  saint: (r, g, b) => b - r > 19 && g - r > 4 && b >= g - 3 && g > 37,
};

function gray(r, g, b) { return r * .22 + g * .67 + b * .11; }

class SpritePalettes {
  storageKey = "sprite-lab:palettes-v1";
  layerCache = new WeakMap();
  images = new Map();
  cacheLimit = 144;

  constructor() { this.choices = this.read(); }

  read() {
    try {
      const values = JSON.parse(localStorage.getItem(this.storageKey) ?? "{}");
      if (values && typeof values === "object" && !Array.isArray(values)) return values;
    } catch { /* Color settings can still be changed for the current page. */ }
    return {};
  }

  player(role) {
    const saved = this.choices[role];
    return {
      outfit: Object.hasOwn(OUTFIT_COLORS, saved?.outfit) ? saved.outfit : defaultPalette.outfit,
      trim: Object.hasOwn(TRIM_COLORS, saved?.trim) ? saved.trim : defaultPalette.trim,
    };
  }

  save(role, palette) {
    this.choices = { ...this.choices, ...this.read(), [role]: palette };
    try { localStorage.setItem(this.storageKey, JSON.stringify(this.choices)); }
    catch { /* Keep the selected colors in memory when storage is unavailable. */ }
  }

  enemy(index, wave, playerPalette) {
    const offset = (index + wave) % enemyPalettes.length;
    const palette = enemyPalettes[offset];
    return this.same(palette, playerPalette) ? enemyPalettes[(offset + 1) % enemyPalettes.length] : palette;
  }

  same(first, second) { return first.outfit === second.outfit && first.trim === second.trim; }
  isOriginal(palette) { return palette.outfit === "original" && palette.trim === "original"; }

  layers(image, role) {
    if (this.layerCache.has(image)) return this.layerCache.get(image);
    const canvas = document.createElement("canvas");
    canvas.width = image.naturalWidth || image.width;
    canvas.height = image.naturalHeight || image.height;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(image, 0, 0);
    const source = ctx.getImageData(0, 0, canvas.width, canvas.height);
    const outfit = [];
    const trim = [];
    const isOutfit = outfitPixels[role];
    const pixels = source.data;
    for (let i = 0; i < pixels.length; i += 4) {
      if (!pixels[i + 3]) continue;
      const r = pixels[i];
      const g = pixels[i + 1];
      const b = pixels[i + 2];
      if (r >= 108 && r - g > 12 && g - b > 24 && g - b >= .5 * (r - b)) trim.push(i);
      else if (isOutfit(r, g, b)) outfit.push(i);
    }
    const layers = { source, outfit: Uint32Array.from(outfit), trim: Uint32Array.from(trim) };
    this.layerCache.set(image, layers);
    return layers;
  }

  colorize(pixels, layer, tone) {
    if (!tone) return;
    const neutral = gray(...tone);
    for (const i of layer) {
      const light = gray(pixels[i], pixels[i + 1], pixels[i + 2]);
      const strength = Math.min(1, (light + 25) / 85, (270 - light) / 94);
      for (let channel = 0; channel < 3; channel += 1) pixels[i + channel] = light + (tone[channel] - neutral) * strength;
    }
  }

  bitmap(path, image, role, palette = defaultPalette) {
    if (this.isOriginal(palette)) return image;
    const key = [path, role, palette.outfit, palette.trim].join("/");
    const cached = this.images.get(key);
    if (cached) {
      this.images.delete(key);
      this.images.set(key, cached);
      return cached;
    }
    const { source, outfit, trim } = this.layers(image, role);
    const pixels = new Uint8ClampedArray(source.data);
    this.colorize(pixels, outfit, OUTFIT_COLORS[palette.outfit].tone);
    this.colorize(pixels, trim, TRIM_COLORS[palette.trim].tone);
    const canvas = document.createElement("canvas");
    canvas.width = source.width;
    canvas.height = source.height;
    canvas.getContext("2d").putImageData(new ImageData(pixels, source.width, source.height), 0, 0);
    if (this.images.size >= this.cacheLimit) this.images.delete(this.images.keys().next().value);
    this.images.set(key, canvas);
    return canvas;
  }
}

const spritePalettes = new SpritePalettes();

function palettePicker(container, onChange) {
  const outfit = container.querySelector("[data-outfit-color]");
  const trim = container.querySelector("[data-trim-color]");
  for (const [select, colors] of [[outfit, OUTFIT_COLORS], [trim, TRIM_COLORS]]) {
    select.replaceChildren(...Object.entries(colors).map(([id, color]) => new Option(color.title, id)));
    select.addEventListener("change", () => onChange({ outfit: outfit.value, trim: trim.value }));
  }
  return { select: palette => { outfit.value = palette.outfit; trim.value = palette.trim; } };
}
