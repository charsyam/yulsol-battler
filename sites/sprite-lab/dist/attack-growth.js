class AttackGrowthPickup {
  landingTime = 220;
  radius = 13;

  constructor(duration, dropCooldown) {
    this.duration = duration;
    this.dropCooldown = dropCooldown;
    this.reset();
  }

  get active() { return this.remaining > 0; }

  reset() {
    this.item = null;
    this.remaining = 0;
    this.dropCooldownRemaining = 0;
  }

  onDamage(player, previousHP, dropPosition) {
    const half = player.maxHP / 2;
    if (this.item || this.dropCooldownRemaining > 0 || !player.hp || previousHP <= half || player.hp > half) return false;
    const point = dropPosition(player);
    this.item = { x: Math.round(point.x), y: Math.round(point.y), age: 0 };
    this.dropCooldownRemaining = this.dropCooldown;
    return true;
  }

  advance(elapsed, player) {
    this.remaining = Math.max(0, this.remaining - elapsed);
    this.dropCooldownRemaining = Math.max(0, this.dropCooldownRemaining - elapsed);
    if (!this.item) return;
    const item = this.item;
    item.age += elapsed;
    if (!player.hp || player.elevation > 1 || item.age < this.landingTime) return;
    if (Math.hypot(item.x - player.x, item.y - player.y) > this.radius) return;
    this.item = null;
    this.remaining = this.duration;
  }

  draw(surface, item = this.item) {
    if (!item) return;
    const { x, y, age } = item;
    const drop = 1 - Math.min(1, age / this.landingTime);
    const top = Math.round(y - 10 - 22 * drop ** 2 - 2 * Math.sin(age / 180));
    surface.save();
    surface.beginPath();
    surface.ellipse(x, y, 11, 5, 0, 0, Math.PI * 2);
    surface.fillStyle = "#c5a3ed45";
    surface.fill();
    surface.beginPath();
    surface.moveTo(x, top - 8);
    surface.lineTo(x + 7, top);
    surface.lineTo(x, top + 8);
    surface.lineTo(x - 7, top);
    surface.closePath();
    surface.fillStyle = "#7758b0";
    surface.fill();
    surface.strokeStyle = "#eed4ff";
    surface.lineWidth = 2;
    surface.stroke();
    surface.fillStyle = "#fff2c7";
    surface.fillRect(x - 1, top - 4, 2, 8);
    surface.fillRect(x - 5, top, 2, 3);
    surface.fillRect(x + 3, top, 2, 3);
    surface.restore();
  }
}
