class StormPickups {
  damage = 12;
  radius = 13;
  landingTime = 250;
  stormDuration = 420;
  dropSpots = [
    { x: 147, y: 96 }, { x: 281, y: 178 }, { x: 173, y: 218 },
    { x: 284, y: 74 }, { x: 58, y: 139 }, { x: 365, y: 196 },
    { x: 426, y: 225 }, { x: 224, y: 250 },
  ];

  constructor(interval) {
    this.interval = interval;
    this.reset();
  }

  reset() {
    this.remaining = this.interval;
    this.cursor = 0;
    this.items = [];
    this.storm = null;
  }

  advance(elapsed, player, fallbackSpots) {
    for (const item of this.items) item.age += elapsed;
    this.remaining -= elapsed;
    while (this.remaining <= 0) {
      this.drop(player, fallbackSpots);
      this.remaining += this.interval;
    }
  }

  drop(player, fallbackSpots) {
    const spots = this.dropSpots;
    const start = this.cursor++ % spots.length;
    const free = point => Math.hypot(point.x - player.x, point.y - player.y) > 30
      && this.items.every(item => Math.hypot(item.x - point.x, item.y - point.y) > 28);
    for (let i = 0; i < spots.length; i += 1) {
      const spot = spots[(start + i) % spots.length];
      if (!free(spot)) continue;
      this.items.push({ ...spot, age: 0 });
      return;
    }
    for (const spot of fallbackSpots) {
      if (!free(spot)) continue;
      this.items.push({ x: spot.x, y: spot.y, age: 0 });
      return;
    }
  }

  collect(player, strike) {
    if (!player.hp || player.elevation > 1) return false;
    const index = this.items.findIndex(item => item.age >= this.landingTime
      && Math.hypot(item.x - player.x, item.y - player.y) <= this.radius);
    if (index < 0) return false;
    const [origin] = this.items.splice(index, 1);
    const targets = strike(origin, this.damage);
    const stride = Math.max(1, Math.ceil(targets.length / 16));
    const bolts = targets.filter((_, index) => index % stride === 0);
    this.storm = { x: origin.x, y: origin.y, bolts, remaining: this.stormDuration };
    return true;
  }

  advanceEffect(elapsed) {
    if (!this.storm) return;
    this.storm.remaining -= elapsed;
    if (this.storm.remaining <= 0) this.storm = null;
  }

  draw(surface, items = this.items) {
    for (const { x, y, age } of items) {
      const landing = Math.min(1, age / this.landingTime);
      const top = Math.round(y - 10 - 29 * (1 - landing) ** 2 - 2 * Math.sin(age / 175));
      surface.save();
      surface.beginPath();
      surface.ellipse(x, y, 12, 6, 0, 0, Math.PI * 2);
      surface.fillStyle = "#86ddfb3d";
      surface.strokeStyle = "#aadffd";
      surface.lineWidth = 1;
      surface.fill();
      surface.stroke();
      surface.fillStyle = "#16436d";
      surface.fillRect(x - 5, top - 3, 10, 9);
      surface.fillRect(x - 3, top - 5, 6, 13);
      surface.fillStyle = "#6ae7ff";
      surface.fillRect(x - 4, top - 2, 8, 7);
      surface.fillRect(x - 2, top - 4, 4, 11);
      surface.fillStyle = "#f1ffff";
      surface.fillRect(x, top - 3, 2, 4);
      surface.fillRect(x - 1, top, 3, 2);
      surface.fillRect(x - 1, top + 2, 1, 3);
      surface.restore();
    }
  }

  drawStorm(surface, width, height, storm = this.storm) {
    if (!storm) return;
    const { x, y, bolts, remaining } = storm;
    const fade = remaining / this.stormDuration;
    const radius = Math.hypot(width, height) * (1 - fade) + 15;
    surface.save();
    surface.globalAlpha = fade * .16;
    surface.fillStyle = "#a0dfff";
    surface.fillRect(0, 0, width, height);
    surface.globalAlpha = fade;
    surface.beginPath();
    surface.ellipse(x, y, radius, radius * .76, 0, 0, Math.PI * 2);
    surface.strokeStyle = "#bdefff";
    surface.lineWidth = 3;
    surface.stroke();
    for (const [index, bolt] of bolts.entries()) {
      const zig = index % 2 ? -1 : 1;
      surface.beginPath();
      surface.moveTo(bolt.x + zig * 8, bolt.y - 55);
      surface.lineTo(bolt.x - zig * 6, bolt.y - 33);
      surface.lineTo(bolt.x + zig * 5, bolt.y - 32);
      surface.lineTo(bolt.x, bolt.y - 5);
      surface.strokeStyle = "#4fbcff";
      surface.lineWidth = 5;
      surface.stroke();
      surface.strokeStyle = "#efffff";
      surface.lineWidth = 2;
      surface.stroke();
    }
    surface.restore();
  }
}
