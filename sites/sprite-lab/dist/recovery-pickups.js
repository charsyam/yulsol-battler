class RecoveryPickups {
  defeatsPerDrop = 5;
  amount = 18;
  radius = 13;
  landingTime = 220;

  constructor() { this.reset(); }

  reset() {
    this.defeats = 0;
    this.items = [];
  }

  enemyDefeated(enemy) {
    if (enemy.encounter) return false;
    this.defeats += 1;
    if (this.defeats % this.defeatsPerDrop !== 0) return false;
    this.items.push({ x: Math.round(enemy.x), y: Math.round(enemy.y), age: 0 });
    return true;
  }

  update(elapsed, player, heal) {
    for (const item of this.items) item.age += elapsed;
    if (!player.hp || player.hp >= player.maxHP || player.elevation > 1) return false;
    const index = this.items.findIndex(item => item.age >= this.landingTime
      && Math.hypot(item.x - player.x, item.y - player.y) <= this.radius);
    if (index < 0 || !heal(player, this.amount)) return false;
    this.items.splice(index, 1);
    return true;
  }

  draw(surface) {
    surface.save();
    for (const { x, y, age } of this.items) {
      const drop = 1 - Math.min(1, age / this.landingTime);
      const top = Math.round(y - 11 - 13 * drop ** 2 - Math.sin(age / 170));
      surface.fillStyle = "#324a37";
      surface.fillRect(x - 7, y - 2, 15, 4);
      surface.fillStyle = "#632f37";
      surface.fillRect(x - 5, top - 1, 11, 10);
      surface.fillRect(x - 3, top - 5, 7, 15);
      surface.fillStyle = "#df777b";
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
