use super::{Motion, ONLINE_MOVE_SCALE, PLAYER_HP, Role};
use rand::Rng;
use serde::{Deserialize, Serialize, Serializer};

const TICKS_PER_SECOND: u16 = 30;
const MP_PER_SECOND: u16 = 7;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillManaCosts {
    pub(super) ultimate: u16,
    pub(super) super_move: u16,
}

pub const SKILL_MANA_COSTS: SkillManaCosts = SkillManaCosts {
    ultimate: 12,
    super_move: 23,
};

#[derive(Clone, Copy)]
pub(super) struct Attributes {
    strength: u16,
    intelligence: u16,
    luck: u16,
    armor: u16,
    ward: u16,
}

impl Attributes {
    pub(super) fn luck(self) -> u16 {
        self.luck
    }
}

struct RoleProfile {
    attributes: Attributes,
    speed: f32,
    max_mp: u16,
}

impl Role {
    fn profile(self) -> &'static RoleProfile {
        match self {
            Self::Swordsman => &RoleProfile {
                attributes: Attributes {
                    strength: 6,
                    intelligence: 2,
                    luck: 5,
                    armor: 2,
                    ward: 2,
                },
                speed: 82.,
                max_mp: 72,
            },
            Self::Mage => &RoleProfile {
                attributes: Attributes {
                    strength: 2,
                    intelligence: 4,
                    luck: 6,
                    armor: 1,
                    ward: 3,
                },
                speed: 88.,
                max_mp: 112,
            },
            Self::Monk => &RoleProfile {
                attributes: Attributes {
                    strength: 7,
                    intelligence: 2,
                    luck: 8,
                    armor: 2,
                    ward: 1,
                },
                speed: 96.,
                max_mp: 64,
            },
            Self::Archer => &RoleProfile {
                attributes: Attributes {
                    strength: 6,
                    intelligence: 2,
                    luck: 7,
                    armor: 1,
                    ward: 2,
                },
                speed: 92.,
                max_mp: 80,
            },
            Self::Saint => &RoleProfile {
                attributes: Attributes {
                    strength: 5,
                    intelligence: 5,
                    luck: 4,
                    armor: 3,
                    ward: 4,
                },
                speed: 76.,
                max_mp: 96,
            },
            Self::Assassin => &RoleProfile {
                attributes: Attributes {
                    strength: 7,
                    intelligence: 2,
                    luck: 10,
                    armor: 1,
                    ward: 1,
                },
                speed: 106.,
                max_mp: 68,
            },
            Self::Guardian => &RoleProfile {
                attributes: Attributes {
                    strength: 5,
                    intelligence: 2,
                    luck: 3,
                    armor: 5,
                    ward: 3,
                },
                speed: 72.,
                max_mp: 80,
            },
            Self::Summoner => &RoleProfile {
                attributes: Attributes {
                    strength: 2,
                    intelligence: 5,
                    luck: 5,
                    armor: 1,
                    ward: 3,
                },
                speed: 84.,
                max_mp: 120,
            },
        }
    }

    pub(super) fn attributes(self) -> &'static Attributes {
        &self.profile().attributes
    }

    pub fn base_walk_speed(self) -> f32 {
        self.profile().speed * ONLINE_MOVE_SCALE
    }
}

#[derive(Clone, Copy, Default)]
pub struct StatRoll([u8; 8]);

impl StatRoll {
    const POINTS: u8 = 8;
    const LIMIT: u8 = 3;

    pub fn random(rng: &mut impl Rng) -> Self {
        let mut points = [0; 8];
        for _ in 0..Self::POINTS {
            let remaining = points.iter().filter(|&&value| value < Self::LIMIT).count();
            let slot = points
                .iter_mut()
                .filter(|value| **value < Self::LIMIT)
                .nth(rng.random_range(0..remaining))
                .expect("available stat slot");
            *slot += 1;
        }
        Self(points)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        let points: [u8; 8] = bytes.try_into().ok()?;
        (points.iter().all(|&point| point <= Self::LIMIT)
            && points.iter().sum::<u8>() == Self::POINTS)
            .then_some(Self(points))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    fn bonuses(self) -> StatBonuses {
        let [hp, mp, strength, intelligence, luck, speed, armor, ward] = self.0.map(u16::from);
        StatBonuses {
            hp: hp * 5,
            mp: mp * 4,
            speed: speed * 2,
            attributes: Attributes {
                strength,
                intelligence,
                luck,
                armor,
                ward,
            },
        }
    }

    pub(super) fn stats(self, role: Role) -> CharacterStats {
        let bonuses = self.bonuses();
        let profile = role.profile();
        CharacterStats {
            hp: PLAYER_HP + bonuses.hp,
            max_mp: profile.max_mp + bonuses.mp,
            speed: (profile.speed + f32::from(bonuses.speed)) * ONLINE_MOVE_SCALE,
            attributes: Attributes {
                strength: profile.attributes.strength + bonuses.attributes.strength,
                intelligence: profile.attributes.intelligence + bonuses.attributes.intelligence,
                luck: profile.attributes.luck + bonuses.attributes.luck,
                armor: profile.attributes.armor + bonuses.attributes.armor,
                ward: profile.attributes.ward + bonuses.attributes.ward,
            },
        }
    }
}

struct StatBonuses {
    hp: u16,
    mp: u16,
    speed: u16,
    attributes: Attributes,
}

pub(super) struct CharacterStats {
    pub(super) hp: u16,
    max_mp: u16,
    pub(super) speed: f32,
    attributes: Attributes,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StatOverrides {
    hp: Option<u16>,
    mp: Option<u16>,
    strength: Option<u16>,
    intelligence: Option<u16>,
    luck: Option<u16>,
    speed: Option<f32>,
    armor: Option<u16>,
    ward: Option<u16>,
}

impl StatOverrides {
    pub fn valid(self) -> bool {
        self.hp.is_none_or(|hp| (1..=2000).contains(&hp))
            && self.mp.is_none_or(|mp| (1..=1000).contains(&mp))
            && self.strength.is_none_or(|value| value <= 250)
            && self.intelligence.is_none_or(|value| value <= 250)
            && self.luck.is_none_or(|value| value <= 100)
            && self
                .speed
                .is_none_or(|speed| (10. ..=240.).contains(&speed))
            && self.armor.is_none_or(|value| value <= 250)
            && self.ward.is_none_or(|value| value <= 250)
    }
}

impl CharacterStats {
    pub(super) fn multiplied(self, scale: u16) -> Self {
        Self {
            hp: self.hp * scale,
            max_mp: self.max_mp * scale,
            speed: self.speed * f32::from(scale),
            attributes: Attributes {
                strength: self.attributes.strength * scale,
                intelligence: self.attributes.intelligence * scale,
                luck: (self.attributes.luck * scale).min(100),
                armor: self.attributes.armor * scale,
                ward: self.attributes.ward * scale,
            },
        }
    }

    pub(super) fn with_overrides(self, values: StatOverrides) -> Self {
        Self {
            hp: values.hp.unwrap_or(self.hp),
            max_mp: values.mp.unwrap_or(self.max_mp),
            speed: values.speed.unwrap_or(self.speed),
            attributes: Attributes {
                strength: values.strength.unwrap_or(self.attributes.strength),
                intelligence: values.intelligence.unwrap_or(self.attributes.intelligence),
                luck: values.luck.unwrap_or(self.attributes.luck),
                armor: values.armor.unwrap_or(self.attributes.armor),
                ward: values.ward.unwrap_or(self.attributes.ward),
            },
        }
    }
}

#[derive(Serialize)]
pub struct AdminStatValues {
    hp: u16,
    mp: u16,
    strength: u16,
    intelligence: u16,
    luck: u16,
    speed: f32,
    armor: u16,
    ward: u16,
}

impl From<CharacterStats> for AdminStatValues {
    fn from(stats: CharacterStats) -> Self {
        Self {
            hp: stats.hp,
            mp: stats.max_mp,
            strength: stats.attributes.strength,
            intelligence: stats.attributes.intelligence,
            luck: stats.attributes.luck,
            speed: stats.speed,
            armor: stats.attributes.armor,
            ward: stats.attributes.ward,
        }
    }
}

pub struct Character {
    pub name: String,
    pub role: Role,
    pub roll: StatRoll,
    pub overrides: StatOverrides,
}

#[derive(Serialize)]
pub struct CharacterView<'a> {
    name: &'a str,
    role: Role,
}

impl Character {
    pub fn view(&self) -> CharacterView<'_> {
        CharacterView {
            name: &self.name,
            role: self.role,
        }
    }

    pub fn generated_values(&self) -> AdminStatValues {
        self.roll.stats(self.role).into()
    }

    pub fn effective_values(&self) -> AdminStatValues {
        self.roll
            .stats(self.role)
            .with_overrides(self.overrides)
            .into()
    }
}

pub(super) struct PlayerStats {
    pub(super) attributes: Attributes,
    pub(super) roll: StatRoll,
    pub(super) overrides: StatOverrides,
    mana: u16,
    max_mp: u16,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManaView {
    percent: u16,
    can_ultimate: bool,
    can_super: bool,
}

impl Serialize for PlayerStats {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ManaView {
            percent: resource_percent(self.mana, self.max_mp * TICKS_PER_SECOND),
            can_ultimate: self.can_spend(SKILL_MANA_COSTS.ultimate),
            can_super: self.can_spend(SKILL_MANA_COSTS.super_move),
        }
        .serialize(serializer)
    }
}

pub(super) fn resource_percent(current: u16, maximum: u16) -> u16 {
    match current {
        0 => 0,
        n if n >= maximum => 100,
        n => (u32::from(n) * 100 / u32::from(maximum)).clamp(1, 99) as u16,
    }
}

impl PlayerStats {
    pub(super) fn new(roll: StatRoll, overrides: StatOverrides, profile: CharacterStats) -> Self {
        Self {
            attributes: profile.attributes,
            roll,
            overrides,
            mana: profile.max_mp * TICKS_PER_SECOND,
            max_mp: profile.max_mp,
        }
    }

    pub(super) fn change_role(&mut self, profile: CharacterStats) {
        let scaled = u32::from(self.mana) * u32::from(profile.max_mp) / u32::from(self.max_mp);
        self.attributes = profile.attributes;
        self.mana = scaled as u16;
        self.max_mp = profile.max_mp;
    }

    pub(super) fn recover(&mut self) {
        self.mana = (self.mana + MP_PER_SECOND).min(self.max_mp * TICKS_PER_SECOND);
    }

    pub(super) fn restore_mana(&mut self, amount: u16) -> bool {
        let before = self.mana;
        self.mana = self
            .mana
            .saturating_add(amount * TICKS_PER_SECOND)
            .min(self.max_mp * TICKS_PER_SECOND);
        self.mana > before
    }

    pub(super) fn can_spend(&self, cost: u16) -> bool {
        self.mana >= cost * TICKS_PER_SECOND
    }

    pub(super) fn spend(&mut self, cost: u16) -> bool {
        let Some(remaining) = self.mana.checked_sub(cost * TICKS_PER_SECOND) else {
            return false;
        };
        self.mana = remaining;
        true
    }

    #[cfg(test)]
    pub(super) fn mana(&self) -> (u16, u16) {
        (self.mana / TICKS_PER_SECOND, self.max_mp)
    }
}

#[derive(Clone, Copy)]
pub(super) struct AttackDamage {
    base: u16,
    magical: bool,
    critical_chance: f64,
    bonus_percent: u8,
}

impl AttackDamage {
    pub(super) fn ram() -> Self {
        Self {
            base: 8,
            magical: false,
            critical_chance: 0.,
            bonus_percent: 0,
        }
    }
    pub(super) fn team_bonus(self) -> Self {
        Self {
            base: self.base.saturating_mul(5).div_ceil(4),
            ..self
        }
    }
    pub(super) fn spirit(actor: &super::Actor) -> Self {
        Self {
            base: (actor.attributes().intelligence * u16::from(actor.summon_count + 1)).div_ceil(3),
            magical: true,
            critical_chance: 0.,
            bonus_percent: actor.blessing_percent,
        }
    }
    pub(super) fn technique(actor: &super::Actor, tick: u64) -> Self {
        let (role, motion) = (actor.role, actor.motion);
        let attributes = actor.attributes();
        let player = actor.stats.is_some();
        let magical = matches!(role, Role::Mage | Role::Summoner)
            || role == Role::Saint
                && (player || matches!(motion, Motion::Ultimate | Motion::Sanctuary));
        let power = if magical {
            attributes.intelligence
        } else {
            attributes.strength
        };
        let basic = if player {
            power
        } else {
            power.div_ceil(2) + 1 + (tick / 1800).min(10) as u16
        };
        let base = match motion {
            // Rising slash trades burst damage for its advance, lift, and knockback.
            Motion::Ultimate if player && role == Role::Swordsman => (basic * 9 + 2) / 5,
            Motion::Ultimate if player && role == Role::Archer => basic * 2,
            Motion::Ultimate if player && role == Role::Guardian => (basic * 8 + 2) / 5,
            Motion::Ultimate => basic * 3,
            Motion::Whirlwind if player && role == Role::Swordsman => (basic * 3 + 1) / 2,
            Motion::Whirlwind => basic + 3,
            motion if motion.dash_strike() || (role == Role::Swordsman && motion.air_strike()) => {
                basic + 3
            }
            Motion::GravityWell if player => basic * 2,
            Motion::ThunderSlam if player => (basic * 13 + 5) / 10,
            Motion::Sanctuary if player => (basic * 9 + 2) / 5,
            Motion::ArrowRain if player => (basic * 13 + 5) / 10,
            Motion::ShadowDance if player => (basic * 13 + 5) / 10,
            Motion::Aegis if player => (basic * 6 + 2) / 5,
            Motion::SpiritLegion if player => (basic * 14 + 5) / 10,
            motion if motion.is_super() => basic + 8,
            _ => basic,
        };
        Self {
            base,
            magical,
            bonus_percent: if player { actor.blessing_percent } else { 0 },
            critical_chance: if player {
                actor.combat_chances.critical(attributes.luck)
            } else {
                0.
            },
        }
    }

    pub(super) fn encounter(base: u16, motion: Motion) -> Self {
        Self {
            base: base + 1,
            magical: matches!(
                motion,
                Motion::EnemyQuake
                    | Motion::EnemySpores
                    | Motion::EnemyCross
                    | Motion::EnemyVolley
                    | Motion::EnemyRing
                    | Motion::EnemyFaults
                    | Motion::EnemySeal
            ),
            critical_chance: 0.,
            bonus_percent: 0,
        }
    }

    pub(super) fn magical(self) -> bool {
        self.magical
    }

    pub(super) fn resolve(
        self,
        defense: &Attributes,
        evasion: Option<f64>,
        rng: &mut impl Rng,
    ) -> DamageRoll {
        if evasion.is_some_and(|chance| rng.random_bool(chance)) {
            return DamageRoll::Evaded;
        }
        let critical = self.critical_chance > 0. && rng.random_bool(self.critical_chance);
        let power = if critical {
            (self.base * 3).div_ceil(2)
        } else {
            self.base
        };
        let power = ((u32::from(power) * (100 + u32::from(self.bonus_percent)) + 50) / 100)
            .min(u32::from(u16::MAX)) as u16;
        let resistance = if self.magical {
            defense.ward
        } else {
            defense.armor
        };
        DamageRoll::Hit {
            amount: power.saturating_sub(resistance).max(1),
            critical,
        }
    }
}

pub(super) enum DamageRoll {
    Hit { amount: u16, critical: bool },
    Evaded,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};

    #[test]
    fn random_allocations_vary_and_round_trip_with_the_same_budget() {
        let mut rng = StdRng::seed_from_u64(21);
        let rolls: std::collections::BTreeSet<_> = (0..32)
            .map(|_| {
                let roll = StatRoll::random(&mut rng);
                assert_eq!(StatRoll::from_bytes(roll.0.to_vec()).unwrap().0, roll.0);
                roll.0
            })
            .collect();
        assert!(rolls.len() > 20);
        assert!(StatRoll::from_bytes(vec![1; 7]).is_none());
        assert!(StatRoll::from_bytes(vec![8, 0, 0, 0, 0, 0, 0, 0]).is_none());
    }

    #[test]
    fn rolled_power_and_resistance_are_used_by_combat() {
        use super::super::Actor;
        let mut attacker = Actor::with_roll(
            1,
            Role::Mage,
            0.,
            0.,
            StatRoll([1; 8]),
            StatOverrides::default(),
        );
        let defender = Actor::with_roll(
            2,
            Role::Saint,
            0.,
            0.,
            StatRoll([1; 8]),
            StatOverrides::default(),
        );
        let mut rng = StdRng::seed_from_u64(42);
        attacker.motion = Motion::Ultimate;
        let DamageRoll::Hit { amount, critical } =
            AttackDamage::technique(&attacker, 0).resolve(defender.attributes(), None, &mut rng)
        else {
            panic!("defender does not roll for evasion");
        };
        assert_eq!(amount, if critical { 18 } else { 10 });
    }

    #[test]
    fn swordsman_skills_balance_control_and_burst_with_consistent_critical_rounding() {
        let mut rng = StdRng::seed_from_u64(0);
        for (strength, rising, rising_critical, whirlwind, whirlwind_critical) in
            [(6, 9, 15, 7, 12), (9, 14, 22, 12, 19), (30, 52, 79, 43, 66)]
        {
            let mut attacker = super::super::Actor::with_roll(
                1,
                Role::Swordsman,
                0.,
                0.,
                StatRoll::default(),
                StatOverrides {
                    strength: Some(strength),
                    luck: Some(0),
                    ..Default::default()
                },
            );
            for (motion, normal, critical) in [
                (Motion::Ultimate, rising, rising_critical),
                (Motion::Whirlwind, whirlwind, whirlwind_critical),
            ] {
                attacker.motion = motion;
                for (chance, expected) in [(0., normal), (1., critical)] {
                    let mut damage = AttackDamage::technique(&attacker, 0);
                    damage.critical_chance = chance;
                    assert!(!damage.magical());
                    let DamageRoll::Hit { amount, critical } =
                        damage.resolve(Role::Swordsman.attributes(), None, &mut rng)
                    else {
                        panic!("no evasion was requested");
                    };
                    assert_eq!(amount, expected, "strength {strength}, {motion:?}");
                    assert_eq!(critical, chance == 1.);
                }
            }
        }
    }

    #[test]
    fn default_supers_leave_full_health_ordinary_enemies_alive_even_on_critical_hits() {
        let mut rng = StdRng::seed_from_u64(0);
        for role in Role::ALL {
            let mut actor = super::super::Actor::new_player(1, role, 0., 0.);
            actor.motion = role.super_move();
            for target in [Role::Swordsman, Role::Mage, Role::Monk, Role::Saint] {
                for chance in [0., 1.] {
                    let mut damage = AttackDamage::technique(&actor, 0);
                    damage.critical_chance = chance;
                    let DamageRoll::Hit { amount, .. } =
                        damage.resolve(target.attributes(), None, &mut rng)
                    else {
                        panic!("no evasion was requested");
                    };
                    assert!(
                        amount > 1 && amount < 14,
                        "{role:?} vs {target:?}: {amount}"
                    );
                }
            }
        }
    }

    #[test]
    fn class_supers_have_distinct_power_without_changing_enemy_damage() {
        for (role, ultimate, super_move) in [
            (Role::Mage, 12, 8),
            (Role::Monk, 21, 9),
            (Role::Saint, 15, 9),
        ] {
            let mut actor = super::super::Actor::new_player(1, role, 0., 0.);
            actor.motion = Motion::Ultimate;
            assert_eq!(AttackDamage::technique(&actor, 0).base, ultimate);
            actor.motion = role.super_move();
            assert_eq!(AttackDamage::technique(&actor, 0).base, super_move);
        }
        let mut enemy = super::super::Actor::new(1, Role::Swordsman, 0., 0., 60);
        enemy.motion = Motion::Ultimate;
        assert_eq!(AttackDamage::technique(&enemy, 0).base, 12);
        enemy.motion = Motion::Whirlwind;
        assert_eq!(AttackDamage::technique(&enemy, 0).base, 7);
    }

    #[test]
    fn critical_power_precedes_physical_or_magical_resistance() {
        let mut rng = StdRng::seed_from_u64(0);
        for (role, motion, normal, boosted) in [
            (Role::Swordsman, Motion::Attack, 3, 6),
            (Role::Mage, Motion::Ultimate, 8, 14),
        ] {
            let mut attacker = super::super::Actor::new_player(1, role, 0., 0.);
            attacker.motion = motion;
            let attack = AttackDamage::technique(&attacker, 0);
            let mut saw_critical = false;
            let mut saw_normal = false;
            for _ in 0..300 {
                let DamageRoll::Hit { amount, critical } =
                    attack.resolve(Role::Saint.attributes(), None, &mut rng)
                else {
                    panic!("enemy does not roll for evasion");
                };
                assert_eq!(amount, if critical { boosted } else { normal });
                saw_critical |= critical;
                saw_normal |= !critical;
            }
            assert!(saw_critical && saw_normal);
        }
    }
    #[test]
    fn seal_blessing_increases_physical_magic_and_spirit_power_by_five_or_ten_percent() {
        for role in [Role::Swordsman, Role::Mage, Role::Summoner] {
            let mut actor = super::super::Actor::with_roll(
                1,
                role,
                0.,
                0.,
                StatRoll::default(),
                StatOverrides {
                    strength: Some(20),
                    intelligence: Some(20),
                    luck: Some(0),
                    ..Default::default()
                },
            );
            actor.summon_count = 2;
            actor.motion = Motion::Attack;
            let defense = Attributes {
                strength: 0,
                intelligence: 0,
                luck: 0,
                armor: 3,
                ward: 3,
            };
            for (bonus, expected) in [(0, 17), (5, 18), (10, 19)] {
                actor.blessing_percent = bonus;
                let damage = if role == Role::Summoner {
                    AttackDamage::spirit(&actor)
                } else {
                    AttackDamage::technique(&actor, 0)
                };
                let DamageRoll::Hit { amount, critical } =
                    damage.resolve(&defense, None, &mut StdRng::seed_from_u64(0))
                else {
                    panic!("no evasion");
                };
                assert_eq!(amount, expected);
                assert!(!critical);
            }
        }
    }
}
