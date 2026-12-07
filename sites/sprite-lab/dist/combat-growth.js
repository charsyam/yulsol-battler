class CombatGrowth {
  defeatsPerRank = 5;
  gain = { hp: 5, mp: 3, str: .25, int: .25, luck: .25, speed: .5, armor: .15, ward: .15 };
  reinforcementGain = { hp: 1, str: .15, int: .15, armor: .06, ward: .06 };

  rank(defeats) { return Math.floor(defeats / this.defeatsPerRank); }
  toNextRank(defeats) { return this.defeatsPerRank - defeats % this.defeatsPerRank; }

  stats(base, rank) {
    const stats = this.grow(base, rank, this.gain);
    stats.luck = Math.min(40, stats.luck);
    return stats;
  }

  reinforcementStats(base, wave) { return this.grow(base, wave, this.reinforcementGain); }

  reinforcementCount(wave, boss, weights) {
    const extra = Number(boss);
    const available = weights.slice(0, 1 + Math.min(7 - extra, Math.floor(wave / 4)));
    let roll = Math.floor(Math.random() * available.reduce((total, weight) => total + weight, 0));
    for (const [index, weight] of available.entries()) {
      if (roll < weight) return 3 + index + extra;
      roll -= weight;
    }
    return 3 + extra;
  }

  grow(base, step, gains) {
    const stats = { ...base };
    for (const [stat, gain] of Object.entries(gains)) stats[stat] = base[stat] + step * gain;
    return stats;
  }
}

const combatGrowth = new CombatGrowth();
