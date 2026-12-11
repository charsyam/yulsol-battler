use rand::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CombatChances {
    pub critical_per_luck: f64,
    pub critical_cap: f64,
    pub evasion_per_luck: f64,
    pub evasion_cap: f64,
}

impl Default for CombatChances {
    fn default() -> Self {
        Self {
            critical_per_luck: 0.5,
            critical_cap: 15.,
            evasion_per_luck: 0.5,
            evasion_cap: 50.,
        }
    }
}

impl CombatChances {
    pub(super) fn critical(self, luck: u16) -> f64 {
        (f64::from(luck) * self.critical_per_luck).min(self.critical_cap) / 100.
    }

    pub(super) fn evasion(self, luck: u16) -> f64 {
        (f64::from(luck) * self.evasion_per_luck).min(self.evasion_cap) / 100.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DropChances {
    pub survival: f64,
    pub scenario: f64,
    pub elite: f64,
    pub boss: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameTimings {
    #[serde(default = "default_respawn_limit")]
    pub respawn_limit: u16,
    pub respawn_delay_ms: u32,
    pub respawn_protection_ms: u32,
    pub storm_seconds: u32,
    pub wave_seconds: u32,
    pub recovery_seconds: u32,
    pub growth_duration_seconds: u32,
    pub growth_cooldown_seconds: u32,
}

fn default_respawn_limit() -> u16 {
    2
}

impl GameTimings {
    pub(super) fn respawn_ticks(self) -> u64 {
        (u64::from(self.respawn_delay_ms) * 30).div_ceil(1000)
    }

    pub(super) fn protection_ticks(self) -> u64 {
        (u64::from(self.respawn_protection_ms) * 30).div_ceil(1000)
    }

    pub(super) fn storm_ticks(self) -> u64 {
        u64::from(self.storm_seconds) * 30
    }

    pub(super) fn wave_ticks(self) -> u64 {
        u64::from(self.wave_seconds) * 30
    }

    pub(super) fn recovery_ticks(self) -> u64 {
        u64::from(self.recovery_seconds) * 30
    }

    pub(super) fn growth_duration_ticks(self) -> u64 {
        u64::from(self.growth_duration_seconds) * 30
    }

    pub(super) fn growth_cooldown_ticks(self) -> u64 {
        u64::from(self.growth_cooldown_seconds) * 30
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameSettings {
    pub combat: CombatChances,
    pub drops: DropChances,
    pub wave_weights: [u16; 8],
    pub timings: GameTimings,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            combat: CombatChances::default(),
            drops: DropChances {
                survival: 20.,
                scenario: 28.,
                elite: 45.,
                boss: 100.,
            },
            wave_weights: [1, 3, 5, 7, 9, 11, 13, 15],
            timings: GameTimings {
                respawn_limit: default_respawn_limit(),
                respawn_delay_ms: 1500,
                respawn_protection_ms: super::RESPAWN_PROTECTION_MS,
                storm_seconds: 60,
                wave_seconds: 10,
                recovery_seconds: 30,
                growth_duration_seconds: 10,
                growth_cooldown_seconds: 20,
            },
        }
    }
}

impl GameSettings {
    pub fn valid(self) -> bool {
        let combat = self.combat;
        let drops = self.drops;
        let timings = self.timings;
        [
            combat.critical_per_luck,
            combat.critical_cap,
            combat.evasion_per_luck,
            combat.evasion_cap,
            drops.survival,
            drops.scenario,
            drops.elite,
            drops.boss,
        ]
        .into_iter()
        .all(|chance| (0. ..=100.).contains(&chance))
            && self.wave_weights[0] > 0
            && self.wave_weights.iter().all(|&weight| weight <= 1000)
            && timings.respawn_limit <= 100
            && timings.respawn_delay_ms <= 60_000
            && timings.respawn_protection_ms <= 10_000
            && (1..=3600).contains(&timings.storm_seconds)
            && (1..=300).contains(&timings.wave_seconds)
            && (1..=3600).contains(&timings.recovery_seconds)
            && (1..=300).contains(&timings.growth_duration_seconds)
            && timings.growth_cooldown_seconds <= 3600
    }

    pub(super) fn reinforcement_count(self, wave: u32, boss: bool, rng: &mut impl Rng) -> usize {
        let extra = usize::from(boss);
        let max = (wave / 4).min(7 - extra as u32) as usize;
        if max == 0 {
            return 3 + extra;
        }
        let weights = &self.wave_weights[..=max];
        let mut roll = rng.random_range(0..weights.iter().copied().sum());
        for (index, &weight) in weights.iter().enumerate() {
            if roll < weight {
                return 3 + index + extra;
            }
            roll -= weight;
        }
        unreachable!("validated wave weights have a positive total")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_critical_rate_uses_half_luck_with_a_fifteen_percent_cap() {
        let combat = GameSettings::default().combat;
        assert_eq!(combat.critical(0), 0.);
        assert_eq!(combat.critical(5), 0.025);
        assert_eq!(combat.critical(30), 0.15);
        assert_eq!(combat.critical(100), 0.15);
        assert_eq!(combat.evasion(5), 0.025);
        assert_eq!(combat.evasion(100), 0.50);
    }

    #[test]
    fn settings_reject_invalid_timer_probability_and_wave_values() {
        let default = GameSettings::default();
        assert!(default.valid());
        let mut changed = default;
        changed.timings.wave_seconds = 0;
        assert!(!changed.valid());
        changed = default;
        changed.drops.boss = 101.;
        assert!(!changed.valid());
        changed = default;
        changed.wave_weights[0] = 0;
        assert!(!changed.valid());
        changed = default;
        changed.timings.respawn_limit = 0;
        assert!(changed.valid());
        changed.timings.respawn_limit = 101;
        assert!(!changed.valid());
    }

    #[test]
    fn existing_settings_without_a_respawn_limit_default_to_two() {
        let mut settings = serde_json::to_value(GameSettings::default()).unwrap();
        settings["timings"]
            .as_object_mut()
            .unwrap()
            .remove("respawnLimit");
        let settings: GameSettings = serde_json::from_value(settings).unwrap();
        assert_eq!(settings.timings.respawn_limit, 2);
    }
}
