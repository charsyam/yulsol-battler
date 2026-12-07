const potionKinds = Object.freeze({
  health: { name: "회복 물약", resource: "HP", amount: 8, bottle: "#632f37", liquid: "#df777b" },
  mana: { name: "마나 물약", resource: "MP", amount: 20, bottle: "#234871", liquid: "#65b4f5" },
});
const potionSlotKinds = ["health", "mana"];

class RecoveryPickups {
  radius = 13;
  landingTime = 7 * 1000 / 30;
  lifetime = 45000;

  constructor() { this.reset(); }

  reset() {
    this.items = [];
    this.dropIndex = 0;
  }

  enemyDefeated(enemy, rates) {
    const chance = enemy.encounter === ENCOUNTER.BOSS ? rates.boss
      : enemy.encounter === ENCOUNTER.ELITE ? rates.elite : rates.survival;
    if (Math.random() * 100 >= chance) return;
    this.dropIndex = (this.dropIndex + 1) % 3;
    this.items.push({ x: Math.round(enemy.x), y: Math.round(enemy.y), age: 0,
      kind: this.dropIndex === 0 ? "mana" : "health" });
  }

  update(elapsed, player, onPickup) {
    if (!this.items.length) return false;
    const count = this.items.length;
    this.items = this.items.filter(item => {
      item.age += elapsed;
      if (item.age >= this.lifetime) return false;
      if (item.age < this.landingTime || !player.hp || player.elevation > 1
        || Math.hypot(item.x - player.x, item.y - player.y) > this.radius) return true;
      return !onPickup(item.kind);
    });
    return this.items.length !== count;
  }

  draw(surface, items = this.items) {
    if (!items.length) return;
    surface.save();
    for (const item of items) {
      const { age } = item;
      const x = Math.round(item.x);
      const y = Math.round(item.y);
      const palette = potionKinds[item.kind] ?? potionKinds.health;
      const drop = 1 - Math.min(1, age / this.landingTime);
      const top = Math.round(y - 11 - 13 * drop ** 2 - Math.sin(age / 170));
      surface.fillStyle = "#324a37";
      surface.fillRect(x - 7, y - 2, 15, 4);
      surface.fillStyle = palette.bottle;
      surface.fillRect(x - 5, top - 1, 11, 10);
      surface.fillRect(x - 3, top - 5, 7, 15);
      surface.fillStyle = palette.liquid;
      surface.fillRect(x - 4, top, 9, 8);
      surface.fillStyle = "#ffdcae";
      surface.fillRect(x - 2, top - 4, 5, 3);
      surface.fillStyle = "#fff6df";
      surface.fillRect(x - 2, top + 3, 5, 1);
      surface.fillRect(x, top + 1, 1, 5);
    }
    surface.restore();
  }
}
