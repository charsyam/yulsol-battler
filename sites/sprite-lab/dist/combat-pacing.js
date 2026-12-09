class CombatPacing {
  animationStretch = 1.15;
  enemyMoveScale = .84;
  regularEnemySpeed = 40;
  spawnDelay = 700;
  spawnStagger = 270;
  regularAttackDelay = 980;
  attackStagger = 170;
  stormDropInterval = 60000;
  comboFollowSpeed = .9;
  comboLinkDelay = 100;
  comboInputWindow = 800;
  mobileComboInterval = 4 * 1000 / 30;
  encounterRecovery = 1000;
  launchCooldown = 1500;
  attackGrowthDuration = 10000;
  attackGrowthDropCooldown = 20000;

  animationTime(milliseconds) { return milliseconds / this.animationStretch; }
  realTime(animationMilliseconds) { return animationMilliseconds * this.animationStretch; }

  enemyMoveSpeed(enemy) {
    return (enemy.encounter?.speed ?? this.regularEnemySpeed) * this.enemyMoveScale;
  }

  enemySpawnDelay(index) { return this.realTime(this.spawnDelay + index * this.spawnStagger); }

  enemyAttackDelay(enemy, index) {
    return this.realTime(enemy.encounter?.rest ?? (this.regularAttackDelay + index * this.attackStagger));
  }
}

const combatPacing = new CombatPacing();
