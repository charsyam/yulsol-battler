use crate::assets::{Assets, Frame, Mask, Rect};
use rand::{Rng, SeedableRng, rngs::StdRng};
use serde::{Deserialize, Serialize, Serializer};
use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4},
    ops::RangeInclusive,
};

mod arena;
mod combat;
mod companion;
mod encounters;
mod fortress;
mod hazards;
mod power_pickups;
mod scenario;
mod score;
mod settings;
mod stats;
mod surge;
mod survival_ai;
mod terrain_height;
pub use arena::ArenaLayout;
use arena::{
    Arena, ENEMY_SPAWNS, PRACTICE_TARGETS, RECOVERY_SPOT, REINFORCEMENT_SPAWNS, SPAWN,
    spawn_position,
};
use encounters::{Encounter, Threat};
use power_pickups::{Inventory, Potion, PowerPickups};
use scenario::{MONSTER_OFFSETS, Scenario, Transition};
pub use scenario::{RoomMode, ScenarioId};
pub use score::BestRecord;
use score::CombatScore;
use settings::CombatChances;
pub use settings::GameSettings;
pub use stats::{AdminStatValues, Character, SKILL_MANA_COSTS, StatOverrides, StatRoll};
use stats::{AttackDamage, Attributes, DamageRoll, PlayerStats, resource_percent};
pub use surge::MULTIPLIER as SURGE_MULTIPLIER;
use surge::Surge;

pub const STEP: f32 = 1000.0 / 30.0;
const ATTACK_HEIGHT: f32 = 16.;
const RESPAWN_PROTECTION_MS: u32 = 5000;
const ONLINE_MOVE_SCALE: f32 = 0.90;
const PLAYER_BASIC_REACH_SCALE: f32 = 1.45;
const PLAYER_ATTACK_RANGE_SCALE: f32 = 0.85;
pub const MAX_PLAYERS: usize = 8;
const MAX_ENEMIES: usize = 90;
pub const MAP_WIDTH: u16 = 480;
pub const MAP_HEIGHT: u16 = 288;
const FIELD_SIDE_MARGIN: f32 = 18.;
const FIELD_TOP: f32 = 48.;
const FIELD_BOTTOM_MARGIN: f32 = 15.;
const BODY: Rect = Rect {
    x: -8.,
    y: -5.,
    width: 16.,
    height: 11.,
};
const WALK_X: RangeInclusive<f32> =
    FIELD_SIDE_MARGIN - BODY.x..=MAP_WIDTH as f32 - FIELD_SIDE_MARGIN - BODY.x - BODY.width;
const WALK_Y: RangeInclusive<f32> =
    FIELD_TOP - BODY.y..=MAP_HEIGHT as f32 - FIELD_BOTTOM_MARGIN - BODY.y - BODY.height;
const PLAYER_HP: u16 = 200;
const PLAYER_STAGGER_INTERVAL: u64 = 22;
const SUPER_IMPULSE: f32 = 14.;
pub const ROLL_FRAMES: [u16; 4] = [55, 55, 56, 110];
const ROLL_TRAVEL_MS: f32 = (55. + 55. + 56.) * 1.15;
const ROLL_SPEED: f32 = 5.2;
const JUMP_SPEED: f32 = 2.;
const JUMP_MS: f32 = 455.;
pub(crate) const AIR_OPENER_FRAMES: [u16; 4] = [20, 34, 16, 12];
pub(crate) const COMBO_FOLLOW_FRAMES: [u16; 4] = [22, 38, 18, 13];
pub(crate) const COMBO_FOLLOW_SPEED: f32 = 0.9;
const AIR_BOLT_FLIGHT: f32 = 18.;
const COMBO_BOLT_SPEED: f32 = 440.;
const COMBO_LINK_TICKS: u64 = 3;
const COMBO_INPUT_TICKS: u64 = 24;
pub(crate) const LASER_CANNON_FRAMES: [u16; 8] = [65, 70, 75, 75, 95, 95, 90, 100];
pub(crate) const RISING_SLASH_TIME_SCALE: f32 = 1.5;
pub(crate) const RISING_SLASH_FRAMES: [u16; 4] = [60, 100, 140, 120];
const LIFT_MS: f32 = 365. * 1.15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Swordsman,
    Mage,
    Monk,
    Saint,
    Archer,
    Assassin,
    Guardian,
    Summoner,
}

impl Role {
    pub const ALL: [Self; 8] = [
        Self::Swordsman,
        Self::Mage,
        Self::Monk,
        Self::Saint,
        Self::Archer,
        Self::Assassin,
        Self::Guardian,
        Self::Summoner,
    ];
    pub fn super_move(self) -> Motion {
        match self {
            Self::Swordsman => Motion::Whirlwind,
            Self::Mage => Motion::GravityWell,
            Self::Monk => Motion::ThunderSlam,
            Self::Saint => Motion::Sanctuary,
            Self::Archer => Motion::ArrowRain,
            Self::Assassin => Motion::ShadowDance,
            Self::Guardian => Motion::Aegis,
            Self::Summoner => Motion::SpiritLegion,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    North,
    Northeast,
    East,
    Southeast,
    South,
    Southwest,
    West,
    Northwest,
}

impl Direction {
    const ALL: [Self; 8] = [
        Self::East,
        Self::Southeast,
        Self::South,
        Self::Southwest,
        Self::West,
        Self::Northwest,
        Self::North,
        Self::Northeast,
    ];

    fn toward(x: f32, y: f32) -> Self {
        let index = (y.atan2(x) / FRAC_PI_4).round() as i32;
        Self::ALL[index.rem_euclid(8) as usize]
    }

    fn vector(self) -> (f32, f32) {
        let d = FRAC_1_SQRT_2;
        match self {
            Self::North => (0., -1.),
            Self::Northeast => (d, -d),
            Self::East => (1., 0.),
            Self::Southeast => (d, d),
            Self::South => (0., 1.),
            Self::Southwest => (-d, d),
            Self::West => (-1., 0.),
            Self::Northwest => (-d, -d),
        }
    }

    pub fn source(self) -> Self {
        match self {
            Self::Northeast | Self::Northwest => Self::North,
            Self::Southeast | Self::Southwest => Self::South,
            cardinal => cardinal,
        }
    }

    fn angle(self) -> f32 {
        match self {
            Self::Northeast | Self::Southwest => FRAC_PI_4,
            Self::Northwest | Self::Southeast => -FRAC_PI_4,
            _ => 0.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Motion {
    Idle,
    Walk,
    Dash,
    Roll,
    Jump,
    Attack,
    AttackVertical,
    AttackLift,
    Launch,
    Ultimate,
    Whirlwind,
    GravityWell,
    ThunderSlam,
    Sanctuary,
    ArrowRain,
    ShadowDance,
    Aegis,
    SpiritLegion,
    DashAttack,
    DashVertical,
    DashLift,
    AirAttack,
    AirVertical,
    AirFinish,
    EnemyCleave,
    EnemyCharge,
    EnemyQuake,
    EnemySpores,
    EnemyBurrow,
    EnemyVolley,
    EnemyCross,
    EnemySweep,
    EnemyRing,
    EnemyFaults,
    EnemySeal,
    Hit,
    Knockback,
    Down,
}

impl Motion {
    fn looping(self) -> bool {
        matches!(self, Self::Idle | Self::Walk)
    }
    fn attack(self) -> bool {
        self.basic_attack()
            || matches!(self, Self::Launch | Self::Ultimate | Self::Whirlwind)
            || self.ground_super().is_some()
            || self.warning().is_some()
    }

    fn basic_attack(self) -> bool {
        matches!(self, Self::Attack | Self::AttackVertical | Self::AttackLift)
            || self.dash_strike()
            || self.air_strike()
    }
    fn rush(self) -> bool {
        self == Self::Dash || self.dash_strike()
    }

    fn dash_strike(self) -> bool {
        matches!(self, Self::DashAttack | Self::DashVertical | Self::DashLift)
    }

    fn air_strike(self) -> bool {
        matches!(self, Self::AirAttack | Self::AirVertical | Self::AirFinish)
    }

    fn combo_next(self) -> Option<Self> {
        match self {
            Self::Attack => Some(Self::AttackVertical),
            Self::AttackVertical => Some(Self::AttackLift),
            Self::DashAttack => Some(Self::DashVertical),
            Self::DashVertical => Some(Self::DashLift),
            Self::AirAttack => Some(Self::AirVertical),
            Self::AirVertical => Some(Self::AirFinish),
            _ => None,
        }
    }

    fn ground_radius_scale(self, pose: usize) -> f32 {
        if self == Self::ThunderSlam {
            match pose {
                0..=5 => 1.,
                6..=7 => 1.3,
                _ => 1.6,
            }
        } else {
            1.
        }
    }

    fn lifts(self) -> bool {
        matches!(self, Self::AttackLift | Self::DashLift | Self::Launch)
    }

    fn projectile(self, role: Role) -> bool {
        (matches!(role, Role::Mage | Role::Summoner)
            && (matches!(self, Self::Attack | Self::AttackVertical | Self::AttackLift)
                || self.air_strike()))
            || (role == Role::Archer && (self.basic_attack() || self == Self::Launch))
    }

    fn can_escape(self) -> bool {
        self.looping() || matches!(self, Self::Hit | Self::Knockback)
    }

    fn is_super(self) -> bool {
        matches!(
            self,
            Self::Whirlwind
                | Self::GravityWell
                | Self::ThunderSlam
                | Self::Sanctuary
                | Self::ArrowRain
                | Self::ShadowDance
                | Self::Aegis
                | Self::SpiritLegion
        )
    }

    pub fn ground_super(self) -> Option<GroundSuper> {
        // Source sprite poses and timing match the three GroundSuperAction implementations.
        let (rx, ry, strike, fade, frames): (f32, f32, usize, usize, &'static [(usize, u16)]) =
            match self {
                Self::ShadowDance => (
                    52.,
                    35.,
                    3,
                    8,
                    &[
                        (0, 55),
                        (1, 55),
                        (2, 60),
                        (4, 65),
                        (5, 65),
                        (6, 65),
                        (4, 65),
                        (6, 65),
                        (7, 80),
                        (0, 100),
                    ][..],
                ),
                Self::Aegis => (
                    72.,
                    48.,
                    4,
                    7,
                    &[
                        (0, 75),
                        (1, 80),
                        (2, 80),
                        (3, 85),
                        (4, 80),
                        (5, 80),
                        (6, 80),
                        (7, 85),
                        (7, 90),
                        (0, 100),
                    ][..],
                ),
                Self::SpiritLegion => (
                    48.,
                    32.,
                    4,
                    6,
                    &[
                        (0, 75),
                        (1, 80),
                        (2, 80),
                        (3, 85),
                        (4, 80),
                        (5, 85),
                        (6, 85),
                        (7, 85),
                        (7, 90),
                        (0, 100),
                    ][..],
                ),
                Self::GravityWell => (
                    57.6,
                    38.4,
                    6,
                    8,
                    &[
                        (0, 60),
                        (1, 65),
                        (2, 80),
                        (3, 80),
                        (4, 85),
                        (4, 85),
                        (5, 70),
                        (5, 65),
                        (6, 65),
                        (6, 65),
                        (7, 75),
                        (0, 90),
                    ],
                ),
                Self::ThunderSlam => (
                    57.6,
                    38.4,
                    4,
                    10,
                    &[
                        (0, 75),
                        (1, 80),
                        (2, 85),
                        (3, 90),
                        (5, 70),
                        (5, 70),
                        (5, 85),
                        (6, 85),
                        (6, 100),
                        (6, 100),
                        (7, 120),
                        (0, 160),
                    ],
                ),
                Self::ArrowRain => (
                    90.,
                    55.,
                    4,
                    9,
                    &[
                        (0, 75),
                        (1, 80),
                        (2, 85),
                        (3, 90),
                        (4, 85),
                        (5, 85),
                        (5, 85),
                        (6, 85),
                        (6, 85),
                        (7, 85),
                        (7, 90),
                        (0, 100),
                    ],
                ),
                Self::Sanctuary => (
                    56.,
                    40.,
                    4,
                    7,
                    &[
                        (0, 75),
                        (1, 80),
                        (2, 80),
                        (3, 85),
                        (4, 80),
                        (5, 70),
                        (5, 65),
                        (6, 65),
                        (6, 65),
                        (7, 75),
                        (7, 80),
                        (0, 90),
                    ],
                ),
                _ => return None,
            };
        Some(GroundSuper {
            rx,
            ry,
            strike,
            fade,
            frames,
            beam_length: if self == Self::GravityWell { 92.16 } else { 0. },
            beam_y_length: if self == Self::GravityWell { 61.44 } else { 0. },
            beam_half_width: if self == Self::GravityWell { 12. } else { 0. },
        })
    }
}

pub struct GroundSuper {
    pub rx: f32,
    pub ry: f32,
    pub strike: usize,
    pub fade: usize,
    pub frames: &'static [(usize, u16)],
    pub beam_length: f32,
    pub beam_y_length: f32,
    pub beam_half_width: f32,
}

impl GroundSuper {
    fn contains_circle(&self, dx: f32, dy: f32) -> bool {
        (dx / self.rx).powi(2) + (dy / self.ry).powi(2) <= 1.
    }

    fn contains(&self, dx: f32, dy: f32) -> bool {
        self.contains_circle(dx, dy)
            || (self.beam_length > 0.
                && ((dx.abs() <= self.beam_length && dy.abs() <= self.beam_half_width)
                    || (dy.abs() <= self.beam_y_length && dx.abs() <= self.beam_half_width)))
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Dash,
    Roll,
    Jump,
    Attack,
    Launch,
    Ultimate,
    #[serde(alias = "whirlwind")]
    Super,
    Transform,
}

#[derive(Clone, Copy)]
enum Impact {
    Normal(Direction),
    Storm(Direction),
    Seal(Direction),
    Super {
        origin: [f32; 2],
        facing: Direction,
    },
    Technique {
        direction: Direction,
        chain: Option<(u32, u32)>,
        basic: bool,
        lift: bool,
        shove: Option<f32>,
    },
}

#[derive(Clone, Copy)]
struct Combo {
    serial: u32,
    motion: Motion,
    heading: Direction,
    follow_at: Option<u64>,
    expires_at: Option<u64>,
    requested: bool,
    flying: bool,
    finished: bool,
}

impl Combo {
    fn confirm(&mut self, tick: u64) {
        if self.motion.combo_next().is_some() {
            self.follow_at.get_or_insert(tick + COMBO_LINK_TICKS);
            self.expires_at.get_or_insert(tick + COMBO_INPUT_TICKS);
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Input {
        seq: u32,
        direction: Option<Direction>,
        action: Option<Action>,
    },
    Role {
        role: Role,
    },
    UseItem {
        seq: u32,
        slot: u8,
    },
    Respawn,
    Companion {
        summon: bool,
    },
    Chat {
        text: String,
    },
}

#[derive(Clone, Serialize)]
struct Bubble {
    text: String,
    until: u64,
}

#[derive(Serialize)]
struct SanctuaryHeal {
    tick: u64,
}

#[derive(Clone, Copy, Default, Serialize)]
struct PvpScore {
    knockouts: u32,
    defeats: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum CombatEffect {
    Critical,
    Evade,
}

#[derive(Serialize)]
struct CombatNotice {
    tick: u64,
    effect: CombatEffect,
}

enum ContactResult {
    Blocked,
    Evaded,
    Hit { critical: bool },
}

fn is_zero<T: Default + PartialEq>(value: &T) -> bool {
    value == &T::default()
}

#[derive(Serialize)]
struct TeamHit {
    tick: u64,
    opener: u32,
    finisher: u32,
}

#[derive(Serialize)]
#[serde(remote = "Self", rename_all = "camelCase")]
pub struct Actor {
    id: u32,
    #[serde(skip)]
    account_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    role: Role,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    npc: bool,
    #[serde(skip_serializing_if = "is_zero")]
    blessing_percent: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    terrain_effect: Option<hazards::HazardKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    terrain_speed_scale: Option<f32>,
    #[serde(skip)]
    hazard_ticks: u8,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    path_hint: Option<[f32; 2]>,
    // Player gauges use percentages. Enemy hit points are part of the public combat feedback.
    #[serde(getter = "Self::visible_hp")]
    hp: u16,
    #[serde(getter = "Self::visible_max_hp")]
    max_hp: u16,
    #[serde(rename = "mana", skip_serializing_if = "Option::is_none")]
    stats: Option<PlayerStats>,
    #[serde(skip)]
    combat_chances: CombatChances,
    #[serde(skip_serializing_if = "Option::is_none")]
    respawn_at: Option<u64>,
    #[serde(skip)]
    respawns_used: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    respawns_remaining: Option<u16>,
    direction: Direction,
    motion: Motion,
    #[serde(skip_serializing_if = "Option::is_none")]
    encounter: Option<Encounter>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    knockback_immune: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    threat: Option<Threat>,
    #[serde(skip)]
    pattern: usize,
    motion_ms: f32,
    pose: usize,
    elevation: f32,
    #[serde(skip_serializing_if = "is_zero")]
    ground_elevation: f32,
    #[serde(skip_serializing_if = "is_zero")]
    jump_origin: f32,
    #[serde(skip)]
    speed: f32,
    ack: u32,
    flash: f32,
    #[serde(getter = "Self::visible_immunity")]
    immune: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    surge: Option<Surge>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pvp_score: Option<PvpScore>,
    ultimate_ms: u32,
    protection_ms: u32,
    #[serde(skip_serializing_if = "is_zero")]
    stealth_ms: u32,
    #[serde(skip_serializing_if = "is_zero")]
    guard_ms: u32,
    #[serde(skip_serializing_if = "is_zero")]
    summon_ms: u32,
    #[serde(skip_serializing_if = "is_zero")]
    summon_count: u8,
    #[serde(skip_serializing_if = "is_zero")]
    summon_pulse_ms: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    summon_target: Option<[f32; 2]>,
    #[serde(skip)]
    summon_cooldown_ms: u32,
    roll_ms: u32,
    super_ms: u32,
    launch_cooldown_ms: u32,
    combo_next: Option<Motion>,
    combo_heading: Option<Direction>,
    combo_ms: u32,
    combo_confirmed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    combo_requested: bool,
    #[serde(skip_serializing_if = "is_zero")]
    combo_window_ms: u32,
    hit_event: u32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    hit_critical: bool,
    growth_until: u64,
    growth_cooldown_until: u64,
    cast_spread: bool,
    #[serde(skip)]
    growth_drop: Option<(f32, f32, Direction)>,
    #[serde(skip)]
    path_start: [f32; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    last_pickup: Option<power_pickups::PickupNotice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inventory: Option<Inventory>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_item_use: Option<power_pickups::PotionUse>,
    move_intent: Option<Direction>,
    cast_center: Option<[f32; 2]>,
    bubble: Option<Bubble>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sanctuary_heal: Option<SanctuaryHeal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    combat_notice: Option<CombatNotice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    team_hit: Option<TeamHit>,
    #[serde(skip)]
    team_opener: Option<u32>,
    #[serde(skip)]
    team_until: u64,
    #[serde(skip)]
    team_used: bool,
    #[serde(skip)]
    input: Option<Direction>,
    #[serde(skip)]
    input_until: u64,
    #[serde(skip)]
    contacts: BTreeSet<u32>,
    #[serde(skip)]
    landed_hits: usize,
    #[serde(skip)]
    target_hits: u8,
    #[serde(skip)]
    launched: bool,
    jump_ms: Option<f32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    air_combo_used: bool,
    lift_ms: Option<f32>,
    #[serde(skip)]
    combo: Option<Combo>,
    #[serde(skip)]
    combo_serial: u32,
    #[serde(skip)]
    last_chain: Option<(u32, u32)>,
    #[serde(skip)]
    basic_hits: u8,
    #[serde(skip)]
    rest: f32,
    impulse: (f32, f32),
    #[serde(skip)]
    dodge_until: u64,
    #[serde(skip)]
    stagger_until: u64,
    #[serde(skip)]
    last_chat: u64,
    #[serde(skip)]
    defeated_at: u64,
}

impl Serialize for Actor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

impl Actor {
    fn visible_immunity(&self) -> bool {
        self.immune || self.surge_active() || self.protection_ms > 0
    }

    fn visible_hp(&self) -> u16 {
        if self.stats.is_some() {
            resource_percent(self.hp, self.max_hp)
        } else {
            self.hp
        }
    }

    fn visible_max_hp(&self) -> u16 {
        if self.stats.is_some() {
            100
        } else {
            self.max_hp
        }
    }

    #[cfg(test)]
    fn new_player(id: u32, role: Role, x: f32, y: f32) -> Self {
        Self::with_roll(
            id,
            role,
            x,
            y,
            StatRoll::default(),
            StatOverrides::default(),
        )
    }

    fn with_roll(
        id: u32,
        role: Role,
        x: f32,
        y: f32,
        roll: StatRoll,
        overrides: StatOverrides,
    ) -> Self {
        let profile = roll.stats(role).with_overrides(overrides);
        let mut actor = Self::new(id, role, x, y, profile.hp);
        actor.speed = profile.speed;
        actor.stats = Some(PlayerStats::new(roll, overrides, profile));
        actor.surge = Some(Surge::default());
        actor
    }

    fn refresh_player_profile(&mut self) {
        let active = self.surge_active();
        let stats = self.stats.as_mut().expect("player stats");
        let mut profile = stats.roll.stats(self.role).with_overrides(stats.overrides);
        if active {
            profile = profile.multiplied(surge::MULTIPLIER);
        }
        self.hp =
            (u32::from(self.hp) * u32::from(profile.hp)).div_ceil(u32::from(self.max_hp)) as u16;
        self.max_hp = profile.hp;
        self.speed = profile.speed;
        stats.change_role(profile);
    }

    fn attributes(&self) -> &Attributes {
        self.stats
            .as_ref()
            .map_or_else(|| self.role.attributes(), |stats| &stats.attributes)
    }

    fn new(id: u32, role: Role, x: f32, y: f32, hp: u16) -> Self {
        Self {
            id,
            account_id: None,
            name: None,
            role,
            npc: false,
            blessing_percent: 0,
            terrain_effect: None,
            terrain_speed_scale: None,
            hazard_ticks: 0,
            x,
            y,
            vx: 0.,
            vy: 0.,
            path_hint: None,
            hp,
            max_hp: hp,
            stats: None,
            combat_chances: CombatChances::default(),
            respawn_at: None,
            respawns_used: 0,
            respawns_remaining: None,
            direction: Direction::South,
            motion: Motion::Idle,
            encounter: None,
            knockback_immune: false,
            threat: None,
            pattern: 0,
            motion_ms: 0.,
            pose: 0,
            elevation: 0.,
            ground_elevation: 0.,
            jump_origin: 0.,
            speed: 32. * ONLINE_MOVE_SCALE,
            ack: 0,
            flash: 0.,
            immune: false,
            surge: None,
            pvp_score: None,
            ultimate_ms: 0,
            protection_ms: 0,
            stealth_ms: 0,
            guard_ms: 0,
            summon_ms: 0,
            summon_count: 0,
            summon_pulse_ms: 0,
            summon_target: None,
            summon_cooldown_ms: 0,
            roll_ms: 0,
            super_ms: 0,
            launch_cooldown_ms: 0,
            combo_next: None,
            combo_heading: None,
            combo_ms: 0,
            combo_confirmed: false,
            combo_requested: false,
            combo_window_ms: 0,
            hit_event: 0,
            hit_critical: false,
            growth_until: 0,
            growth_cooldown_until: 0,
            cast_spread: false,
            growth_drop: None,
            path_start: [x, y],
            last_pickup: None,
            inventory: None,
            last_item_use: None,
            move_intent: None,
            cast_center: None,
            bubble: None,
            sanctuary_heal: None,
            combat_notice: None,
            team_hit: None,
            team_opener: None,
            team_until: 0,
            team_used: false,
            input: None,
            input_until: 0,
            contacts: BTreeSet::new(),
            landed_hits: 0,
            target_hits: 0,
            launched: false,
            jump_ms: None,
            air_combo_used: false,
            lift_ms: None,
            combo: None,
            combo_serial: 0,
            last_chain: None,
            basic_hits: 0,
            rest: 650.,
            impulse: (0., 0.),
            dodge_until: 0,
            stagger_until: 0,
            last_chat: 0,
            defeated_at: 0,
        }
    }

    fn start(&mut self, motion: Motion, direction: Direction) {
        if !motion.looping() {
            self.combo = None;
        }
        self.motion = motion;
        self.direction = direction;
        self.threat = None;
        self.motion_ms = 0.;
        self.pose = 0;
        let ground = motion.ground_super().is_some();
        self.cast_center = ground.then(|| {
            let (dx, dy) = self.direction.vector();
            let offset = if motion == Motion::ArrowRain {
                130. * self.attack_scale() * PLAYER_ATTACK_RANGE_SCALE
            } else {
                0.
            };
            [self.x.round() + dx * offset, self.y.round() + dy * offset]
        });
        self.immune = motion.is_super() || matches!(motion, Motion::Ultimate | Motion::Roll);
        self.cast_spread = false;
        self.contacts.clear();
        self.landed_hits = 0;
        self.target_hits = 0;
        self.launched = false;
    }

    fn accept_action(&mut self, action: Action, heading: Option<Direction>, tick: u64) {
        if self.hp == 0 {
            return;
        }
        if matches!(action, Action::Transform) {
            self.activate_surge(tick);
            return;
        }
        let free = self.motion.looping();
        let heading = heading.unwrap_or(self.direction);
        if matches!(action, Action::Attack)
            && let Some(combo) = self.combo.as_mut()
        {
            if combo.expires_at.is_some_and(|end| tick > end)
                || (combo.motion.air_strike() && self.jump_ms.is_none())
            {
                self.combo = None;
            } else {
                // Only a new press after a confirmed hit can request one follow-up.
                if combo.follow_at.is_some()
                    && combo.expires_at.is_some_and(|end| tick <= end)
                    && combo.motion.combo_next().is_some()
                {
                    combo.requested = true;
                }
                return;
            }
        }
        let motion = match action {
            Action::Dash if free && self.jump_ms.is_none() => Motion::Dash,
            Action::Roll
                if self.motion.can_escape() && self.jump_ms.is_none() && self.roll_ms == 0 =>
            {
                self.roll_ms = 750;
                self.impulse = (0., 0.);
                self.flash = 0.;
                Motion::Roll
            }
            Action::Jump if self.motion.can_escape() && self.jump_ms.is_none() => {
                self.jump_origin = self.elevation;
                self.jump_ms = Some(0.);
                self.air_combo_used = false;
                self.impulse = (0., 0.);
                Motion::Jump
            }
            Action::Attack if self.motion == Motion::Dash && self.role == Role::Swordsman => {
                Motion::DashAttack
            }
            Action::Attack
                if (free || self.motion == Motion::Jump)
                    && self.jump_ms.is_some()
                    && !self.air_combo_used =>
            {
                self.air_combo_used = true;
                Motion::AirAttack
            }
            Action::Attack if free && self.jump_ms.is_none() => Motion::Attack,
            Action::Launch if free && self.launch_cooldown_ms == 0 => {
                self.launch_cooldown_ms = 1500;
                Motion::Launch
            }
            Action::Ultimate
                if free && self.ultimate_ms == 0 && self.spend_mana(SKILL_MANA_COSTS.ultimate) =>
            {
                if self.role == Role::Saint {
                    self.ultimate_ms = 6000;
                    self.protection_ms = self.protection_ms.max(2000);
                    self.impulse = (0., 0.);
                    self.flash = 0.;
                    return;
                }
                if self.role == Role::Summoner {
                    self.ultimate_ms = 6000;
                    self.call_spirits(1, 6000);
                    return;
                }
                if self.role == Role::Assassin {
                    self.ultimate_ms = 8000;
                    self.stealth_ms = 3000;
                    return;
                }
                self.ultimate_ms = 2000;
                Motion::Ultimate
            }
            Action::Super
                if self.motion.can_escape()
                    && self.super_ms == 0
                    && self.spend_mana(SKILL_MANA_COSTS.super_move) =>
            {
                self.super_ms = 5000;
                self.impulse = (0., 0.);
                self.flash = 0.;
                self.role.super_move()
            }
            _ => return,
        };
        let direction = if motion == Motion::DashAttack {
            self.direction
        } else {
            heading
        };
        if matches!(
            motion,
            Motion::Attack | Motion::DashAttack | Motion::AirAttack
        ) {
            self.combo_serial = self.combo_serial.wrapping_add(1);
            self.start_combo(
                Combo {
                    serial: self.combo_serial,
                    motion,
                    heading: direction,
                    follow_at: None,
                    expires_at: None,
                    requested: false,
                    flying: false,
                    finished: false,
                },
                tick,
            );
        } else {
            self.start(motion, direction);
            self.cast_spread = motion.attack() && !motion.is_super() && tick < self.growth_until;
        }
    }

    fn spend_mana(&mut self, cost: u16) -> bool {
        self.stats.as_mut().is_some_and(|stats| stats.spend(cost))
    }

    fn call_spirits(&mut self, count: u8, duration: u32) {
        self.summon_count = self.summon_count.max(count);
        self.summon_ms = self.summon_ms.max(duration);
        self.summon_cooldown_ms = 0;
    }

    fn start_combo(&mut self, combo: Combo, tick: u64) {
        self.start(combo.motion, combo.heading);
        self.cast_spread = !combo.motion.air_strike() && tick < self.growth_until;
        self.combo = Some(combo);
    }

    fn advance_combo(&mut self, tick: u64) {
        if let Some(combo) = self.combo {
            let next = combo.motion.combo_next();
            if let Some(next) = next
                && combo.requested
                && combo.follow_at.is_some_and(|at| tick >= at)
                && (!combo.motion.air_strike() || self.jump_ms.is_some())
            {
                self.start_combo(
                    Combo {
                        motion: next,
                        follow_at: None,
                        expires_at: None,
                        requested: false,
                        flying: false,
                        finished: false,
                        ..combo
                    },
                    tick,
                );
            } else if (combo.motion.air_strike() && self.jump_ms.is_none())
                || (!combo.requested && combo.expires_at.is_some_and(|end| tick > end))
                || (combo.finished
                    && (next.is_none() || (combo.follow_at.is_none() && !combo.flying)))
            {
                self.combo = None;
            }
        }
        self.combo_next = self.combo.and_then(|combo| combo.motion.combo_next());
        self.combo_heading = self.combo.map(|combo| combo.heading);
        self.combo_ms = self
            .combo
            .filter(|combo| combo.motion.combo_next().is_some())
            .and_then(|combo| combo.follow_at)
            .map_or(0, |at| (at.saturating_sub(tick) * 1000 / 30) as u32);
        self.combo_confirmed = self.combo.is_some_and(|combo| combo.follow_at.is_some());
        self.combo_requested = self.combo.is_some_and(|combo| combo.requested);
        self.combo_window_ms = self
            .combo
            .and_then(|combo| combo.expires_at)
            .map_or(0, |end| (end.saturating_sub(tick) * 1000 / 30) as u32);
    }

    fn chain(&self) -> Option<(u32, u32)> {
        self.combo
            .filter(|combo| combo.motion == self.motion)
            .map(|combo| (self.id, combo.serial))
    }

    fn record_hit(&mut self, critical: bool) {
        self.hit_event = self.hit_event.wrapping_add(1);
        self.hit_critical = critical;
    }

    fn confirm_hit(&mut self, tick: u64, critical: bool) {
        if let Some(combo) = &mut self.combo {
            combo.confirm(tick);
        }
        if self.landed_hits == 0 && self.target_hits == 0 {
            self.record_hit(critical);
        }
    }

    fn heal_sanctuary(&mut self, casts: u16, tick: u64) {
        if self.hp == 0 {
            return;
        }
        let amount = (self.max_hp / 5)
            .saturating_mul(casts)
            .min(self.max_hp - self.hp);
        if amount > 0 {
            self.hp += amount;
            self.sanctuary_heal = Some(SanctuaryHeal { tick });
        }
    }

    fn rising_strike(&self) -> bool {
        matches!(self.role, Role::Swordsman | Role::Monk) && self.motion == Motion::Ultimate
    }

    fn step(
        &mut self,
        assets: &Assets,
        layout: &ArenaLayout,
        heading: Option<Direction>,
        tick: u64,
    ) {
        let (x, y) = (self.x, self.y);
        self.path_start = [x, y];
        self.move_intent = heading;
        if self
            .sanctuary_heal
            .as_ref()
            .is_some_and(|heal| tick >= heal.tick + 30)
        {
            self.sanctuary_heal = None;
        }
        if self
            .combat_notice
            .as_ref()
            .is_some_and(|notice| tick >= notice.tick + 15)
        {
            self.combat_notice = None;
        }
        if self
            .team_hit
            .as_ref()
            .is_some_and(|hit| tick >= hit.tick + 18)
        {
            self.team_hit = None;
        }
        if self.hp > 0
            && let Some(stats) = &mut self.stats
        {
            stats.recover();
        }
        self.flash = (self.flash - STEP).max(0.);
        self.rest = (self.rest - STEP).max(0.);
        self.ultimate_ms = self.ultimate_ms.saturating_sub(STEP.round() as u32);
        self.protection_ms = self.protection_ms.saturating_sub(STEP.round() as u32);
        self.stealth_ms = self.stealth_ms.saturating_sub(STEP.round() as u32);
        if self.hp == 0 {
            self.stealth_ms = 0;
        }
        self.guard_ms = self.guard_ms.saturating_sub(STEP.round() as u32);
        self.summon_ms = self.summon_ms.saturating_sub(STEP.round() as u32);
        self.summon_pulse_ms = self.summon_pulse_ms.saturating_sub(STEP.round() as u32);
        self.summon_cooldown_ms = self.summon_cooldown_ms.saturating_sub(STEP.round() as u32);
        if self.summon_ms == 0 || self.hp == 0 {
            self.summon_ms = 0;
            self.summon_count = 0;
            self.summon_target = None;
        }
        self.roll_ms = self.roll_ms.saturating_sub(STEP.round() as u32);
        self.super_ms = self.super_ms.saturating_sub(STEP.round() as u32);
        self.launch_cooldown_ms = self.launch_cooldown_ms.saturating_sub(STEP.round() as u32);
        if self.stats.is_some() {
            self.advance_terrain_height(layout);
        } else if let Some(elapsed) = self.jump_ms {
            let next = elapsed + STEP;
            self.jump_ms = (next < JUMP_MS).then_some(next);
            self.elevation = self.jump_ms.map_or(0., |time| {
                (std::f32::consts::PI * time / JUMP_MS).sin() * 24.
            });
        }
        if let Some(elapsed) = self.lift_ms {
            let next = elapsed + STEP;
            self.lift_ms = (next < LIFT_MS).then_some(next);
            self.elevation = self.lift_ms.map_or(0., |time| {
                (std::f32::consts::PI * time / LIFT_MS).sin() * 22.
            });
        }
        self.motion_ms += STEP;
        let clip = assets.clip(self.role, self.direction, self.motion);
        if !self.motion.looping() && self.motion != Motion::Down && self.motion_ms >= clip.duration
        {
            if let Some(combo) = &mut self.combo
                && combo.motion == self.motion
            {
                combo.finished = true;
            }
            self.start(Motion::Idle, self.direction);
        }
        if self.motion.looping() {
            let motion = if heading.is_some() {
                Motion::Walk
            } else {
                Motion::Idle
            };
            if motion != self.motion {
                self.start(motion, self.direction);
            }
        }
        let airborne = self.jump_ms.is_some();
        let movable = self.motion.looping() || self.motion == Motion::Whirlwind || airborne;
        if let Some(steer) =
            heading.filter(|_| self.motion.looping() || self.motion == Motion::Jump)
        {
            self.direction = steer;
        }
        let rising = self.rising_strike()
            && self.motion_ms >= 60. * 1.15 * RISING_SLASH_TIME_SCALE
            && self.motion_ms < 180. * 1.15 * RISING_SLASH_TIME_SCALE;
        let charging =
            self.role == Role::Guardian && self.motion == Motion::Ultimate && self.motion_ms < 310.;
        let walking = if charging {
            Some((self.direction, 3.2))
        } else if rising {
            Some((self.direction, 5.8 / RISING_SLASH_TIME_SCALE))
        } else if self.motion.rush() {
            Some((self.direction, 3.15))
        } else if self.motion == Motion::Roll && self.motion_ms < ROLL_TRAVEL_MS {
            Some((self.direction, ROLL_SPEED))
        } else if movable {
            let scale = if airborne { JUMP_SPEED } else { 1. };
            heading.map(|direction| (direction, scale))
        } else {
            None
        };
        let terrain_speed = layout.terrain_speed(self);
        self.terrain_speed_scale = (terrain_speed < 1.).then_some(terrain_speed);
        if let Some((direction, scale)) = walking {
            let scale = scale * terrain_speed;
            let (dx, dy) = direction.vector();
            self.translate(
                layout,
                dx * self.speed * scale * STEP / 1000.,
                dy * self.speed * scale * STEP / 1000.,
            );
        }
        self.translate(layout, self.impulse.0, self.impulse.1);
        if self.stats.is_some() {
            self.settle_terrain_height(layout);
        }
        self.impulse.0 *= 0.66;
        self.impulse.1 *= 0.66;
        if self.impulse.0.abs() < 0.04 {
            self.impulse.0 = 0.;
        }
        if self.impulse.1.abs() < 0.04 {
            self.impulse.1 = 0.;
        }
        self.vx = (self.x - x) * 1000. / STEP;
        self.vy = (self.y - y) * 1000. / STEP;
        let clip = assets.clip(self.role, self.direction, self.motion);
        self.pose = clip.pose(self.motion_ms, self.motion.looping());
        if self.motion.looping() {
            self.motion_ms %= clip.duration;
        }
        if self.motion == Motion::Down {
            self.motion_ms = self.motion_ms.min(clip.duration);
        }
        if self.immune && self.motion != Motion::Roll {
            self.immune = if self.motion.is_super() {
                clip.frames[self.pose..]
                    .iter()
                    .any(|frame| frame.hitbox.is_some())
            } else {
                clip.frames[self.pose].hitbox.is_none()
            };
        }
    }

    fn translate(&mut self, layout: &ArenaLayout, dx: f32, dy: f32) {
        let steps = if self.surge_active() || self.jump_ms.is_some() || self.ground_elevation > 0. {
            (dx.hypot(dy) / 4.).ceil().max(1.) as u16
        } else {
            1
        };
        for _ in 0..steps {
            self.translate_step(layout, dx / f32::from(steps), dy / f32::from(steps));
        }
    }

    fn translate_step(&mut self, layout: &ArenaLayout, dx: f32, dy: f32) {
        let (walk_x, walk_y) = layout.walk_bounds();
        let x = (self.x + dx).clamp(*walk_x.start(), *walk_x.end());
        let y = (self.y + dy).clamp(*walk_y.start(), *walk_y.end());
        let elevation = if self.stats.is_some() {
            self.elevation
        } else {
            0.
        };
        if layout.walkable_at(x, self.y, elevation) {
            self.x = x;
        }
        if layout.walkable_at(self.x, y, elevation) {
            self.y = y;
        }
    }

    fn damage(&mut self, amount: u16, impact: Impact, tick: u64) -> bool {
        if !self.can_take_damage(impact, tick) {
            return false;
        }
        self.apply_damage(amount, impact, tick);
        true
    }

    fn receive_attack(
        &mut self,
        damage: AttackDamage,
        impact: Impact,
        tick: u64,
        rng: &mut StdRng,
    ) -> ContactResult {
        let sealed = matches!(impact, Impact::Seal(_));
        if sealed && self.hp > 0 && self.motion == Motion::Roll {
            self.combat_notice = Some(CombatNotice {
                tick,
                effect: CombatEffect::Evade,
            });
            return ContactResult::Evaded;
        }
        if !self.can_take_damage(impact, tick) {
            return ContactResult::Blocked;
        }
        let attributes = self.attributes();
        let evasion = (self.stats.is_some() && !sealed)
            .then(|| self.combat_chances.evasion(attributes.luck()));
        match damage.resolve(attributes, evasion, rng) {
            DamageRoll::Evaded => {
                self.combat_notice = Some(CombatNotice {
                    tick,
                    effect: CombatEffect::Evade,
                });
                ContactResult::Evaded
            }
            DamageRoll::Hit { amount, critical } => {
                if critical {
                    self.combat_notice = Some(CombatNotice {
                        tick,
                        effect: CombatEffect::Critical,
                    });
                }
                self.apply_damage(self.guarded_damage(damage, impact, amount), impact, tick);
                ContactResult::Hit { critical }
            }
        }
    }

    fn cooperative_ready(&self, source: Option<u32>, tick: u64) -> bool {
        self.hp > 0
            && self.stats.is_none()
            && !self.knockback_immune
            && source.is_some()
            && source != self.team_opener
            && self.team_opener.is_some()
            && tick < self.team_until
            && !self.team_used
            && (self.motion == Motion::Knockback || self.lift_ms.is_some())
    }

    fn receive_from(
        &mut self,
        damage: AttackDamage,
        impact: Impact,
        source: Option<u32>,
        tick: u64,
        rng: &mut StdRng,
    ) -> ContactResult {
        let cooperative = self.cooperative_ready(source, tick);
        let was_flying = self.motion == Motion::Knockback || self.lift_ms.is_some();
        let protected_until = self.dodge_until;
        // Only a second teammate's one-time follow-up bypasses ordinary hit recovery.
        // Skill invulnerability and PvP recovery still use receive_attack unchanged.
        if cooperative {
            self.dodge_until = 0;
        }
        let result = self.receive_attack(
            if cooperative {
                damage.team_bonus()
            } else {
                damage
            },
            impact,
            tick,
            rng,
        );
        if matches!(result, ContactResult::Hit { .. }) {
            if cooperative {
                self.team_used = true;
                self.team_hit = Some(TeamHit {
                    tick,
                    opener: self.team_opener.expect("team opener"),
                    finisher: source.expect("team finisher"),
                });
                if self.hp > 0 {
                    self.start(Motion::Knockback, self.direction);
                    self.lift_ms = Some(LIFT_MS * 0.25);
                    self.elevation = self.elevation.max(16.);
                }
            } else if source.is_some()
                && !was_flying
                && self.stats.is_none()
                && !self.knockback_immune
                && tick >= self.team_until
                && self.hp > 0
                && self.motion == Motion::Knockback
            {
                self.team_opener = source;
                self.team_until = tick + 18;
                self.team_used = false;
            }
        } else if cooperative {
            self.dodge_until = protected_until;
        }
        result
    }

    fn can_take_damage(&self, impact: Impact, tick: u64) -> bool {
        if self.protection_ms > 0 {
            return false;
        }
        if matches!(impact, Impact::Seal(_)) {
            return self.hp > 0 && self.motion != Motion::Roll;
        }
        let same_chain = matches!(impact, Impact::Technique { chain: Some(chain), .. }
            if self.last_chain == Some(chain));
        self.hp > 0
            && !self.surge_active()
            && !(self.motion == Motion::EnemyBurrow && (1..4).contains(&self.pose))
            && (matches!(impact, Impact::Storm(_))
                || (!self.immune && (tick >= self.dodge_until || same_chain)))
    }

    fn apply_damage(&mut self, amount: u16, impact: Impact, tick: u64) {
        let amount = if self.guard_ms > 0 {
            amount.div_ceil(2)
        } else {
            amount
        };
        let chain = if let Impact::Technique { chain, .. } = impact {
            chain
        } else {
            None
        };
        let previous_hp = self.hp;
        self.hp = self.hp.saturating_sub(amount);
        self.flash = 165.;
        self.dodge_until = tick + 8;
        self.last_chain = chain;
        let player = self.stats.is_some();
        if player
            && self.pvp_score.is_none()
            && self.hp > 0
            && previous_hp > self.max_hp / 2
            && self.hp <= self.max_hp / 2
        {
            self.growth_drop = Some((self.x, self.y, self.direction));
        }
        let guardian = self.encounter.is_some_and(Encounter::is_scenario_boss);
        if guardian && previous_hp > self.max_hp / 2 && self.hp <= self.max_hp / 2 {
            self.pattern = 0;
        }
        let basic = matches!(
            impact,
            Impact::Normal(_) | Impact::Technique { basic: true, .. }
        );
        if basic {
            self.basic_hits += 1;
        }
        let basic_knockback = basic && self.basic_hits >= 3;
        let super_hit = matches!(impact, Impact::Super { .. });
        if basic_knockback || super_hit || matches!(impact, Impact::Technique { lift: true, .. }) {
            self.basic_hits = 0;
        }
        let grounded = self.jump_ms.is_none();
        let casting = guardian && self.motion.warning().is_some();
        let stagger = amount > 1
            && grounded
            && !casting
            && (!player || tick >= self.stagger_until || basic_knockback);
        if self.hp == 0 {
            self.start(Motion::Down, self.direction);
            self.stealth_ms = 0;
            self.defeated_at = tick;
            self.jump_ms = None;
            self.lift_ms = None;
            self.elevation = 0.;
            self.input = None;
        } else if stagger {
            let lifted =
                !self.knockback_immune && matches!(impact, Impact::Technique { lift: true, .. });
            let strong_shove = matches!(impact, Impact::Technique { shove: Some(distance), .. } if distance >= 24.);
            let reaction = if !self.knockback_immune
                && (super_hit || lifted || basic_knockback || strong_shove)
            {
                Motion::Knockback
            } else {
                Motion::Hit
            };
            self.start(reaction, self.direction);
            if lifted && !player {
                self.lift_ms = Some(0.);
            }
            if player {
                self.stagger_until = tick + PLAYER_STAGGER_INTERVAL;
            }
        }
        if !self.knockback_immune
            && ((self.hp > 0 && stagger) || (self.hp == 0 && super_hit && grounded))
        {
            self.impulse = match impact {
                Impact::Normal(direction) | Impact::Storm(direction) | Impact::Seal(direction) => {
                    let (dx, dy) = direction.vector();
                    let strength = if basic_knockback {
                        11.
                    } else if player {
                        3.
                    } else {
                        5.5
                    };
                    (dx * strength, dy * strength)
                }
                Impact::Technique {
                    direction, shove, ..
                } => {
                    let (dx, dy) = direction.vector();
                    let strength = if basic_knockback {
                        11.
                    } else {
                        shove.map_or(if player { 3. } else { 5.5 }, |distance| {
                            distance * (1. - 0.66)
                        })
                    };
                    (dx * strength, dy * strength)
                }
                Impact::Super {
                    origin: [x, y],
                    facing,
                } => {
                    let (dx, dy) = (self.x - x, self.y - y);
                    let distance = dx.hypot(dy);
                    let (dx, dy) = if distance > 0.01 {
                        (dx / distance, dy / distance)
                    } else {
                        facing.vector()
                    };
                    (dx * SUPER_IMPULSE, dy * SUPER_IMPULSE)
                }
            };
        }
    }

    fn frame<'a>(&self, assets: &'a Assets) -> &'a Frame {
        &assets.clip(self.role, self.direction, self.motion).frames[self.pose]
    }

    fn touches_sprite(&self, assets: &Assets, x: f32, y: f32) -> bool {
        let sy = y - self.y.round() + self.elevation.round();
        if let Some(body) = self.encounter.and_then(Encounter::monster_body) {
            let sx = x - self.x.round();
            let radius = body.width / 2.;
            let vertical = (sy - body.y - body.height / 2.) / (body.height / 2.);
            return (sx / radius).powi(2) + vertical.powi(2) <= 1.;
        }
        let [ox, oy] = assets.origin;
        let lean = match self.direction {
            Direction::Northeast | Direction::Southeast => -FRAC_1_SQRT_2 * 0.18,
            Direction::Northwest | Direction::Southwest => FRAC_1_SQRT_2 * 0.18,
            _ => 0.,
        };
        let sx = x - self.x.round() - sy * lean;
        self.frame(assets).sprite.contains(sx + ox, sy + oy)
    }
}

#[derive(Serialize)]
struct Shot {
    id: u32,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    direction: Direction,
    motion: Motion,
    role: Role,
    width: f32,
    height: f32,
    angle: f32,
    side: bool,
    #[serde(skip)]
    cast: u32,
    #[serde(skip)]
    player: bool,
    #[serde(skip)]
    damage: AttackDamage,
    #[serde(skip)]
    height_z: f32,
    #[serde(skip)]
    left: f32,
    #[serde(skip)]
    pierce: u8,
}

struct ProjectileCast {
    owner: u32,
    chain: Option<(u32, u32)>,
    motion: Motion,
    remaining: usize,
    landed: bool,
    contacts: BTreeSet<u32>,
}

#[derive(Serialize)]
struct Pickup {
    id: u32,
    x: f32,
    y: f32,
}

#[derive(Serialize)]
struct TrainingTarget {
    x: f32,
    y: f32,
    flash: f32,
}

impl TrainingTarget {
    fn hurtbox(&self) -> Rect {
        Rect {
            x: self.x - 10.,
            y: self.y - 29.,
            width: 20.,
            height: 26.,
        }
    }
}

struct DepartedPlayer {
    hp: u16,
    respawn_at: Option<u64>,
    respawns_used: u16,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct World {
    #[serde(skip)]
    arena: Arena,
    #[serde(skip)]
    mode: RoomMode,
    #[serde(skip)]
    settings: GameSettings,
    tick: u64,
    // Respawn and chat keep their own clock while combat is paused.
    room_tick: u64,
    wave: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_wave_at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_storm_at: Option<u64>,
    basic_reach_scale: f32,
    player_attack_range_scale: f32,
    players: BTreeMap<u32, Actor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    companion_rescue: Option<companion::Rescue>,
    #[serde(skip_serializing_if = "is_zero")]
    companion_ready_at: u64,
    #[serde(skip)]
    departed_players: BTreeMap<u64, DepartedPlayer>,
    enemies: BTreeMap<u32, Actor>,
    shots: Vec<Shot>,
    spell_bursts: Vec<combat::SpellBurst>,
    #[serde(skip)]
    projectile_casts: BTreeMap<u32, ProjectileCast>,
    targets: Vec<TrainingTarget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scenario: Option<Scenario>,
    pickup: Option<Pickup>,
    power_pickups: PowerPickups,
    scoring: CombatScore,
    #[serde(skip)]
    next_id: u32,
    #[serde(skip)]
    defeats: u32,
    #[serde(skip)]
    next_pickup_at: u64,
    #[serde(skip)]
    combat_rng: StdRng,
    #[serde(skip)]
    encounter_rng: StdRng,
}

impl World {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::for_mode(RoomMode::Survival)
    }

    #[cfg(test)]
    pub fn for_mode(mode: RoomMode) -> Self {
        Self::for_room(mode, ScenarioId::default())
    }

    pub fn for_room(mode: RoomMode, scenario_id: ScenarioId) -> Self {
        let (layout, scenario) = match mode {
            RoomMode::Scenario => (
                ArenaLayout::scenario(scenario_id),
                Some(Scenario::new(scenario_id)),
            ),
            RoomMode::Survival | RoomMode::Pvp => {
                #[cfg(not(test))]
                let layout = ArenaLayout::random();
                #[cfg(test)]
                let layout = ArenaLayout::training();
                (layout, None)
            }
        };
        let targets = if mode == RoomMode::Survival {
            PRACTICE_TARGETS
                .into_iter()
                .map(|(x, y)| TrainingTarget { x, y, flash: 0. })
                .collect()
        } else {
            Vec::new()
        };
        let settings = GameSettings::default();
        let mut world = Self {
            arena: Arena::new(layout),
            mode,
            settings,
            tick: 0,
            room_tick: 0,
            wave: 0,
            next_wave_at: (mode == RoomMode::Survival).then(|| settings.timings.wave_ticks()),
            next_storm_at: (mode != RoomMode::Pvp).then(|| settings.timings.storm_ticks()),
            basic_reach_scale: PLAYER_BASIC_REACH_SCALE,
            player_attack_range_scale: PLAYER_ATTACK_RANGE_SCALE,
            players: BTreeMap::new(),
            companion_rescue: None,
            companion_ready_at: 0,
            departed_players: BTreeMap::new(),
            enemies: BTreeMap::new(),
            shots: Vec::new(),
            spell_bursts: Vec::new(),
            projectile_casts: BTreeMap::new(),
            targets,
            scenario,
            pickup: None,
            power_pickups: PowerPickups::default(),
            scoring: CombatScore::default(),
            next_id: 1,
            defeats: 0,
            next_pickup_at: settings.timings.recovery_ticks(),
            #[cfg(not(test))]
            combat_rng: StdRng::from_os_rng(),
            #[cfg(test)]
            combat_rng: StdRng::seed_from_u64(0),
            #[cfg(not(test))]
            encounter_rng: StdRng::from_os_rng(),
            #[cfg(test)]
            encounter_rng: StdRng::seed_from_u64(1),
        };
        if mode == RoomMode::Survival {
            world.reinforce();
        }
        if mode != RoomMode::Pvp {
            world.place_pickup();
        }
        world
    }

    pub fn arena_layout(&self) -> &ArenaLayout {
        &self.arena.layout
    }

    pub fn set_settings(&mut self, settings: GameSettings) {
        if self.settings == settings {
            return;
        }
        let old = self.settings.timings;
        let new = settings.timings;
        let retime =
            |deadline: u64, previous, interval| deadline.saturating_sub(previous) + interval;
        self.next_wave_at = self
            .next_wave_at
            .map(|at| retime(at, old.wave_ticks(), new.wave_ticks()));
        self.next_storm_at = self
            .next_storm_at
            .map(|at| retime(at, old.storm_ticks(), new.storm_ticks()));
        self.next_pickup_at = retime(
            self.next_pickup_at,
            old.recovery_ticks(),
            new.recovery_ticks(),
        );
        self.settings = settings;
        let retime_respawn = |at| retime(at, old.respawn_ticks(), new.respawn_ticks());
        for actor in self.players.values_mut() {
            actor.combat_chances = settings.combat;
            actor.respawn_at = actor.respawn_at.map(retime_respawn);
            actor.respawns_remaining = Some(new.respawn_limit.saturating_sub(actor.respawns_used));
        }
        for player in self.departed_players.values_mut() {
            player.respawn_at = player.respawn_at.map(retime_respawn);
        }
    }

    pub fn best_record(&self) -> BestRecord {
        self.scoring.record
    }

    fn id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    #[cfg(test)]
    pub fn join(&mut self, name: &str) -> u32 {
        self.join_test_character(&Character {
            name: name.to_owned(),
            role: Role::Swordsman,
            roll: StatRoll::default(),
            overrides: StatOverrides::default(),
        })
    }

    #[cfg(test)]
    fn join_test_character(&mut self, character: &Character) -> u32 {
        self.join_character(u64::from(self.next_id), character)
            .unwrap()
    }

    pub fn join_character(&mut self, account_id: u64, character: &Character) -> Option<u32> {
        if self
            .players
            .values()
            .any(|actor| actor.account_id == Some(account_id))
        {
            return None;
        }
        if self.mode == RoomMode::Scenario && self.count() > 0 {
            self.dismiss_companion();
        }
        let id = self.id();
        let slot = self.count();
        let (x, y) = match self.mode {
            RoomMode::Survival => spawn_position(slot),
            RoomMode::Scenario => {
                let (x, y) = self.scenario.as_ref().expect("scenario room").checkpoint();
                (x + (slot % 4) as f32 * 18., y + (slot / 4) as f32 * 19.)
            }
            RoomMode::Pvp => self.pvp_spawn(),
        };
        let mut actor = Actor::with_roll(
            id,
            character.role,
            x,
            y,
            character.roll,
            character.overrides,
        );
        actor.account_id = Some(account_id);
        actor.name = Some(character.name.clone());
        actor.combat_chances = self.settings.combat;
        actor.inventory = self.scenario.as_ref().map(|_| Inventory::default());
        if self.mode != RoomMode::Scenario {
            actor.surge = None;
        }
        if self.mode == RoomMode::Pvp {
            actor.pvp_score = Some(PvpScore::default());
            actor.surge = None;
            actor.dodge_until = self.tick + self.settings.timings.protection_ticks();
        }
        if let Some(target) = self.scenario.as_ref().and_then(Scenario::explore_target) {
            actor.path_hint = self.arena.guide_toward((x, y), target);
        }
        if let Some(previous) = self.departed_players.remove(&account_id) {
            actor.hp = previous.hp.min(actor.max_hp);
            actor.respawn_at = previous.respawn_at;
            actor.respawns_used = previous.respawns_used;
            if actor.hp == 0 {
                actor.start(Motion::Down, actor.direction);
            }
        }
        actor.respawns_remaining = Some(
            self.settings
                .timings
                .respawn_limit
                .saturating_sub(actor.respawns_used),
        );
        self.players.insert(id, actor);
        Some(id)
    }

    pub fn leave(&mut self, id: u32) {
        if let Some(actor) = self.players.remove(&id)
            && let Some(account_id) = actor.account_id
        {
            self.departed_players.insert(
                account_id,
                DepartedPlayer {
                    hp: actor.hp,
                    respawn_at: actor.respawn_at,
                    respawns_used: actor.respawns_used,
                },
            );
        }
        self.arena.leave(id);
        self.remove_growth_source(id);
        if self.mode == RoomMode::Pvp {
            self.projectile_casts.retain(|_, cast| cast.owner != id);
            self.shots
                .retain(|shot| self.projectile_casts.contains_key(&shot.cast));
        }
        if self.count() == 0 {
            self.dismiss_companion();
        }
    }

    pub fn count(&self) -> usize {
        self.players.values().filter(|actor| !actor.npc).count()
    }

    pub fn command(&mut self, id: u32, command: Command) {
        if self.players.get(&id).is_none_or(|actor| actor.npc) {
            return;
        }
        if self.scenario.as_ref().is_some_and(|s| {
            s.id == ScenarioId::Fortress
                && matches!(s.phase, scenario::Phase::Retry | scenario::Phase::Complete)
        }) && !matches!(command, Command::Chat { .. })
        {
            return;
        }
        if let Command::Companion { summon } = command {
            self.recruit_companion(id, summon);
            return;
        }
        let pvp_spawn = (self.mode == RoomMode::Pvp && matches!(command, Command::Respawn))
            .then(|| self.pvp_spawn());
        let Some(actor) = self.players.get_mut(&id) else {
            return;
        };
        match command {
            Command::Input {
                seq,
                direction,
                action,
            } if seq > actor.ack => {
                actor.ack = seq;
                actor.input = direction;
                actor.input_until = self.tick + 30;
                if let Some(action) = action {
                    if self.mode == RoomMode::Scenario || !matches!(action, Action::Transform) {
                        actor.accept_action(action, direction, self.tick);
                    }
                }
            }
            Command::Role { role }
                if actor.hp > 0 && actor.motion.looping() && actor.role != role =>
            {
                actor.role = role;
                actor.summon_ms = 0;
                actor.summon_count = 0;
                actor.summon_target = None;
                actor.guard_ms = 0;
                actor.stealth_ms = 0;
                actor.refresh_player_profile();
                actor.combo = None;
                actor.start(Motion::Idle, actor.direction);
            }
            Command::UseItem { seq, slot } if actor.inventory.is_some() && seq > actor.ack => {
                actor.ack = seq;
                actor.drink_potion(slot, self.tick);
            }
            Command::Respawn
                if actor.hp == 0
                    && actor.respawns_used < self.settings.timings.respawn_limit
                    && actor.respawn_at.is_some_and(|at| self.room_tick >= at) =>
            {
                let stats = actor.stats.as_ref().expect("player stats");
                let (x, y) = pvp_spawn
                    .unwrap_or_else(|| self.scenario.as_ref().map_or(SPAWN, Scenario::checkpoint));
                let mut respawned =
                    Actor::with_roll(id, actor.role, x, y, stats.roll, stats.overrides);
                respawned.account_id = actor.account_id;
                respawned.blessing_percent = actor.blessing_percent;
                respawned.respawns_used = actor.respawns_used + 1;
                respawned.respawns_remaining =
                    Some(self.settings.timings.respawn_limit - respawned.respawns_used);
                respawned.name = actor.name.take();
                respawned.combat_chances = self.settings.combat;
                respawned.surge = actor.surge;
                respawned.pvp_score = actor.pvp_score;
                respawned.inventory = actor.inventory;
                respawned.ack = actor.ack;
                respawned.combo_serial = actor.combo_serial;
                respawned.hit_event = actor.hit_event;
                respawned.hit_critical = actor.hit_critical;
                respawned.growth_cooldown_until = actor.growth_cooldown_until;
                respawned.last_chat = actor.last_chat;
                respawned.dodge_until = self.tick + self.settings.timings.protection_ticks();
                respawned.protection_ms = self.settings.timings.respawn_protection_ms;
                *actor = respawned;
            }
            Command::Companion { .. } => {}
            Command::Chat { text }
                if actor.bubble.is_none() || self.room_tick >= actor.last_chat + 24 =>
            {
                let normalized = text
                    .chars()
                    .filter(|ch| {
                        !ch.is_control()
                            && !matches!(*ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                    })
                    .take(100)
                    .collect::<String>();
                let text = normalized.trim();
                if !text.is_empty() {
                    actor.bubble = Some(Bubble {
                        text: text.to_owned(),
                        until: self.room_tick + 150,
                    });
                    actor.last_chat = self.room_tick;
                }
            }
            _ => {}
        }
    }

    fn pvp_spawn(&self) -> (f32, f32) {
        let nearest = |(x, y)| {
            self.players
                .values()
                .filter(|actor| actor.hp > 0)
                .map(|actor| distance_sq(x, y, actor.x, actor.y))
                .min_by(f32::total_cmp)
                .unwrap_or(f32::INFINITY)
        };
        ENEMY_SPAWNS
            .into_iter()
            .max_by(|&a, &b| nearest(a).total_cmp(&nearest(b)))
            .expect("PvP arena has spawn points")
    }

    fn reinforce(&mut self) {
        let schedule = Encounter::wave(self.wave);
        let boss = schedule.contains(&Some(Encounter::Boss));
        let additions = self
            .settings
            .reinforcement_count(self.wave, boss, &mut self.encounter_rng);
        let mut encounters = schedule.into_iter().flatten();
        let special_count = encounters.clone().count();
        while self.enemies.len() + special_count > MAX_ENEMIES {
            let replacement = self
                .enemies
                .values()
                .find(|actor| actor.hp == 0)
                .or_else(|| {
                    self.enemies
                        .values()
                        .find(|actor| actor.encounter.is_none())
                })
                .or_else(|| self.enemies.values().next());
            let Some(actor) = replacement else { break };
            let id = actor.id;
            self.enemies.remove(&id);
        }
        let start = self.wave as usize * 3 % (ENEMY_SPAWNS.len() + REINFORCEMENT_SPAWNS.len());
        let spawns = ENEMY_SPAWNS
            .into_iter()
            .chain(REINFORCEMENT_SPAWNS)
            .cycle()
            .skip(start);
        let available = additions.min(MAX_ENEMIES.saturating_sub(self.enemies.len()));
        for (slot, (x, y)) in spawns.take(available).enumerate() {
            let id = self.id();
            let n = self.wave as usize * 3 + slot;
            let mut actor = if let Some(encounter) = encounters.next() {
                encounter.spawn(id, x, y)
            } else {
                let mut enemy = Actor::new(
                    id,
                    Role::ALL[n % 4],
                    x,
                    y,
                    14 + (self.wave / 4).min(20) as u16,
                );
                enemy.speed *= encounters::ENEMY_MOVE_BOOST;
                enemy
            };
            actor.rest += slot as f32 * 240.;
            actor.speed += (self.wave as f32 * 0.3).min(10.) * ONLINE_MOVE_SCALE;
            self.enemies.insert(id, actor);
        }
    }

    fn place_pickup(&mut self) {
        let (x, y) = self.scenario.as_ref().map_or(RECOVERY_SPOT, |scenario| {
            let (x, y) = scenario.checkpoint();
            (x + 18., y - 32.)
        });
        self.pickup = Some(Pickup {
            id: self.id(),
            x,
            y,
        });
    }

    fn advance_scenario(&mut self) {
        let Some(transition) = self
            .scenario
            .as_mut()
            .and_then(|scenario| scenario.advance(self.players.values(), self.enemies.values()))
        else {
            return;
        };
        match transition {
            Transition::Fight((x, y), monsters) => {
                for (&encounter, (dx, dy)) in monsters.iter().zip(MONSTER_OFFSETS) {
                    let id = self.id();
                    let mut enemy = encounter.spawn(id, x + dx, y + dy);
                    if self
                        .scenario
                        .as_ref()
                        .is_some_and(|s| s.id == ScenarioId::Fortress)
                        && encounter == Encounter::RuinGuardian
                    {
                        enemy.guard_ms = 1000;
                    }
                    self.enemies.insert(id, enemy);
                }
            }
            Transition::Passage(stage) => {
                self.arena.open_gates(stage);
                if self
                    .scenario
                    .as_ref()
                    .is_some_and(|s| s.id == ScenarioId::Fortress)
                {
                    self.enemies.clear();
                    self.shots.clear();
                    self.projectile_casts.clear();
                }
                self.place_pickup();
            }
            Transition::Complete => {
                if self
                    .scenario
                    .as_ref()
                    .is_some_and(|s| s.id == ScenarioId::Fortress)
                {
                    self.enemies.clear();
                    self.shots.clear();
                    self.projectile_casts.clear();
                }
            }
            Transition::Reinforce((x, y)) => {
                if self.enemies.values().filter(|e| e.hp > 0).count() < 9 {
                    for (dx, dy) in [(-80., -90.), (85., 90.)] {
                        let id = self.id();
                        let position = self.arena.layout.walkable(x + dx, y + dy);
                        if position {
                            self.enemies
                                .insert(id, Encounter::Briarling.spawn(id, x + dx, y + dy));
                        }
                    }
                }
            }
        }
    }

    pub fn step(&mut self, assets: &Assets) {
        if self.count() == 0 {
            return;
        }
        self.room_tick += 1;
        if self.fortress_checkpoint_step() {
            return;
        }
        for actor in self.players.values_mut() {
            if actor
                .bubble
                .as_ref()
                .is_some_and(|bubble| self.room_tick >= bubble.until)
            {
                actor.bubble = None;
            }
        }
        if self.players.values().any(|actor| actor.hp > 0) {
            self.advance_battle(assets);
        } else {
            for actor in self
                .players
                .values_mut()
                .filter(|actor| actor.motion == Motion::Down)
            {
                let clip = assets.clip(actor.role, actor.direction, actor.motion);
                actor.motion_ms = (actor.motion_ms + STEP).min(clip.duration);
                actor.pose = clip.pose(actor.motion_ms, false);
                actor.flash = (actor.flash - STEP).max(0.);
            }
        }
        for actor in self
            .players
            .values_mut()
            .filter(|actor| actor.hp == 0 && actor.respawn_at.is_none())
        {
            actor.respawn_at = Some(self.room_tick + self.settings.timings.respawn_ticks());
            if actor.npc {
                self.companion_ready_at = self.room_tick + 300;
            }
            if let Some(score) = &mut actor.pvp_score {
                score.defeats += 1;
            }
        }
    }

    fn advance_battle(&mut self, assets: &Assets) {
        self.tick += 1;
        self.sync_fortress_blessing();
        self.prepare_companion();
        for target in &mut self.targets {
            target.flash = (target.flash - STEP).max(0.);
        }
        for actor in self.players.values_mut() {
            actor.expire_surge(self.tick);
            let input = if actor.hp > 0 && self.tick < actor.input_until {
                actor.input
            } else {
                None
            };
            actor.step(assets, &self.arena.layout, input, self.tick);
        }
        let escort = self.scenario.as_ref().and_then(|s| {
            (s.id == ScenarioId::Fortress && s.stage == 0 && s.phase == scenario::Phase::Fight)
                .then(|| {
                    let c = &s.mission.as_ref().unwrap().cart;
                    Actor::new(0, Role::Swordsman, c.x, c.y, c.hp)
                })
        });
        for enemy in self.enemies.values_mut() {
            let mut heading = None;
            if enemy
                .threat
                .and_then(|threat| threat.target)
                .is_some_and(|id| {
                    !(id == 0 && escort.is_some())
                        && self
                            .players
                            .get(&id)
                            .is_none_or(|actor| actor.hp == 0 || actor.stealth_ms > 0)
                })
            {
                enemy.start(Motion::Idle, enemy.direction);
            }
            if enemy.hp > 0
                && enemy.motion.looping()
                && let Some(target) = self
                    .players
                    .values()
                    .chain(escort.iter())
                    .filter(|actor| actor.hp > 0 && actor.stealth_ms == 0)
                    .min_by(|a, b| {
                        distance_sq(enemy.x, enemy.y, a.x, a.y)
                            .total_cmp(&distance_sq(enemy.x, enemy.y, b.x, b.y))
                    })
            {
                let (dx, dy) = (target.x - enemy.x, target.y - enemy.y);
                let direct = Direction::toward(dx, dy);
                let range = match enemy.role {
                    Role::Mage | Role::Archer => 66.,
                    Role::Monk => 19.,
                    _ => 24.,
                } + if target.ground_elevation > 0. {
                    target.ground_elevation + 8.
                } else {
                    0.
                };
                if enemy.encounter.is_some() {
                    if !enemy.try_encounter_attack(target, direct, &self.arena.layout) {
                        heading = Some(self.arena.heading(enemy, target, direct));
                    }
                } else {
                    let can_attack = dx.hypot(dy) <= range
                        && self.arena.layout.clear_attack_path(
                            (enemy.x, enemy.y),
                            (target.x, target.y),
                            ATTACK_HEIGHT,
                        );
                    if can_attack && enemy.rest == 0. {
                        enemy.start(Motion::Attack, direct);
                        enemy.rest = 1080. + (enemy.id % 4) as f32 * 140.;
                    } else {
                        if self.mode == RoomMode::Survival {
                            heading = survival_ai::heading(
                                enemy,
                                target,
                                &self.arena.layout,
                                range,
                                self.tick,
                            );
                        }
                        if heading.is_none() && !can_attack {
                            heading = Some(self.arena.heading(enemy, target, direct));
                        }
                    }
                }
            }
            enemy.step(assets, &self.arena.layout, heading, self.tick);
        }

        let pvp = self.mode == RoomMode::Pvp;
        let mut attacks = AttackFrame {
            assets,
            layout: &self.arena.layout,
            tick: self.tick,
            shots: &mut self.shots,
            projectile_casts: &mut self.projectile_casts,
            next_id: &mut self.next_id,
            rng: &mut self.combat_rng,
        };
        if pvp {
            attacks.advance_pvp(&mut self.players);
        } else {
            self.defeats += attacks.advance_side(
                &mut self.players,
                &mut self.enemies,
                Some(&mut self.targets),
            );
            attacks.advance_side(&mut self.enemies, &mut self.players, None);
        }

        self.spell_bursts.retain(|burst| self.tick < burst.until);
        let mut explosions = Vec::new();
        let mut finished_shots = Vec::new();
        self.shots.retain_mut(|shot| {
            let cast = self
                .projectile_casts
                .get_mut(&shot.cast)
                .expect("projectile has a cast");
            let bolt_motion = if shot.role == Role::Archer {
                Motion::Attack
            } else if matches!(
                shot.motion,
                Motion::AttackVertical
                    | Motion::AttackLift
                    | Motion::AirVertical
                    | Motion::AirFinish
            ) {
                shot.motion
            } else {
                Motion::Attack
            };
            let (_, mask) = assets
                .clip(
                    if shot.motion == Motion::EnemyVolley {
                        Role::Mage
                    } else {
                        shot.role
                    },
                    shot.direction,
                    bolt_motion,
                )
                .attack_peak()
                .expect("mage projectile has a rendered mask");
            let step = (shot.vx.hypot(shot.vy) * STEP / 1000.).min(shot.left);
            let length = shot.vx.hypot(shot.vy);
            let steps = (step / 2.).ceil().max(1.) as u32;
            for _ in 0..steps {
                let distance = step / steps as f32;
                shot.x += shot.vx * distance / length;
                shot.y += shot.vy * distance / length;
                let bolt = Contact::projectile(shot, mask);
                if self
                    .arena
                    .layout
                    .active_obstacles()
                    .any(|wall| wall.elevation > shot.height_z + 0.01 && bolt.hits_box(wall.rect))
                {
                    finished_shots.push((shot.cast, None, true));
                    return false;
                }
                let victims = if shot.player && !pvp {
                    &mut self.enemies
                } else {
                    &mut self.players
                };
                for victim in victims.values_mut() {
                    if victim.hp == 0
                        || victim.id == cast.owner
                        || cast.contacts.contains(&victim.id)
                        || !bolt.hits(assets, victim)
                    {
                        continue;
                    }
                    let impact = Impact::Technique {
                        direction: Direction::toward(shot.vx, shot.vy),
                        chain: cast.chain,
                        basic: shot.motion.basic_attack(),
                        lift: shot.motion.lifts(),
                        shove: shot.motion.combo_next().is_some().then_some(0.),
                    };
                    match victim.receive_from(
                        shot.damage,
                        impact,
                        shot.player.then_some(cast.owner),
                        self.tick,
                        &mut self.combat_rng,
                    ) {
                        ContactResult::Blocked => {}
                        ContactResult::Evaded => {
                            cast.contacts.insert(victim.id);
                        }
                        ContactResult::Hit { critical } => {
                            let knockout = victim.hp == 0;
                            if shot.player && !pvp && knockout {
                                self.defeats += 1;
                            }
                            cast.contacts.insert(victim.id);
                            shot.pierce -= 1;
                            let finished = shot.pierce == 0;
                            finished_shots.push((shot.cast, Some((critical, knockout)), finished));
                            if finished {
                                if shot.player && shot.motion == Motion::Ultimate {
                                    explosions.push((shot.cast, shot.x, shot.y, shot.damage));
                                }
                                return false;
                            }
                        }
                    }
                }
                if shot.player
                    && let Some(target) = self
                        .targets
                        .iter_mut()
                        .find(|target| bolt.hits_box(target.hurtbox()))
                {
                    target.flash = 190.;
                    finished_shots.push((shot.cast, Some((false, false)), true));
                    if shot.motion == Motion::Ultimate {
                        explosions.push((shot.cast, shot.x, shot.y, shot.damage));
                    }
                    return false;
                }
            }
            shot.left -= step;
            if shot.left <= 0. {
                if shot.player && shot.motion == Motion::Ultimate {
                    explosions.push((shot.cast, shot.x, shot.y, shot.damage));
                }
                finished_shots.push((shot.cast, None, true));
            }
            shot.left > 0.
        });
        for (id, x, y, damage) in explosions {
            let cast = self
                .projectile_casts
                .get_mut(&id)
                .expect("explosion has a cast");
            let radius = 32. * PLAYER_ATTACK_RANGE_SCALE;
            self.spell_bursts.push(combat::SpellBurst {
                id,
                x,
                y,
                radius,
                until: self.tick + 7,
            });
            let victims = if pvp {
                &mut self.players
            } else {
                &mut self.enemies
            };
            for victim in victims.values_mut() {
                if victim.hp == 0 || victim.id == cast.owner || cast.contacts.contains(&victim.id) {
                    continue;
                }
                let Some(hurt) = hurtbox(assets, victim) else {
                    continue;
                };
                if !combat::circle_hits(x, y, radius, hurt) {
                    continue;
                }
                let impact = Impact::Technique {
                    direction: Direction::toward(victim.x - x, victim.y - 16. - y),
                    chain: cast.chain,
                    basic: false,
                    lift: false,
                    shove: Some(24.),
                };
                match victim.receive_from(
                    damage,
                    impact,
                    Some(cast.owner),
                    self.tick,
                    &mut self.combat_rng,
                ) {
                    ContactResult::Blocked => {}
                    ContactResult::Evaded => {
                        cast.contacts.insert(victim.id);
                    }
                    ContactResult::Hit { critical } => {
                        cast.contacts.insert(victim.id);
                        let knockout = victim.hp == 0;
                        if knockout && !pvp {
                            self.defeats += 1;
                        }
                        // Process hits before the completion event removes this cast.
                        finished_shots.insert(0, (id, Some((critical, knockout)), false));
                    }
                }
            }
        }
        for (id, hit, finished) in finished_shots {
            let cast = self
                .projectile_casts
                .get_mut(&id)
                .expect("completed projectile has a cast");
            let first_hit = hit.filter(|_| !cast.landed);
            cast.landed |= hit.is_some();
            if finished {
                cast.remaining -= 1;
            }
            if let Some(actor) = self.players.get_mut(&cast.owner) {
                if let Some((critical, _)) = first_hit {
                    actor.record_hit(critical);
                }
                if let Some((_, true)) = hit
                    && let Some(score) = &mut actor.pvp_score
                {
                    score.knockouts += 1;
                }
                if let Some(combo) = &mut actor.combo
                    && cast.chain == Some((cast.owner, combo.serial))
                    && combo.motion == cast.motion
                {
                    combo.flying = cast.remaining > 0;
                    if cast.landed {
                        combo.confirm(self.tick);
                    }
                }
            }
            if cast.remaining == 0 {
                self.projectile_casts.remove(&id);
            }
        }
        for actor in self.players.values_mut() {
            actor.advance_combo(self.tick);
        }
        if pvp {
            return;
        }
        self.advance_ground_hazards();
        self.advance_companion_rescue();
        self.advance_fortress_support();
        let active = self.players.values().any(|actor| actor.hp > 0);
        if active {
            self.advance_power_pickups();
        }

        if let Some(item) = &self.pickup {
            if self.players.values_mut().any(|actor| {
                !actor.npc
                    && actor.reaches_pickup(item.x, item.y)
                    && actor.collect_potion(Potion::Health, self.tick)
            }) {
                self.pickup = None;
                self.next_pickup_at = self.tick + self.settings.timings.recovery_ticks();
            }
        } else if active && self.tick >= self.next_pickup_at {
            self.place_pickup();
        }

        if self.defeats > 0
            && self.tick.is_multiple_of(3)
            && !self.enemies.values().any(|enemy| enemy.hp > 0)
        {
            for actor in self.players.values_mut().filter(|actor| {
                actor.hp > 0
                    && actor.hp < actor.max_hp
                    && actor.terrain_effect != Some(hazards::HazardKind::Damage)
            }) {
                actor.hp += 1;
            }
        }
        let mut kills = 0;
        let mut experience = 0;
        self.enemies.retain(|_, enemy| {
            if enemy.hp == 0 && enemy.defeated_at == self.tick {
                kills += 1;
                experience += surge::experience(enemy.encounter);
                let chance =
                    encounters::potion_drop_chance(self.settings.drops, self.mode, enemy.encounter);
                if self.encounter_rng.random_bool(chance) {
                    self.power_pickups.drop_potion(enemy.x, enemy.y, self.tick);
                }
            }
            enemy.hp > 0 || self.tick < enemy.defeated_at + 32
        });
        self.scoring.advance(self.tick, kills);
        if experience > 0 && self.mode == RoomMode::Scenario {
            for actor in self.players.values_mut() {
                actor.grant_experience(experience);
            }
        }
        if self.scenario.is_some() {
            self.advance_scenario();
            if self.tick.is_multiple_of(3) {
                let target = self.scenario.as_ref().and_then(Scenario::explore_target);
                for actor in self.players.values_mut() {
                    actor.path_hint = target
                        .filter(|_| actor.hp > 0)
                        .and_then(|target| self.arena.guide_toward((actor.x, actor.y), target));
                }
            }
        } else if active && self.next_wave_at.is_some_and(|at| self.tick >= at) {
            self.next_wave_at = Some(self.tick + self.settings.timings.wave_ticks());
            self.wave += 1;
            self.reinforce();
        }
    }
}

fn distance_sq(x: f32, y: f32, other_x: f32, other_y: f32) -> f32 {
    (x - other_x).powi(2) + (y - other_y).powi(2)
}

#[derive(Default)]
struct AttackOutcome {
    defeats: u32,
    sanctuary: bool,
    guard: bool,
}

struct AttackFrame<'a> {
    assets: &'a Assets,
    layout: &'a ArenaLayout,
    tick: u64,
    shots: &'a mut Vec<Shot>,
    projectile_casts: &'a mut BTreeMap<u32, ProjectileCast>,
    next_id: &'a mut u32,
    rng: &'a mut StdRng,
}

impl AttackFrame<'_> {
    // Spirits follow their caster and attack one nearby visible opponent per pulse.
    // They use the same opposing side map as player attacks, including in PvP.
    fn spirit_attack(
        &mut self,
        actor: &mut Actor,
        victims: &mut BTreeMap<u32, Actor>,
        targets: Option<&mut [TrainingTarget]>,
    ) -> u32 {
        if actor.role != Role::Summoner || actor.summon_ms == 0 || actor.summon_cooldown_ms > 0 {
            return 0;
        }
        let reachable = |x: f32, y: f32| {
            (actor.x - x).hypot(actor.y - y) <= 190.
                && self.layout.clear_attack_path(
                    (actor.x, actor.y),
                    (x, y),
                    ATTACK_HEIGHT + actor.ground_elevation,
                )
        };
        let target = victims
            .values()
            .filter(|v| {
                let cooperative = v.cooperative_ready(Some(actor.id), self.tick);
                let probe = Impact::Technique {
                    direction: actor.direction,
                    chain: None,
                    basic: false,
                    lift: false,
                    shove: Some(0.),
                };
                v.hp > 0
                    && (v.elevation - v.ground_elevation < 15. || cooperative)
                    && v.can_take_damage(probe, if cooperative { u64::MAX } else { self.tick })
                    && reachable(v.x, v.y)
            })
            .min_by(|a, b| {
                (a.x - actor.x)
                    .hypot(a.y - actor.y)
                    .total_cmp(&(b.x - actor.x).hypot(b.y - actor.y))
            })
            .map(|v| v.id);
        if let Some(id) = target {
            let victim = victims.get_mut(&id).expect("spirit target exists");
            let damage = AttackDamage::spirit(actor);
            let impact = Impact::Technique {
                direction: Direction::toward(victim.x - actor.x, victim.y - actor.y),
                chain: None,
                basic: false,
                lift: false,
                shove: Some(0.),
            };
            let result = victim.receive_from(damage, impact, Some(actor.id), self.tick, self.rng);
            if matches!(result, ContactResult::Blocked) {
                return 0;
            }
            actor.summon_target = Some([victim.x, victim.y - victim.elevation]);
            actor.summon_pulse_ms = 250;
            actor.summon_cooldown_ms = 900;
            if let ContactResult::Hit { critical } = result {
                actor.record_hit(critical);
                return u32::from(victim.hp == 0);
            }
        } else if let Some(target) = targets.and_then(|targets| {
            targets
                .iter_mut()
                .filter(|v| reachable(v.x, v.y))
                .min_by(|a, b| {
                    (a.x - actor.x)
                        .hypot(a.y - actor.y)
                        .total_cmp(&(b.x - actor.x).hypot(b.y - actor.y))
                })
        }) {
            actor.summon_target = Some([target.x, target.y]);
            actor.summon_pulse_ms = 250;
            actor.summon_cooldown_ms = 900;
            target.flash = 165.;
            actor.record_hit(false);
        }
        0
    }

    fn advance_pvp(&mut self, players: &mut BTreeMap<u32, Actor>) {
        let mut active: Vec<u32> = players
            .values()
            .filter(|actor| actor.hp > 0 && (actor.motion.attack() || actor.summon_ms > 0))
            .map(|actor| actor.id)
            .collect();
        if self.tick.is_multiple_of(2) {
            active.reverse();
        }
        for id in active {
            let mut actor = players.remove(&id).expect("active player exists");
            if actor.hp > 0 && (actor.motion.attack() || actor.summon_ms > 0) {
                let summoned = self.spirit_attack(&mut actor, players, None);
                let outcome = if actor.motion.attack() {
                    self.attack(&mut actor, players, None)
                } else {
                    AttackOutcome::default()
                };
                if let Some(score) = &mut actor.pvp_score {
                    score.knockouts += outcome.defeats + summoned;
                }
                if outcome.guard {
                    actor.guard_ms = 3000;
                }
                if outcome.sanctuary {
                    actor.heal_sanctuary(1, self.tick);
                }
            }
            players.insert(id, actor);
        }
    }

    fn advance_side(
        &mut self,
        attackers: &mut BTreeMap<u32, Actor>,
        victims: &mut BTreeMap<u32, Actor>,
        mut targets: Option<&mut [TrainingTarget]>,
    ) -> u32 {
        let mut defeats = 0;
        let mut sanctuary_casts = 0;
        let mut guards = Vec::new();
        for actor in attackers
            .values_mut()
            .filter(|actor| actor.hp > 0 && (actor.motion.attack() || actor.summon_ms > 0))
        {
            defeats += self.spirit_attack(actor, victims, targets.as_deref_mut());
            let outcome = if actor.motion.attack() {
                self.attack(actor, victims, targets.as_deref_mut())
            } else {
                AttackOutcome::default()
            };
            if outcome.guard {
                let center = actor.cast_center.expect("aegis has a center");
                guards.push((center, actor.attack_scale() * PLAYER_ATTACK_RANGE_SCALE));
            }
            defeats += outcome.defeats;
            sanctuary_casts += u16::from(outcome.sanctuary);
        }
        for ally in attackers.values_mut().filter(|ally| ally.hp > 0) {
            if guards.iter().any(|([x, y], scale)| {
                ((ally.x - x) / (72. * scale)).powi(2) + ((ally.y - y) / (48. * scale)).powi(2)
                    <= 1.
            }) {
                ally.guard_ms = 3000;
            }
        }
        if sanctuary_casts > 0 {
            for ally in attackers.values_mut() {
                ally.heal_sanctuary(sanctuary_casts, self.tick);
            }
        }
        defeats
    }

    fn attack(
        &mut self,
        actor: &mut Actor,
        victims: &mut BTreeMap<u32, Actor>,
        targets: Option<&mut [TrainingTarget]>,
    ) -> AttackOutcome {
        let player = actor.stats.is_some();
        let source_id = actor.id;
        let range_scale = if player {
            PLAYER_ATTACK_RANGE_SCALE
        } else {
            1.
        };
        let tick = self.tick;
        let assets = self.assets;
        if let Some(warning) = actor.motion.warning() {
            if actor.motion == Motion::EnemyVolley {
                encounters::launch_volley(
                    actor,
                    self.shots,
                    self.projectile_casts,
                    self.next_id,
                    warning,
                );
            } else {
                encounters::strike(actor, victims, warning, tick, self.rng, self.layout);
            }
            return AttackOutcome::default();
        }
        if let Some(mut spec) = actor.motion.ground_super() {
            let scale =
                actor.attack_scale() * range_scale * actor.motion.ground_radius_scale(actor.pose);
            spec.rx *= scale;
            spec.ry *= scale;
            spec.beam_length *= scale;
            spec.beam_y_length *= scale;
            spec.beam_half_width *= scale;
            let sanctuary = player
                && actor.motion == Motion::Sanctuary
                && !actor.launched
                && (spec.strike..spec.fade).contains(&actor.pose);
            let first = !actor.launched && (spec.strike..spec.fade).contains(&actor.pose);
            let guard = first && player && actor.motion == Motion::Aegis;
            if first && player && actor.motion == Motion::SpiritLegion {
                actor.call_spirits(3, 8000);
            }
            actor.launched |= first;
            let defeats = ground_attack(actor, victims, &spec, tick, self.rng, self.layout);
            if let Some(targets) = targets
                && (spec.strike..spec.fade).contains(&actor.pose)
            {
                let [x, y] = actor.cast_center.expect("ground ability has a center");
                strike_targets(actor, targets, tick, |target| {
                    spec.contains(target.x - x, target.y - y)
                });
            }
            return AttackOutcome {
                defeats,
                sanctuary,
                guard,
            };
        }
        if matches!(actor.role, Role::Mage | Role::Archer) && actor.motion == Motion::Ultimate {
            if !(4..7).contains(&actor.pose) {
                return AttackOutcome::default();
            }
            let beam = combat::DirectedStrike::new(actor, actor.attack_scale() * range_scale);
            let damage = AttackDamage::technique(actor, tick);
            let mut defeats = 0;
            for victim in victims.values_mut().filter(|victim| {
                victim.hp > 0
                    && (victim.elevation < 15. || victim.cooperative_ready(Some(source_id), tick))
                    && beam.contains(victim.x, victim.y)
            }) {
                if actor.contacts.contains(&victim.id) {
                    continue;
                }
                let impact = Impact::Technique {
                    direction: actor.direction,
                    chain: None,
                    basic: false,
                    lift: false,
                    shove: Some(32.),
                };
                let contact =
                    victim.receive_from(damage, impact, player.then_some(actor.id), tick, self.rng);
                if !matches!(contact, ContactResult::Blocked) {
                    actor.contacts.insert(victim.id);
                }
                if let ContactResult::Hit { critical } = contact {
                    actor.confirm_hit(tick, critical);
                    actor.landed_hits += 1;
                    defeats += u32::from(victim.hp == 0);
                }
            }
            if let Some(targets) = targets {
                strike_targets(actor, targets, tick, |target| {
                    beam.contains(target.x, target.y)
                });
            }
            return AttackOutcome {
                defeats,
                sanctuary: false,
                guard: false,
            };
        }
        let clip = assets.clip(actor.role, actor.direction, actor.motion);
        let Some(hitbox) = clip.frames[actor.pose].hitbox else {
            return AttackOutcome::default();
        };
        let damage = AttackDamage::technique(actor, tick);
        if actor.motion.projectile(actor.role) {
            if !actor.launched {
                actor.launched = true;
                if let Some(combo) = &mut actor.combo {
                    combo.flying = true;
                }
                let (dx, dy, aim) = combat::projectile_aim(actor, victims);
                let (lane, _) = clip
                    .attack_peak()
                    .expect("mage action has a projectile lane");
                let horizontal =
                    matches!(actor.direction.source(), Direction::East | Direction::West);
                let ultimate = actor.motion == Motion::Ultimate;
                let (span, breadth) = if horizontal {
                    (lane.width, lane.height)
                } else {
                    (lane.height, lane.width)
                };
                let length = span.min(if ultimate { 21. } else { 15. });
                let thickness = if player && !actor.motion.air_strike() {
                    if ultimate { 20. } else { 12. }
                } else {
                    breadth.min(
                        if matches!(actor.motion, Motion::Attack | Motion::AirAttack) {
                            8.
                        } else {
                            13.
                        },
                    )
                };
                let (width, height) = if horizontal {
                    (length, thickness)
                } else {
                    (thickness, length)
                };
                let launch_offset = 12.;
                let base_flight = if actor.role == Role::Archer {
                    170.
                } else if player {
                    if ultimate { 150. } else { 90. }
                } else if ultimate {
                    130.
                } else {
                    76.
                };
                let basic_scale = if player && actor.motion.basic_attack() {
                    PLAYER_BASIC_REACH_SCALE
                } else {
                    1.
                };
                let fixed_reach = launch_offset + length / 2.;
                let air = actor.motion.air_strike();
                let flight = if air {
                    AIR_BOLT_FLIGHT
                } else {
                    (fixed_reach + base_flight) * basic_scale * actor.attack_scale() - fixed_reach
                };
                let speed = if actor.role == Role::Archer {
                    400.
                } else if air || matches!(actor.motion, Motion::AttackVertical | Motion::AttackLift)
                {
                    COMBO_BOLT_SPEED
                } else {
                    145.
                };
                let cast = *self.next_id;
                let offsets = attack_offsets(actor.cast_spread);
                self.projectile_casts.insert(
                    cast,
                    ProjectileCast {
                        owner: actor.id,
                        chain: actor.chain(),
                        motion: actor.motion,
                        remaining: offsets.len(),
                        landed: false,
                        contacts: BTreeSet::new(),
                    },
                );
                let elevation = actor.ground_elevation
                    + (actor.elevation - actor.ground_elevation) * if air { 0.45 } else { 1. };
                for &offset in offsets {
                    let (sin, cos) = offset.sin_cos();
                    let (dx, dy) = (dx * cos - dy * sin, dx * sin + dy * cos);
                    self.shots.push(Shot {
                        id: *self.next_id,
                        x: actor.x + dx * launch_offset * range_scale,
                        y: actor.y - elevation - 16. + dy * launch_offset * range_scale,
                        vx: dx * speed,
                        vy: dy * speed,
                        direction: actor.direction,
                        motion: actor.motion,
                        role: actor.role,
                        width: width * range_scale,
                        height: height * range_scale,
                        angle: actor.direction.angle() + aim + offset,
                        side: offset != 0.,
                        cast,
                        player,
                        damage,
                        height_z: elevation + ATTACK_HEIGHT,
                        left: flight * range_scale,
                        pierce: if actor.role == Role::Archer {
                            1
                        } else if player && !air {
                            if ultimate { 3 } else { 2 }
                        } else {
                            1
                        },
                    });
                    *self.next_id += 1;
                }
            }
            return AttackOutcome::default();
        }
        let shape = combat::StrikeShape::new(actor);
        let Some(mask) = clip
            .mask(actor.pose)
            .or_else(|| shape.map(|_| &clip.frames[actor.pose].sprite))
        else {
            return AttackOutcome::default();
        };
        let effect = Contact::new(actor, hitbox, mask, player);
        let mut effects = [effect; 3];
        let offsets = attack_offsets(actor.cast_spread);
        for (effect, &offset) in effects.iter_mut().zip(offsets) {
            *effect = effect.rotated(offset);
        }
        let effects = &effects[..offsets.len()];
        let rising = actor.rising_strike();
        let dash = actor.motion.dash_strike() || rising;
        let (trail_x, trail_y) = (-actor.vx * STEP / 2000., -actor.vy * STEP / 2000.);
        let mut hits: Vec<_> = victims
            .values()
            .filter(|victim| {
                victim.hp > 0
                    && !actor.contacts.contains(&victim.id)
                    && if let Some(shape) = shape {
                        hurtbox(assets, victim).is_some_and(|hurt| shape.hits(hurt))
                    } else {
                        effects.iter().any(|effect| {
                            effect.hits(assets, victim)
                                || (!player
                                    && victim.ground_elevation > 0.
                                    && victim.jump_ms.is_none()
                                    && self.layout.clear_attack_path(
                                        (actor.x, actor.y),
                                        (victim.x, victim.y),
                                        ATTACK_HEIGHT,
                                    )
                                    && effect
                                        .reaching_up(victim.ground_elevation)
                                        .hits(assets, victim))
                                || (dash && effect.shifted(trail_x, trail_y).hits(assets, victim))
                        })
                    }
            })
            .map(|victim| victim.id)
            .collect();
        if dash {
            let (dx, dy) = actor.direction.vector();
            let forward = |id: &u32| victims[id].x * dx + victims[id].y * dy;
            hits.sort_by(|a, b| forward(a).total_cmp(&forward(b)));
        }
        let mut defeats = 0;
        for id in hits {
            let victim = victims.get_mut(&id).expect("contact target exists");
            let impact = if actor.motion == Motion::Whirlwind {
                Impact::Super {
                    origin: [actor.x, actor.y],
                    facing: actor.direction,
                }
            } else if player {
                Impact::Technique {
                    direction: if rising {
                        actor.direction
                    } else {
                        Direction::toward(victim.x - actor.x, victim.y - actor.y)
                    },
                    chain: actor.chain(),
                    basic: actor.motion.basic_attack(),
                    lift: actor.motion.lifts() || rising,
                    shove: if actor.role == Role::Saint && actor.motion == Motion::Ultimate {
                        Some(29.)
                    } else if actor.motion == Motion::Ultimate && actor.role == Role::Guardian {
                        Some(52.)
                    } else if rising {
                        Some(52.)
                    } else if dash {
                        let distances = if actor.motion.combo_next().is_some() {
                            [12., 8., 4.]
                        } else {
                            [32., 24., 17.]
                        };
                        Some(distances[actor.landed_hits.min(2)])
                    } else {
                        actor.motion.combo_next().is_some().then_some(0.)
                    },
                }
            } else {
                Impact::Normal(Direction::toward(victim.x - actor.x, victim.y - actor.y))
            };
            let contact =
                victim.receive_from(damage, impact, player.then_some(actor.id), tick, self.rng);
            if !matches!(contact, ContactResult::Blocked) {
                actor.contacts.insert(victim.id);
            }
            let ContactResult::Hit { critical } = contact else {
                continue;
            };
            if player {
                actor.confirm_hit(tick, critical);
            }
            actor.landed_hits += 1;
            if victim.hp == 0 {
                defeats += 1;
            }
        }
        if let Some(targets) = targets {
            strike_targets(actor, targets, tick, |target| {
                if let Some(shape) = shape {
                    shape.hits(target.hurtbox())
                } else {
                    effects.iter().any(|effect| {
                        effect.hits_box(target.hurtbox())
                            || (dash && effect.shifted(trail_x, trail_y).hits_box(target.hurtbox()))
                    })
                }
            });
        }
        AttackOutcome {
            defeats,
            sanctuary: false,
            guard: false,
        }
    }
}

fn attack_offsets(spread: bool) -> &'static [f32] {
    if spread {
        &[0., -FRAC_PI_4, FRAC_PI_4]
    } else {
        &[0.]
    }
}

fn strike_targets(
    actor: &mut Actor,
    targets: &mut [TrainingTarget],
    tick: u64,
    mut hits: impl FnMut(&TrainingTarget) -> bool,
) {
    for (index, target) in targets.iter_mut().enumerate() {
        let flag = 1 << index;
        if actor.target_hits & flag == 0 && hits(target) {
            actor.confirm_hit(tick, false);
            actor.target_hits |= flag;
            target.flash = if actor.motion == Motion::Ultimate || actor.motion.is_super() {
                270.
            } else {
                190.
            };
        }
    }
}

fn ground_attack(
    actor: &mut Actor,
    victims: &mut BTreeMap<u32, Actor>,
    spec: &GroundSuper,
    tick: u64,
    rng: &mut StdRng,
    layout: &ArenaLayout,
) -> u32 {
    let [x, y] = actor.cast_center.expect("ground ability has a center");
    let in_range = |victim: &Actor| spec.contains(victim.x - x, victim.y - y);
    if actor.motion == Motion::GravityWell && (2..spec.strike).contains(&actor.pose) {
        for victim in victims.values_mut().filter(|victim| {
            victim.hp > 0 && spec.contains_circle((victim.x - x) / 1.6, (victim.y - y) / 1.6)
        }) {
            let (dx, dy) = (x - victim.x, y - victim.y);
            let distance = dx.hypot(dy);
            if distance > 8. {
                let scale = (300. * STEP / 1000.).min(distance - 8.) / distance;
                let (before_x, before_y) = (victim.x, victim.y);
                victim.translate(layout, dx * scale, dy * scale);
                victim.vx += (victim.x - before_x) * 1000. / STEP;
                victim.vy += (victim.y - before_y) * 1000. / STEP;
            }
        }
    }
    if !(spec.strike..spec.fade).contains(&actor.pose) {
        return 0;
    }
    let mut defeats = 0;
    let damage = AttackDamage::technique(actor, tick);
    let source_id = actor.id;
    for victim in victims.values_mut().filter(|victim| {
        victim.hp > 0
            && (victim.elevation < 15. || victim.cooperative_ready(Some(source_id), tick))
            && in_range(victim)
    }) {
        let impact = Impact::Super {
            origin: [x, y],
            facing: actor.direction,
        };
        if actor.contacts.contains(&victim.id) {
            continue;
        }
        let contact = victim.receive_from(
            damage,
            impact,
            actor.stats.is_some().then_some(actor.id),
            tick,
            rng,
        );
        if !matches!(contact, ContactResult::Blocked) {
            actor.contacts.insert(victim.id);
        }
        if let ContactResult::Hit { critical } = contact {
            actor.confirm_hit(tick, critical);
            actor.landed_hits += 1;
            if victim.hp == 0 {
                defeats += 1;
            }
        }
    }
    defeats
}

fn hurtbox(assets: &Assets, victim: &Actor) -> Option<Rect> {
    if let Some(body) = victim.encounter.and_then(Encounter::monster_body) {
        return Some(body.at(
            victim.x.round(),
            victim.y.round() - victim.elevation.round(),
        ));
    }
    victim
        .frame(assets)
        .hurtbox
        .map(|area| area.at(victim.x, victim.y - victim.elevation.round()))
}

fn each_contact(area: Rect, hurt: Rect, mut contact: impl FnMut(f32, f32) -> bool) -> bool {
    let left = area.x.max(hurt.x).ceil() as i32;
    let top = area.y.max(hurt.y).ceil() as i32;
    let right = (area.x + area.width).min(hurt.x + hurt.width).ceil() as i32;
    let bottom = (area.y + area.height).min(hurt.y + hurt.height).ceil() as i32;
    (top..bottom).any(|y| (left..right).any(|x| contact(x as f32, y as f32)))
}

#[derive(Clone, Copy)]
struct Contact<'a> {
    area: Rect,
    mask: &'a Mask,
    center: (f32, f32),
    sin: f32,
    cos: f32,
    extent: f32,
    filled: bool,
}

impl<'a> Contact<'a> {
    fn projectile(shot: &Shot, mask: &'a Mask) -> Self {
        let (sin, cos) = shot.angle.sin_cos();
        Self {
            area: Rect {
                x: shot.x - shot.width / 2.,
                y: shot.y - shot.height / 2.,
                width: shot.width,
                height: shot.height,
            },
            mask,
            center: (shot.x, shot.y),
            sin,
            cos,
            extent: shot.width.max(shot.height),
            filled: shot.player,
        }
    }

    fn rotated(&self, offset: f32) -> Self {
        let (sin, cos) = offset.sin_cos();
        Self {
            sin: self.sin * cos + self.cos * sin,
            cos: self.cos * cos - self.sin * sin,
            ..*self
        }
    }

    fn shifted(&self, x: f32, y: f32) -> Self {
        Self {
            area: self.area.at(x, y),
            center: (self.center.0 + x, self.center.1 + y),
            ..*self
        }
    }

    fn reaching_up(&self, height: f32) -> Self {
        let scale = 1. + height.min(16.) / 40.;
        Self {
            area: Rect {
                x: self.center.0 + (self.area.x - self.center.0) * scale,
                y: self.center.1 + (self.area.y - self.center.1) * scale - height,
                width: self.area.width * scale,
                height: self.area.height * scale,
            },
            center: (self.center.0, self.center.1 - height),
            extent: self.extent * scale,
            filled: true,
            ..*self
        }
    }

    fn new(actor: &Actor, mut area: Rect, mask: &'a Mask, player: bool) -> Self {
        let (dx, dy) = actor.direction.source().vector();
        let air = actor.motion.air_strike();
        let lift = (actor.ground_elevation
            + (actor.elevation - actor.ground_elevation) * if air { 0.45 } else { 1. })
        .round();
        let center = (actor.x.round(), actor.y.round() - lift - 15.);
        if air {
            area.height += lift;
        }
        let reach = if player && !air && actor.motion != Motion::Whirlwind {
            1.18
        } else {
            1.
        };
        let reach = if player && !air && actor.motion.basic_attack() {
            reach * PLAYER_BASIC_REACH_SCALE
        } else {
            reach
        };
        let width = area.width * if dx == 0. { 1. } else { reach };
        let height = area.height * if dy == 0. { 1. } else { reach };
        if dx < 0. {
            area.x += area.width - width;
        }
        if dy < 0. {
            area.y += area.height - height;
        }
        area.width = width;
        area.height = height;
        let scale = (if air { 1. } else { actor.attack_scale() })
            * if player {
                PLAYER_ATTACK_RANGE_SCALE
            } else {
                1.
            };
        area.x *= scale;
        area.y = (area.y + 15.) * scale - 15.;
        area.width *= scale;
        area.height *= scale;
        let angle = if actor.motion == Motion::Whirlwind {
            0.
        } else {
            actor.direction.angle()
        };
        let (sin, cos) = angle.sin_cos();
        Self {
            area: area.at(center.0, center.1 + 15.),
            mask,
            center,
            sin,
            cos,
            extent: 15. + area.x.abs().max(area.y.abs()) + area.width.max(area.height),
            filled: false,
        }
    }

    fn hits(&self, assets: &Assets, victim: &Actor) -> bool {
        let Some(hurt) = hurtbox(assets, victim) else {
            return false;
        };
        self.contact(hurt, |x, y| victim.touches_sprite(assets, x, y))
    }

    fn hits_box(&self, hurt: Rect) -> bool {
        self.contact(hurt, |_, _| true)
    }

    fn contact(&self, hurt: Rect, mut sprite: impl FnMut(f32, f32) -> bool) -> bool {
        let envelope = if self.sin == 0. {
            self.area
        } else {
            let r = self.extent;
            Rect {
                x: self.center.0 - r,
                y: self.center.1 - r,
                width: 2. * r,
                height: 2. * r,
            }
        };
        if !envelope.overlaps(hurt) {
            return false;
        }
        let source = self.mask.bounds;
        each_contact(envelope, hurt, |x, y| {
            let dx = x - self.center.0;
            let dy = y - self.center.1;
            let u = (self.center.0 + dx * self.cos + dy * self.sin - self.area.x) / self.area.width;
            let v =
                (self.center.1 - dx * self.sin + dy * self.cos - self.area.y) / self.area.height;
            (0.0..1.0).contains(&u)
                && (0.0..1.0).contains(&v)
                && (self.filled
                    || self
                        .mask
                        .contains(source.x + u * source.width, source.y + v * source.height))
                && sprite(x, y)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::OnceLock};

    fn assets() -> &'static Assets {
        static ASSETS: OnceLock<Assets> = OnceLock::new();
        ASSETS.get_or_init(|| {
            Assets::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../sites/sprite-lab/dist"))
                .unwrap()
        })
    }

    #[test]
    fn empty_world_stops_before_reinforcements_and_items_advance() {
        let mut world = World::new();
        let enemies = world.enemies.len();
        world.tick = 299;
        world.step(assets());
        assert_eq!(world.tick, 299);
        assert_eq!(world.enemies.len(), enemies);
        let id = world.join("테스트");
        world.step(assets());
        assert_eq!(world.wave, 1);
        assert_eq!(world.enemies.len(), enemies + 3);
        world.leave(id);
        world.tick = 1799;
        world.step(assets());
        assert_eq!(world.tick, 1799);
        assert_eq!(world.enemies.len(), enemies + 3);
    }

    #[test]
    fn battle_pauses_after_the_last_player_falls_and_resumes_on_respawn() {
        let mut world = World::new();
        let first = world.join("첫 번째");
        let second = world.join("두 번째");
        world.tick = 298;
        world.next_storm_at = Some(300);
        world.next_pickup_at = 300;
        world.pickup = None;
        let down = |world: &mut World, id| {
            let actor = world.players.get_mut(&id).unwrap();
            actor.apply_damage(actor.hp, Impact::Normal(Direction::East), world.tick);
        };
        down(&mut world, first);
        world.step(assets());
        assert_eq!(world.tick, 299);

        down(&mut world, second);
        world.command(
            second,
            Command::Chat {
                text: "부활 대기".into(),
            },
        );
        let enemies = serde_json::to_value(&world.enemies).unwrap();
        let pickups = serde_json::to_value(&world.power_pickups).unwrap();
        world.step(assets());
        let ready_at = world.players[&second].respawn_at.unwrap();
        world.command(second, Command::Respawn);
        assert_eq!(world.players[&second].hp, 0);
        for _ in 0..150 {
            world.step(assets());
        }

        assert!(world.room_tick >= ready_at);
        assert_eq!(world.tick, 299);
        assert_eq!(world.wave, 0);
        assert!(world.pickup.is_none());
        assert_eq!(serde_json::to_value(&world.enemies).unwrap(), enemies);
        assert_eq!(serde_json::to_value(&world.power_pickups).unwrap(), pickups);
        assert!(world.players[&second].bubble.is_none());
        assert!(world.players[&second].pose > 0);

        world.command(second, Command::Respawn);
        assert!(world.players[&second].hp > 0);
        world.step(assets());
        assert_eq!(world.tick, 300);
        assert_eq!(world.wave, 1);
        assert!(world.pickup.is_some());
        let power = serde_json::to_value(&world.power_pickups).unwrap();
        assert_eq!(power["storms"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn player_respawn_limit_survives_rejoining_and_tracks_live_settings() {
        let mut world = World::new();
        world.enemies.clear();
        let character = Character {
            name: "부활 확인".into(),
            role: Role::Swordsman,
            roll: StatRoll::default(),
            overrides: StatOverrides::default(),
        };
        let ally = world.join_character(1, &character).unwrap();
        let mut id = world.join_character(2, &character).unwrap();
        assert!(world.join_character(2, &character).is_none());
        let exhaust_next_life = |world: &mut World, id| {
            let actor = world.players.get_mut(&id).unwrap();
            actor.apply_damage(actor.hp, Impact::Normal(Direction::East), world.tick);
            world.step(assets());
        };
        for left in [1, 0] {
            exhaust_next_life(&mut world, id);
            let deadline = world.players[&id].respawn_at.unwrap();
            world.leave(id);
            id = world.join_character(2, &character).unwrap();
            assert_eq!(world.players[&id].hp, 0);
            assert_eq!(world.players[&id].respawn_at, Some(deadline));
            world.room_tick = deadline;
            world.command(id, Command::Respawn);
            assert_eq!(world.players[&id].respawns_remaining, Some(left));
            assert_eq!(world.players[&id].hp, world.players[&id].max_hp);
        }

        exhaust_next_life(&mut world, id);
        world.room_tick = world.players[&id].respawn_at.unwrap();
        world.command(id, Command::Respawn);
        assert_eq!(world.players[&id].hp, 0);
        assert_eq!(world.players[&ally].respawns_remaining, Some(2));
        world.leave(id);
        id = world.join_character(2, &character).unwrap();
        world.command(id, Command::Respawn);
        assert_eq!(world.players[&id].hp, 0);

        let mut settings = world.settings;
        settings.timings.respawn_limit = 3;
        world.set_settings(settings);
        assert_eq!(world.players[&id].respawns_remaining, Some(1));
        world.command(id, Command::Respawn);
        assert!(world.players[&id].hp > 0);
        assert_eq!(world.players[&id].respawns_remaining, Some(0));
    }

    #[test]
    fn character_name_and_roll_survive_role_change_and_respawn() {
        let mut world = World::new();
        let roll = StatRoll::from_bytes(vec![1; 8]).unwrap();
        let id = world.join_test_character(&Character {
            name: "천둥 몽크".to_owned(),
            role: Role::Monk,
            roll,
            overrides: StatOverrides::default(),
        });
        let ally = world.join("빛의 성자");
        assert_eq!(world.players[&id].role, Role::Monk);
        world.command(id, Command::Role { role: Role::Mage });
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.role, Role::Mage);
        assert_eq!(actor.max_hp, 205);
        actor.hp = 0;
        world.step(assets());
        world.room_tick = world.players[&id].respawn_at.unwrap();
        world.command(id, Command::Respawn);
        let respawned = &world.players[&id];
        assert_eq!(respawned.name.as_deref(), Some("천둥 몽크"));
        assert_eq!(respawned.hp, 205);
        assert_eq!(respawned.stats.as_ref().unwrap().roll.bytes(), &[1; 8]);
        assert_eq!(respawned.speed, roll.stats(Role::Mage).speed);
        assert_eq!(world.players[&ally].name.as_deref(), Some("빛의 성자"));
        assert!(world.enemies.values().all(|enemy| enemy.name.is_none()));
    }

    #[test]
    fn configured_stats_apply_to_online_actors_without_replacing_the_roll() {
        let mut world = World::new();
        let roll = StatRoll::from_bytes(vec![1; 8]).unwrap();
        let overrides: StatOverrides = serde_json::from_value(serde_json::json!({
            "hp": 320, "mp": 155, "speed": 112.5, "armor": 8
        }))
        .unwrap();
        assert!(overrides.valid());
        let id = world.join_test_character(&Character {
            name: "테스트".to_owned(),
            role: Role::Swordsman,
            roll,
            overrides,
        });
        world.command(id, Command::Role { role: Role::Mage });
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.hp, 320);
        assert_eq!(actor.speed, 112.5);
        assert!(actor.spend_mana(23));
        assert_eq!(actor.stats.as_ref().unwrap().mana(), (132, 155));
        actor.hp = 0;
        world.step(assets());
        world.room_tick = world.players[&id].respawn_at.unwrap();
        world.command(id, Command::Respawn);
        assert_eq!(world.players[&id].hp, 320);
        assert_eq!(
            world.players[&id].stats.as_ref().unwrap().roll.bytes(),
            &[1; 8]
        );
    }

    #[test]
    fn character_roll_is_private_in_the_profile_and_world_snapshot() {
        let character = Character {
            name: "바람".to_owned(),
            role: Role::Swordsman,
            roll: StatRoll::from_bytes(vec![1; 8]).unwrap(),
            overrides: StatOverrides::default(),
        };
        assert_eq!(
            serde_json::to_value(character.view()).unwrap(),
            serde_json::json!({"name": "바람", "role": "swordsman"})
        );
        let mut world = World::new();
        let id = world.join_test_character(&character);
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.max_hp, 205);
        actor.hp = 1;
        assert!(actor.spend_mana(64));
        actor.sanctuary_heal = Some(SanctuaryHeal { tick: 5 });
        let snapshot = serde_json::to_value(world).unwrap();
        let player = &snapshot["players"][id.to_string()];
        assert_eq!(player["hp"], 1);
        assert_eq!(player["maxHp"], 100);
        assert_eq!(
            player["mana"],
            serde_json::json!({
                "percent": 15, "canUltimate": true, "canSuper": false
            })
        );
        assert_eq!(player["sanctuaryHeal"], serde_json::json!({ "tick": 5 }));
        for key in ["speed", "stats", "roll", "maxMp", "allocation", "bonuses"] {
            assert!(player.get(key).is_none(), "{key} was serialized");
        }
    }

    fn input(
        world: &mut World,
        id: u32,
        seq: u32,
        direction: Option<Direction>,
        action: Option<Action>,
    ) {
        world.command(
            id,
            Command::Input {
                seq,
                direction,
                action,
            },
        );
    }

    #[test]
    fn mana_blocks_casts_and_recovers_at_the_server_tick_rate() {
        let (mut world, id) = training(Role::Swordsman, 216.);
        assert!(world.players.get_mut(&id).unwrap().spend_mana(60));

        input(&mut world, id, 1, None, Some(Action::Super));
        assert_eq!(world.players[&id].motion, Motion::Idle);
        assert_eq!(world.players[&id].super_ms, 0);

        input(&mut world, id, 2, None, Some(Action::Ultimate));
        assert_eq!(world.players[&id].motion, Motion::Ultimate);
        let mana = |world: &World| world.players[&id].stats.as_ref().unwrap().mana();
        assert_eq!(mana(&world), (0, 72));
        for _ in 0..30 {
            world.step(assets());
        }
        assert_eq!(mana(&world), (7, 72));
        assert_eq!(world.players[&id].max_hp, PLAYER_HP);
        step_until(&mut world, |world| world.players[&id].motion.looping());
        let scaled_mp = (world.tick * 7 * 112 / 72) / 30;
        world.command(id, Command::Role { role: Role::Mage });
        assert_eq!(mana(&world), (scaled_mp as u16, 112));
    }

    #[test]
    fn an_enemy_swing_rolls_evasion_only_once() {
        use rand::Rng;

        let (mut world, id) = training(Role::Swordsman, 216.);
        let enemy_id = world.id();
        let mut enemy = Actor::new(enemy_id, Role::Monk, 237., 211., 30);
        enemy.rest = 10_000.;
        enemy.start(Motion::Attack, Direction::West);
        world.enemies.insert(enemy_id, enemy);
        world.combat_rng = (0..)
            .map(StdRng::seed_from_u64)
            .find(|rng| rng.clone().random_bool(world.settings.combat.evasion(5)))
            .unwrap();
        step_until(&mut world, |world| {
            world.enemies[&enemy_id].contacts.contains(&id)
        });
        assert!(matches!(
            world.players[&id]
                .combat_notice
                .as_ref()
                .map(|notice| &notice.effect),
            Some(CombatEffect::Evade)
        ));
        let after_contact = world.combat_rng.clone().random::<u64>();
        for _ in 0..12 {
            world.step(assets());
        }
        assert_eq!(world.combat_rng.random::<u64>(), after_contact);
        assert_eq!(world.players[&id].hp, PLAYER_HP);
    }

    fn training(role: Role, x: f32) -> (World, u32) {
        let mut world = World::new();
        world.enemies.clear();
        let id = world.join("테스트");
        world.command(id, Command::Role { role });
        let actor = world.players.get_mut(&id).unwrap();
        actor.x = x;
        actor.direction = Direction::East;
        (world, id)
    }

    fn step_until(world: &mut World, mut ready: impl FnMut(&World) -> bool) {
        assert!((0..45).any(|_| {
            world.step(assets());
            ready(world)
        }));
    }

    fn attack_press(world: &mut World, id: u32) {
        let seq = world.players[&id].ack + 1;
        input(world, id, seq, None, Some(Action::Attack));
    }

    #[test]
    fn each_air_combo_stage_requires_its_own_press_after_a_hit() {
        for role in [Role::Swordsman, Role::Mage, Role::Monk, Role::Saint] {
            let (mut world, id) = training(role, 245.);
            world.targets.truncate(1);
            input(&mut world, id, 1, None, Some(Action::Jump));
            world.step(assets());
            let start = world.tick;
            input(&mut world, id, 2, None, Some(Action::Attack));
            for (index, motion) in [Motion::AirAttack, Motion::AirVertical, Motion::AirFinish]
                .into_iter()
                .enumerate()
            {
                if index > 0 {
                    attack_press(&mut world, id);
                }
                step_until(&mut world, |world| world.players[&id].motion == motion);
                assert!(world.players[&id].jump_ms.is_some(), "{role:?} {motion:?}");
                assert!(
                    (0..40).any(|_| {
                        world.step(assets());
                        world.players[&id].hit_event > index as u32
                    }),
                    "{role:?} {motion:?} missed the practice target"
                );
            }
            assert!(
                world.tick - start <= 10,
                "{role:?} took {} ticks",
                world.tick - start
            );
            step_until(&mut world, |world| world.players[&id].jump_ms.is_none());
            assert_eq!(world.tick, 14);
            assert_eq!(world.players[&id].hit_event, 3);
        }
    }

    #[test]
    fn air_attacks_miss_far_targets_even_with_range_buffs() {
        for role in [Role::Swordsman, Role::Mage] {
            let (mut world, id) = training(role, 216.);
            world.targets.truncate(1);
            let actor = world.players.get_mut(&id).unwrap();
            actor.surge = Some(Surge::default());
            actor.surge.as_mut().unwrap().until = 40;
            actor.growth_until = 40;
            input(&mut world, id, 1, None, Some(Action::Jump));
            input(&mut world, id, 2, None, Some(Action::Attack));
            for seq in 3..=16 {
                world.step(assets());
                let player = &world.players[&id];
                assert!(!matches!(
                    player.motion,
                    Motion::AirVertical | Motion::AirFinish
                ));
                if player.jump_ms.is_some() {
                    input(&mut world, id, seq, None, Some(Action::Attack));
                }
            }
            let player = &world.players[&id];
            assert!(player.jump_ms.is_none() && player.combo.is_none());
            assert_eq!(player.hit_event, 0);
            input(&mut world, id, 17, None, Some(Action::Attack));
            assert_eq!(world.players[&id].motion, Motion::Attack);
        }
    }

    #[test]
    fn air_combo_stops_when_second_attack_misses() {
        let (mut world, id) = training(Role::Swordsman, 245.);
        world.targets.truncate(1);
        input(&mut world, id, 1, None, Some(Action::Jump));
        input(&mut world, id, 2, None, Some(Action::Attack));
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        world.targets[0].x += 140.;
        attack_press(&mut world, id);
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::AirVertical
        });
        for _ in 0..14 {
            world.step(assets());
            assert_ne!(world.players[&id].motion, Motion::AirFinish);
        }
        assert_eq!(world.players[&id].hit_event, 1);
    }

    #[test]
    fn ground_combo_plays_followup_swings_at_ninety_percent_of_the_opener() {
        let (mut world, id) = training(Role::Swordsman, 250.);
        let opener = assets().clip(Role::Swordsman, Direction::East, Motion::Attack);
        for motion in [Motion::AttackVertical, Motion::AttackLift] {
            let followup = assets().clip(Role::Swordsman, Direction::East, motion);
            assert!((followup.duration * 0.9 - opener.duration).abs() < 0.01);
            assert_eq!(followup.pose(145., false), 0);
            assert!(followup.frames[followup.pose(167., false)].hitbox.is_some());
        }
        let started = world.tick;
        input(&mut world, id, 1, None, Some(Action::Attack));
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        let first_hit = world.tick;
        assert_eq!(first_hit - started, 5);
        attack_press(&mut world, id);
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::AttackVertical
        });
        assert_eq!(world.players[&id].hit_event, 1);
        step_until(&mut world, |world| world.players[&id].hit_event == 2);
        let second_hit = world.tick;
        assert_eq!(second_hit - first_hit, 8);
        attack_press(&mut world, id);
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::AttackLift
        });
        step_until(&mut world, |world| world.players[&id].hit_event == 3);
        assert_eq!(world.tick - second_hit, 8);
        assert!(world.targets[0].flash > 0.);

        let (mut world, id) = training(Role::Swordsman, 210.);
        input(&mut world, id, 1, None, Some(Action::Attack));
        step_until(&mut world, |world| world.players[&id].combo.is_none());
        assert_eq!(world.players[&id].hit_event, 0);
        input(&mut world, id, 2, None, Some(Action::Attack));
        assert_eq!(world.players[&id].motion, Motion::Attack);
    }

    #[test]
    fn dash_combo_keeps_running_and_waits_for_each_hit() {
        let (mut world, id) = training(Role::Swordsman, 207.);
        world.targets[1].x = 322.;
        world.targets[1].y = 211.;
        input(&mut world, id, 1, None, Some(Action::Dash));
        input(&mut world, id, 2, None, Some(Action::Attack));
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        let first_hit = world.tick;
        attack_press(&mut world, id);
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::DashVertical
        });
        step_until(&mut world, |world| world.players[&id].combo_confirmed);
        assert!(world.players[&id].vx > 200.);
        attack_press(&mut world, id);
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::DashLift
        });
        assert_eq!(world.tick - first_hit, 7);
    }

    #[test]
    fn ground_combo_stops_after_a_missed_second_strike() {
        let (mut world, id) = training(Role::Swordsman, 250.);
        input(&mut world, id, 1, None, Some(Action::Attack));
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        world.targets[0].x += 140.;
        attack_press(&mut world, id);
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::AttackVertical
        });
        step_until(&mut world, |world| {
            assert_ne!(world.players[&id].motion, Motion::AttackLift);
            world.players[&id].combo.is_none()
        });
        assert_eq!(world.players[&id].hit_event, 1);
        attack_press(&mut world, id);
        assert_eq!(world.players[&id].motion, Motion::Attack);
    }

    #[test]
    fn mage_chain_waits_for_a_projectile_after_the_animation() {
        let (mut world, id) = training(Role::Mage, 184.);
        input(&mut world, id, 1, None, Some(Action::Attack));
        step_until(&mut world, |world| !world.shots.is_empty());
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::Idle && !world.shots.is_empty()
        });
        assert!(!world.players[&id].combo_confirmed);
        attack_press(&mut world, id);
        assert!(!world.players[&id].combo.unwrap().requested);
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        assert_ne!(world.players[&id].motion, Motion::AttackVertical);
        attack_press(&mut world, id);
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::AttackVertical
        });
        assert_eq!(world.players[&id].hit_event, 1);
        let (mut world, id) = training(Role::Mage, 269.);
        world.targets[1].x = 100.;
        world.players.get_mut(&id).unwrap().direction = Direction::West;
        input(&mut world, id, 1, None, Some(Action::Attack));
        step_until(&mut world, |world| !world.shots.is_empty());
        step_until(&mut world, |world| world.players[&id].combo.is_none());
        assert_eq!(world.players[&id].hit_event, 0);
    }

    #[test]
    fn rising_strikes_advance_and_launch_every_target_once() {
        for role in [Role::Swordsman, Role::Monk] {
            let (mut world, id) = training(role, 216.);
            world.targets.clear();
            let mut victims = Vec::new();
            for x in [238., 253., 270.] {
                let enemy = world.id();
                let mut target = Actor::new(enemy, Role::Swordsman, x, 211., 200);
                target.speed = 0.;
                target.rest = 10000.;
                world.enemies.insert(enemy, target);
                victims.push(enemy);
            }
            input(&mut world, id, 1, None, Some(Action::Ultimate));
            let mut lifted = BTreeSet::new();
            let mut hit_counts = [0; 3];
            for _ in 0..30 {
                let before: Vec<_> = victims.iter().map(|id| world.enemies[id].hp).collect();
                world.step(assets());
                for (index, &victim) in victims.iter().enumerate() {
                    hit_counts[index] += u8::from(world.enemies[&victim].hp < before[index]);
                    if world.enemies[&victim].elevation > 0. {
                        lifted.insert(victim);
                    }
                }
            }
            assert!((270. ..285.).contains(&world.players[&id].x));
            assert_eq!(world.players[&id].motion, Motion::Idle);
            assert_eq!(lifted.len(), victims.len());
            for (victim, origin) in victims.iter().zip([238., 253., 270.]) {
                assert!(world.enemies[victim].hp < 200);
                assert!(world.enemies[victim].x > origin + 35.);
            }
            assert_eq!(hit_counts, [1, 1, 1]);
            assert!(world.players[&id].ultimate_ms > 0);
            assert!(world.shots.is_empty());
        }
    }

    #[test]
    fn swordsman_whirlwind_delivers_one_reduced_burst_per_target() {
        let (mut world, id) = training(Role::Swordsman, 216.);
        world.targets.clear();
        let mut settings = world.settings;
        settings.combat.critical_per_luck = 0.;
        world.set_settings(settings);
        let enemy_id = world.id();
        let mut enemy = Actor::new(enemy_id, Role::Swordsman, 238., 211., 200);
        enemy.speed = 0.;
        enemy.rest = 10000.;
        world.enemies.insert(enemy_id, enemy);
        input(&mut world, id, 1, None, Some(Action::Super));
        assert_eq!(world.players[&id].stats.as_ref().unwrap().mana().0, 49);
        assert_eq!(world.players[&id].super_ms, 5000);
        let mut hits = 0;
        for _ in 0..45 {
            let before = world.enemies[&enemy_id].hp;
            world.step(assets());
            hits += u8::from(world.enemies[&enemy_id].hp < before);
        }
        assert_eq!(hits, 1);
        assert_eq!(world.enemies[&enemy_id].hp, 193);
    }

    #[test]
    fn saint_protection_blocks_damage_for_two_seconds_while_allowing_movement_and_attacks() {
        let (mut world, id) = training(Role::Saint, 216.);
        world.targets.clear();
        world.arena.layout.obstacles.clear();
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        let actor = &mut world.players.get_mut(&id).unwrap();
        assert_eq!(actor.protection_ms, 2000);
        assert_eq!(actor.ultimate_ms, 6000);
        assert_eq!(actor.stats.as_ref().unwrap().mana().0, 84);
        assert_eq!(actor.motion, Motion::Idle);
        assert!(
            serde_json::to_value(&actor).unwrap()["immune"]
                .as_bool()
                .unwrap()
        );
        for impact in [
            Impact::Normal(Direction::West),
            Impact::Storm(Direction::West),
            Impact::Seal(Direction::West),
        ] {
            assert!(!actor.damage(20, impact, world.tick));
        }
        input(&mut world, id, 2, None, Some(Action::Attack));
        assert_eq!(world.players[&id].motion, Motion::Attack);
        input(&mut world, id, 3, Some(Direction::East), None);
        for _ in 0..61 {
            world.step(assets());
        }
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.protection_ms, 0);
        assert!(actor.x > 216.);
        assert!(actor.ultimate_ms > 3000);
        assert!(actor.damage(2, Impact::Normal(Direction::West), world.tick));
        let hp = actor.hp;
        input(&mut world, id, 4, None, Some(Action::Ultimate));
        assert_eq!(world.players[&id].protection_ms, 0);
        assert_eq!(world.players[&id].hp, hp);
    }

    #[test]
    fn respawn_protection_blocks_all_damage_for_five_seconds_even_after_actions() {
        let (mut world, id) = training(Role::Saint, 216.);
        world.arena.layout.obstacles.clear();
        world.players.get_mut(&id).unwrap().hp = 0;
        world.players.get_mut(&id).unwrap().respawn_at = Some(world.room_tick);
        world.command(id, Command::Respawn);
        assert_eq!(world.players[&id].protection_ms, 5000);
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        assert_eq!(world.players[&id].protection_ms, 5000);
        input(
            &mut world,
            id,
            2,
            Some(Direction::East),
            Some(Action::Attack),
        );
        let start_x = world.players[&id].x;
        for _ in 0..150 {
            let actor = world.players.get_mut(&id).unwrap();
            assert!(actor.visible_immunity());
            for impact in [
                Impact::Normal(Direction::West),
                Impact::Storm(Direction::West),
                Impact::Seal(Direction::West),
            ] {
                assert!(!actor.damage(20, impact, world.tick));
            }
            // Ground hazards check with MAX to bypass ordinary hit recovery.
            assert!(!actor.can_take_damage(Impact::Normal(Direction::West), u64::MAX));
            world.step(assets());
        }
        assert!(world.players[&id].x > start_x);
        for _ in 0..3 {
            world.step(assets());
        }
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.protection_ms, 0);
        assert!(actor.damage(20, Impact::Normal(Direction::West), world.tick));
    }

    #[test]
    fn teammate_rescue_and_checkpoint_restart_grant_five_second_immunity() {
        for hp_percent in [40, 100] {
            let (mut world, id) = training(Role::Swordsman, 216.);
            let actor = world.players.get_mut(&id).unwrap();
            actor.hp = 0;
            fortress::restore(actor, SPAWN, hp_percent, world.tick);
            assert_eq!(actor.protection_ms, 5000);
            assert!(!actor.damage(20, Impact::Storm(Direction::West), world.tick));
        }
    }

    #[test]
    fn other_roles_keep_stationary_ultimate_movement() {
        for role in [Role::Mage] {
            let (mut world, id) = training(role, 216.);
            input(
                &mut world,
                id,
                1,
                Some(Direction::East),
                Some(Action::Ultimate),
            );
            for _ in 0..8 {
                world.step(assets());
            }
            assert_eq!(world.players[&id].x, 216., "{role:?}");
        }
    }

    #[test]
    fn launch_elevates_an_enemy_and_preserves_its_cooldown() {
        let (mut world, id) = training(Role::Mage, 216.);
        let enemy = world.id();
        let mut target = Actor::new(enemy, Role::Swordsman, 238., 211., 60);
        target.speed = 0.;
        target.rest = 10000.;
        world.enemies.insert(enemy, target);
        input(&mut world, id, 1, None, Some(Action::Launch));
        step_until(&mut world, |world| world.enemies[&enemy].elevation > 5.);
        assert!(world.enemies[&enemy].hp < 60);
        assert!(world.shots.is_empty());
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::Idle
        });
        input(&mut world, id, 2, None, Some(Action::Launch));
        assert_eq!(world.players[&id].motion, Motion::Idle);
        assert!(world.players[&id].launch_cooldown_ms > 0);
    }

    #[test]
    fn every_class_is_knocked_back_on_every_third_basic_hit() {
        for role in [Role::Swordsman, Role::Mage, Role::Monk, Role::Saint] {
            for player in [false, true] {
                for technique in [false, true] {
                    let mut victim = if player {
                        Actor::new_player(1, role, 250., 211.)
                    } else {
                        Actor::new(1, role, 250., 211., 200)
                    };
                    let impact = if technique {
                        Impact::Technique {
                            direction: Direction::East,
                            chain: None,
                            basic: true,
                            lift: false,
                            shove: Some(0.),
                        }
                    } else {
                        Impact::Normal(Direction::East)
                    };
                    for hit in 1..=6 {
                        // Keep stagger protection active to verify the third hit still pushes players.
                        victim.stagger_until = 1000;
                        assert!(victim.damage(2, impact, hit * 10));
                        if hit % 3 == 0 {
                            assert_eq!(victim.motion, Motion::Knockback);
                            assert_eq!(victim.impulse, (11., 0.));
                            assert_eq!(victim.basic_hits, 0);
                        } else {
                            assert_eq!(victim.basic_hits, (hit % 3) as u8);
                            if !player {
                                assert_eq!(victim.motion, Motion::Hit);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn boss_trait_blocks_knockback_and_launch_while_preserving_damage() {
        let launch = Impact::Technique {
            direction: Direction::East,
            chain: None,
            basic: false,
            lift: true,
            shove: Some(32.),
        };
        let super_hit = Impact::Super {
            origin: [230., 211.],
            facing: Direction::East,
        };
        for encounter in [Encounter::Boss, Encounter::RuinGuardian] {
            let mut boss = encounter.spawn(1, 250., 211.);
            assert_eq!(
                serde_json::to_value(&boss).unwrap()["knockbackImmune"],
                true
            );
            for impact in [Impact::Normal(Direction::East), launch, super_hit] {
                let hp = boss.hp;
                boss.apply_damage(5, impact, 60);
                assert_eq!(boss.hp, hp - 5);
                assert_eq!(boss.motion, Motion::Hit);
                assert_eq!(boss.impulse, (0., 0.));
                assert_eq!(boss.lift_ms, None);
            }
            boss.apply_damage(boss.hp, super_hit, 70);
            assert_eq!(boss.motion, Motion::Down);
            assert_eq!(boss.impulse, (0., 0.));
        }

        let normal = Actor::new(1, Role::Swordsman, 250., 211., 10);
        let elite = Encounter::Elite.spawn(2, 250., 211.);
        for mut enemy in [normal, elite] {
            let hp = enemy.hp;
            enemy.apply_damage(5, launch, 60);
            assert_eq!(enemy.hp, hp - 5);
            assert_eq!(enemy.motion, Motion::Knockback);
            assert!(enemy.impulse.0 > 0.);
            assert_eq!(enemy.lift_ms, Some(0.));
        }
    }

    #[test]
    fn transformation_is_exclusive_to_scenario_even_when_full_xp_is_forged() {
        for mode in [RoomMode::Survival, RoomMode::Pvp, RoomMode::Scenario] {
            let mut world = World::for_mode(mode);
            let id = world.join("변신 모드 검증");
            let actor = world.players.get_mut(&id).unwrap();
            assert_eq!(actor.surge.is_some(), mode == RoomMode::Scenario);
            actor.surge = Some(Surge::default());
            actor.grant_experience(100);
            input(&mut world, id, 1, None, Some(Action::Transform));
            assert_eq!(
                world.players[&id].surge_active(),
                mode == RoomMode::Scenario
            );
        }
    }

    #[test]
    fn mixed_defeats_award_experience_once_and_surge_expires_without_free_healing() {
        let (mut world, id) = training(Role::Swordsman, 216.);
        world.mode = RoomMode::Scenario;
        let actor = world.players.get_mut(&id).unwrap();
        actor.surge = Some(Surge::default());
        actor.hp = 125;
        assert!(actor.spend_mana(36));
        let speed = actor.speed;
        for encounter in [None, Some(Encounter::Elite), Some(Encounter::Boss)] {
            let enemy_id = world.id();
            let mut enemy = Actor::new(enemy_id, Role::Mage, 290., 211., 10);
            enemy.encounter = encounter;
            enemy.hp = 0;
            enemy.defeated_at = 1;
            world.enemies.insert(enemy_id, enemy);
        }
        world.step(assets());
        assert_eq!(world.best_record().score, 600);
        assert_eq!(
            serde_json::to_value(&world.players[&id]).unwrap()["surge"]["xp"],
            65
        );
        world.step(assets());
        assert_eq!(world.best_record().score, 600);
        assert_eq!(
            serde_json::to_value(&world.players[&id]).unwrap()["surge"]["xp"],
            65
        );

        input(&mut world, id, 1, None, Some(Action::Transform));
        let actor = world.players.get_mut(&id).unwrap();
        assert!(!actor.surge_active());
        actor.grant_experience(50);
        assert!(!actor.surge_active());
        assert_eq!(serde_json::to_value(&*actor).unwrap()["surge"]["xp"], 100);
        assert_eq!((actor.hp, actor.max_hp), (125, 200));
        input(&mut world, id, 2, None, Some(Action::Transform));
        let end = world.players[&id].surge.unwrap().until;
        assert_eq!(end, world.tick + 150);
        world.tick += 1;
        input(&mut world, id, 3, None, Some(Action::Transform));
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.surge.unwrap().until, end);
        assert!((actor.speed - speed * 2.).abs() < 0.001);
        assert_eq!((actor.hp, actor.max_hp), (250, 400));
        assert_eq!(actor.stats.as_ref().unwrap().mana(), (72, 144));
        assert!(!actor.damage(25, Impact::Normal(Direction::East), world.tick));
        actor.grant_experience(80);
        actor.expire_surge(end - 1);
        assert!(actor.surge_active());
        actor.expire_surge(end);
        assert!(!actor.surge_active());
        assert_eq!((actor.hp, actor.max_hp), (125, 200));
        assert_eq!(actor.stats.as_ref().unwrap().mana(), (36, 72));
        assert!(actor.damage(1, Impact::Normal(Direction::East), end));
        assert_eq!(serde_json::to_value(actor).unwrap()["surge"]["xp"], 0);
    }

    #[test]
    fn surge_extends_melee_projectile_and_ground_contacts() {
        for (role, x, target_x, action) in [
            (Role::Swordsman, 217., 300., Action::Attack),
            (Role::Mage, 55., 280., Action::Attack),
            (Role::Monk, 216., 360., Action::Super),
        ] {
            let (mut world, id) = training(role, x);
            world.targets[0].x = target_x;
            world.targets[1].x = 29.;
            input(&mut world, id, 1, None, Some(action));
            for _ in 0..75 {
                world.step(assets());
                assert_eq!(world.targets[0].flash, 0., "{role:?} reached without surge");
            }
            world.mode = RoomMode::Scenario;
            let actor = world.players.get_mut(&id).unwrap();
            actor.surge = Some(Surge::default());
            actor.super_ms = 0;
            actor.grant_experience(100);
            input(&mut world, id, 2, None, Some(Action::Transform));
            input(&mut world, id, 3, None, Some(action));
            assert!(
                (0..120).any(|_| {
                    world.step(assets());
                    world.targets[0].flash > 0.
                }),
                "{role:?} missed the target within the extended range"
            );
        }
    }

    #[test]
    fn player_strikes_scale_both_dimensions_without_shrinking_enemy_strikes() {
        let mut actor = Actor::new_player(1, Role::Swordsman, 216., 211.);
        for direction in [
            Direction::East,
            Direction::West,
            Direction::North,
            Direction::South,
            Direction::Northeast,
        ] {
            actor.direction = direction;
            for motion in [
                Motion::Attack,
                Motion::AttackVertical,
                Motion::AttackLift,
                Motion::DashAttack,
                Motion::DashVertical,
                Motion::DashLift,
                Motion::AirAttack,
                Motion::Launch,
                Motion::Ultimate,
                Motion::Whirlwind,
            ] {
                actor.motion = motion;
                let (area, mask) = assets()
                    .clip(actor.role, direction, motion)
                    .attack_peak()
                    .unwrap();
                let player_area = Contact::new(&actor, area, mask, true).area;
                let enemy_area = Contact::new(&actor, area, mask, false).area;
                let reach = if motion == Motion::Whirlwind || motion.air_strike() {
                    1.
                } else if motion.basic_attack() {
                    1.18 * 1.45
                } else {
                    1.18
                };
                let horizontal = matches!(direction.source(), Direction::East | Direction::West);
                let (forward, lateral) = if horizontal {
                    (
                        player_area.width / area.width,
                        player_area.height / area.height,
                    )
                } else {
                    (
                        player_area.height / area.height,
                        player_area.width / area.width,
                    )
                };
                assert!((forward - reach * 0.85).abs() < 0.0001);
                assert!((lateral - 0.85).abs() < 0.0001);
                assert_eq!(
                    (enemy_area.width, enemy_area.height),
                    (area.width, area.height)
                );
            }
        }
    }

    #[test]
    fn player_basic_slash_misses_at_the_old_edge_and_hits_up_close() {
        for (x, expected) in [(219., false), (230., true)] {
            let (mut world, id) = training(Role::Swordsman, x);
            input(&mut world, id, 1, None, Some(Action::Attack));
            let hit = (0..16).any(|_| {
                world.step(assets());
                world.targets[0].flash > 0.
            });
            assert_eq!(hit, expected);
        }
    }

    #[test]
    fn player_mage_basic_shot_has_a_bounded_longer_reach() {
        for (x, expected) in [(125., false), (145., true)] {
            let (mut world, id) = training(Role::Mage, x);
            world.targets[1].x = 65.;
            input(&mut world, id, 1, None, Some(Action::Attack));
            let hit = (0..45).any(|_| {
                world.step(assets());
                world.targets[0].flash > 0.
            });
            assert_eq!(hit, expected);
        }
    }

    #[test]
    fn monk_first_wave_uses_the_reduced_radius() {
        let (mut world, id) = training(Role::Monk, 216.);
        world.targets[0].x = 278.;
        world.targets[1] = TrainingTarget {
            x: 262.,
            y: 211.,
            flash: 0.,
        };
        input(&mut world, id, 1, None, Some(Action::Super));
        step_until(&mut world, |world| world.targets[1].flash > 0.);
        assert_eq!(world.targets[0].flash, 0.);
        assert_eq!(world.players[&id].hit_event, 1);
    }

    #[test]
    fn growth_enables_side_melee_contact_only_during_its_duration() {
        for boosted in [false, true] {
            let (mut world, id) = training(Role::Swordsman, 220.);
            world.targets[0].x = 247.;
            world.targets[0].y = 227.;
            let actor = world.players.get_mut(&id).unwrap();
            actor.y = 200.;
            actor.growth_until = if boosted { 300 } else { 0 };
            input(&mut world, id, 1, None, Some(Action::Attack));
            let mut flashed = false;
            for _ in 0..12 {
                world.step(assets());
                flashed |= world.targets[0].flash > 0.;
                if flashed {
                    break;
                }
            }
            assert_eq!(world.players[&id].hit_event, u32::from(boosted));
            assert_eq!(flashed, boosted);
        }
    }

    #[test]
    fn critical_area_hits_share_one_attacker_hit_notice() {
        let (mut world, id) = training(Role::Monk, 216.);
        let mut settings = world.settings;
        settings.combat.critical_per_luck = 1.;
        settings.combat.critical_cap = 100.;
        world.set_settings(settings);
        let attacker = world.players.get_mut(&id).unwrap();
        attacker.stats.as_mut().unwrap().overrides =
            serde_json::from_value(serde_json::json!({"luck": 100})).unwrap();
        attacker.refresh_player_profile();
        for x in [204., 238.] {
            let enemy_id = world.id();
            let mut enemy = Actor::new(enemy_id, Role::Swordsman, x, 211., 100);
            enemy.rest = 10_000.;
            world.enemies.insert(enemy_id, enemy);
        }
        input(&mut world, id, 1, None, Some(Action::Super));
        step_until(&mut world, |world| {
            world.enemies.values().all(|enemy| enemy.hp < 100)
        });
        let attacker = &world.players[&id];
        assert_eq!(attacker.hit_event, 1);
        assert!(attacker.hit_critical);
        assert!(world.enemies.values().all(|enemy| matches!(
            enemy.combat_notice,
            Some(CombatNotice {
                effect: CombatEffect::Critical,
                ..
            })
        )));
    }

    #[test]
    fn boosted_mage_shots_share_one_cast_and_one_hit_event() {
        let (mut world, id) = training(Role::Mage, 184.);
        world.players.get_mut(&id).unwrap().growth_until = 300;
        input(&mut world, id, 1, None, Some(Action::Attack));
        step_until(&mut world, |world| world.shots.len() == 3);
        assert_eq!(world.projectile_casts.len(), 1);
        assert_eq!(world.shots.iter().filter(|shot| shot.side).count(), 2);
        assert!(world.shots.iter().any(|shot| shot.vy > 0.));
        assert!(world.shots.iter().any(|shot| shot.vy < 0.));
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        input(&mut world, id, 2, None, Some(Action::Jump));
        assert_eq!(world.players[&id].motion, Motion::Jump);
        step_until(&mut world, |world| world.shots.is_empty());
        assert_eq!(world.players[&id].hit_event, 1);
        assert!(world.projectile_casts.is_empty());
    }

    #[test]
    fn movement_uses_collision_and_rejects_replayed_input() {
        let mut world = World::new();
        world.enemies.clear();
        let id = world.join("테스트");
        let actor = world.players.get_mut(&id).unwrap();
        actor.y = 160.;
        input(&mut world, id, 2, Some(Direction::North), None);
        input(&mut world, id, 1, Some(Direction::South), None);
        for _ in 0..35 {
            world.step(assets());
        }
        let actor = &world.players[&id];
        assert_eq!(actor.ack, 2);
        assert_eq!(actor.x, 216.);
        assert!(
            (141. ..144.).contains(&actor.y),
            "fountain blocks movement at {}",
            actor.y
        );
        assert_eq!(actor.vy, 0.);
        assert!(
            serde_json::from_str::<Command>(r#"{"type":"input","seq":3,"x":0,"hp":200}"#).is_err()
        );
    }

    #[test]
    fn server_applies_contact_damage_once_per_attack() {
        let mut world = World::new();
        world.enemies.clear();
        let id = world.join("테스트");
        let target_id = world.id();
        let far_id = world.id();
        for (enemy_id, x) in [(target_id, 238.), (far_id, 350.)] {
            let mut enemy = Actor::new(enemy_id, Role::Monk, x, 211., 30);
            enemy.speed = 0.;
            enemy.rest = 10_000.;
            world.enemies.insert(enemy_id, enemy);
        }
        input(
            &mut world,
            id,
            1,
            Some(Direction::East),
            Some(Action::Attack),
        );
        input(&mut world, id, 2, None, None);
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        assert_eq!(world.enemies[&target_id].hp, 26);
        assert_eq!(world.enemies[&target_id].x, 238.);
        for _ in 0..20 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].hit_event, 1);
        assert_eq!(world.enemies[&target_id].hp, 26);
        assert_eq!(world.enemies[&target_id].x, 238.);
        attack_press(&mut world, id);
        step_until(&mut world, |world| world.players[&id].hit_event == 2);
        attack_press(&mut world, id);
        step_until(&mut world, |world| world.players[&id].hit_event == 3);
        assert_eq!(world.enemies[&target_id].hp, 18);
        assert_eq!(world.enemies[&target_id].motion, Motion::Knockback);
        world.step(assets());
        assert!(world.enemies[&target_id].x > 238.);
        assert_eq!(world.enemies[&far_id].hp, 30);
        // Let the third hit's lift and shove settle before testing a fresh enemy swing.
        for _ in 0..16 {
            world.step(assets());
        }

        let enemy = world.enemies.get_mut(&target_id).unwrap();
        enemy.x = 237.;
        enemy.start(Motion::Attack, Direction::West);
        for _ in 0..20 {
            world.step(assets());
        }
        assert!(world.players[&id].hp < PLAYER_HP);
    }

    #[test]
    fn dash_and_attack_are_processed_in_input_order() {
        let mut world = World::new();
        let id = world.join("테스트");
        input(
            &mut world,
            id,
            1,
            Some(Direction::Northeast),
            Some(Action::Dash),
        );
        input(
            &mut world,
            id,
            2,
            Some(Direction::Northeast),
            Some(Action::Attack),
        );
        world.step(assets());
        let actor = &world.players[&id];
        assert_eq!(actor.direction, Direction::Northeast);
        assert_eq!(actor.motion, Motion::DashAttack);
        assert!(actor.x > 221. && actor.y < 206.);
    }

    #[test]
    fn online_walk_and_dash_use_the_scaled_server_speed() {
        let mut world = World::new();
        assert!((world.enemies.values().next().unwrap().speed - 30.24).abs() < 0.01);
        world.enemies.clear();
        let id = world.join("테스트");
        input(&mut world, id, 1, Some(Direction::East), None);
        world.step(assets());
        assert!((world.players[&id].vx - 73.8).abs() < 0.01);
        input(&mut world, id, 2, Some(Direction::East), Some(Action::Dash));
        world.step(assets());
        assert!((world.players[&id].vx - 73.8 * 3.15).abs() < 0.01);
    }

    #[test]
    fn enlarged_courtyard_is_walkable_up_to_its_edges() {
        let layout = ArenaLayout::training();
        let mut actor = Actor::new_player(1, Role::Swordsman, 406., 235.);
        actor.translate(&layout, 12., 12.);
        assert_eq!((actor.x, actor.y), (418., 247.));

        actor.translate(&layout, 100., 100.);
        assert_eq!((actor.x, actor.y), (454., 267.));
        assert!(layout.walkable(actor.x, actor.y));
        assert!(!layout.walkable(actor.x + 1., actor.y));
        assert!(!layout.walkable(actor.x, actor.y + 1.));
        assert!(!layout.walkable(216., 122.));
    }

    #[test]
    fn roll_escapes_hitstun_and_keeps_immunity_until_the_animation_ends() {
        let (mut world, id) = training(Role::Swordsman, 216.);
        let hit = Impact::Normal(Direction::West);
        assert!(
            world
                .players
                .get_mut(&id)
                .unwrap()
                .damage(4, hit, world.tick)
        );
        input(&mut world, id, 1, None, Some(Action::Roll));
        assert_eq!(world.players[&id].motion, Motion::Roll);
        for _ in 0..3 {
            world.step(assets());
        }
        assert!(world.players[&id].x > 231.);
        assert!(world.players[&id].immune);
        assert!(
            !world
                .players
                .get_mut(&id)
                .unwrap()
                .damage(4, hit, world.tick)
        );
        for _ in 0..5 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].motion, Motion::Roll);
        assert!(world.players[&id].motion_ms > ROLL_TRAVEL_MS);
        assert!((world.players[&id].x - (216. + 63.96)).abs() < 0.01);
        assert!(
            !world
                .players
                .get_mut(&id)
                .unwrap()
                .damage(4, hit, world.tick)
        );
        step_until(&mut world, |world| {
            world.players[&id].motion == Motion::Idle
        });
        assert!(!world.players[&id].immune);
        input(&mut world, id, 2, None, Some(Action::Roll));
        assert_eq!(world.players[&id].motion, Motion::Idle);
        assert!(
            world
                .players
                .get_mut(&id)
                .unwrap()
                .damage(4, hit, world.tick)
        );
    }

    #[test]
    fn expanded_scenario_opens_both_passages_in_every_area() {
        for (scenario_id, boss) in [
            (ScenarioId::Ruins, Encounter::RuinGuardian),
            (ScenarioId::Marsh, Encounter::MireColossus),
            (ScenarioId::Glacier, Encounter::GlacierWarden),
            (ScenarioId::Eclipse, Encounter::RuinGuardian),
        ] {
            let stages = scenario_id.stages();
            let mut world = World::for_room(RoomMode::Scenario, scenario_id);
            let id = world.join("원정대");
            assert_eq!(world.players[&id].x, stages[0].checkpoint.0);
            assert!(world.targets.is_empty() && world.enemies.is_empty());
            let layout = serde_json::to_value(world.arena_layout()).unwrap();
            assert_eq!(layout["width"], 4800);
            assert_eq!(layout["height"], 1920);
            let final_stage = stages.len() - 1;
            for (index, stage) in stages.iter().enumerate() {
                if let Some((x, passages)) = stage.exit {
                    for y in passages {
                        assert!(!world.arena.layout.clear_path((x - 24., y), (x + 78., y)));
                    }
                }
                let player = world.players.get_mut(&id).unwrap();
                (player.x, player.y) = stage.center;
                world.step(assets());
                assert!(world.enemies.values().filter(|enemy| enemy.hp > 0).count() >= 3);
                assert!(
                    world
                        .enemies
                        .values()
                        .all(|enemy| world.arena.layout.walkable(enemy.x, enemy.y))
                );
                if index == final_stage {
                    assert!(
                        world
                            .enemies
                            .values()
                            .any(|enemy| enemy.encounter == Some(boss) && enemy.knockback_immune)
                    );
                }
                for enemy in world.enemies.values_mut().filter(|enemy| enemy.hp > 0) {
                    enemy.hp = 0;
                    enemy.defeated_at = world.tick + 1;
                }
                world.step(assets());
                if let Some((x, passages)) = stage.exit {
                    for y in passages {
                        assert!(world.arena.layout.clear_path((x - 24., y), (x + 78., y)));
                    }
                }
                let snapshot = serde_json::to_value(&world).unwrap();
                assert_eq!(
                    snapshot["scenario"]["phase"],
                    if index == final_stage {
                        "complete"
                    } else {
                        "explore"
                    }
                );
            }
            world.tick = 299;
            world.step(assets());
            assert!(world.enemies.values().all(|enemy| enemy.hp == 0));
        }
    }

    #[test]
    fn saved_settings_retime_active_room_cycles_and_gate_respawn() {
        let mut world = World::new();
        let id = world.join("테스트");
        world.enemies.clear();
        world.tick = 45;
        let mut settings = world.settings;
        settings.timings.wave_seconds = 2;
        settings.timings.storm_seconds = 2;
        settings.timings.respawn_delay_ms = 100;
        settings.timings.respawn_protection_ms = 200;
        settings.combat.critical_per_luck = 0.;
        world.set_settings(settings);
        assert_eq!(world.next_wave_at, Some(60));
        assert_eq!(world.next_storm_at, Some(60));
        assert_eq!(world.players[&id].combat_chances.critical(10), 0.);
        world.tick = 58;
        world.step(assets());
        assert!(world.enemies.is_empty() && world.wave == 0);
        world.step(assets());
        assert_eq!(world.enemies.len(), 3);
        let power = serde_json::to_value(&world.power_pickups).unwrap();
        assert_eq!(power["storms"].as_array().unwrap().len(), 1);
        assert_eq!(world.next_wave_at, Some(120));
        assert_eq!(world.next_storm_at, Some(120));

        world.players.get_mut(&id).unwrap().hp = 0;
        world.step(assets());
        assert_eq!(world.players[&id].respawn_at, Some(world.room_tick + 3));
        world.command(id, Command::Respawn);
        assert_eq!(world.players[&id].hp, 0);
        for _ in 0..3 {
            world.step(assets());
        }
        world.command(id, Command::Respawn);
        assert_eq!(world.players[&id].hp, PLAYER_HP);
        assert_eq!(world.players[&id].dodge_until, world.tick + 6);

        settings.timings.wave_seconds = 3;
        settings.timings.storm_seconds = 5;
        world.set_settings(settings);
        assert_eq!(world.next_wave_at, Some(150));
        assert_eq!(world.next_storm_at, Some(210));
    }

    #[test]
    fn online_waves_spawn_ordinary_enemies_elite_and_boss_on_schedule() {
        let mut world = World::new();
        world.join("테스트");
        assert!(
            world
                .enemies
                .values()
                .all(|enemy| enemy.encounter.is_none() && enemy.max_hp == 14)
        );
        world.tick = 899;
        world.wave = 2;
        world.next_wave_at = Some(900);
        world.step(assets());
        let elite = world
            .enemies
            .values()
            .find(|enemy| enemy.encounter == Some(Encounter::Elite))
            .unwrap();
        assert_eq!(elite.max_hp, 36);
        world.tick = 1498;
        world.wave = 4;
        world.next_wave_at = Some(1500);
        world.step(assets());
        let before_boss = world.enemies.len();
        assert!(
            world
                .enemies
                .values()
                .all(|enemy| enemy.encounter != Some(Encounter::Boss))
        );
        world.step(assets());
        assert!((4..=5).contains(&(world.enemies.len() - before_boss)));
        let boss = world
            .enemies
            .values()
            .find(|enemy| enemy.encounter == Some(Encounter::Boss))
            .unwrap();
        assert_eq!(boss.max_hp, 96);
        assert!((boss.speed - (47. * 0.84 * 0.90 + 1.5 * 0.90)).abs() < 0.01);

        world.enemies.clear();
        world.tick = 4499;
        world.wave = 14;
        world.next_wave_at = Some(4500);
        world.step(assets());
        assert!((4..=7).contains(&world.enemies.len()));
        for encounter in [Encounter::Elite, Encounter::Boss] {
            assert_eq!(
                world
                    .enemies
                    .values()
                    .filter(|enemy| enemy.encounter == Some(encounter))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn survival_ranged_repositions_but_scenario_keeps_its_attack_behavior() {
        for mode in [RoomMode::Survival, RoomMode::Scenario] {
            let (mut world, id) = training(Role::Swordsman, 230.);
            world.mode = mode;
            let enemy_id = world.id();
            let mut enemy = Actor::new(enemy_id, Role::Mage, 200., 211., 14);
            enemy.rest = 500.;
            world.enemies.insert(enemy_id, enemy);
            world.step(assets());
            if mode == RoomMode::Survival {
                assert!(world.enemies[&enemy_id].x < 200.);
            } else {
                assert_eq!(world.enemies[&enemy_id].x, 200.);
            }
            // A ready attack takes priority over retreating, with the same cooldown.
            world.enemies.get_mut(&enemy_id).unwrap().rest = 0.;
            world.step(assets());
            assert_eq!(world.enemies[&enemy_id].motion, Motion::Attack);
            assert!(world.enemies[&enemy_id].rest > 1000.);
            assert_eq!(world.players[&id].hp, PLAYER_HP);
        }
    }

    #[test]
    fn survival_tactics_never_follow_dead_or_hidden_players() {
        for hidden in [false, true] {
            let (mut world, id) = training(Role::Assassin, 230.);
            if hidden {
                world.players.get_mut(&id).unwrap().stealth_ms = 3000;
            } else {
                world.players.get_mut(&id).unwrap().hp = 0;
            }
            let enemy_id = world.id();
            let mut enemy = Actor::new(enemy_id, Role::Mage, 200., 211., 14);
            enemy.rest = 500.;
            world.enemies.insert(enemy_id, enemy);
            world.step(assets());
            assert_eq!(world.enemies[&enemy_id].x, 200.);
            assert_eq!(world.enemies[&enemy_id].y, 211.);
            assert_eq!(world.enemies[&enemy_id].motion, Motion::Idle);
        }
    }

    #[test]
    fn survival_melee_approach_slots_eventually_reach_attack_range() {
        for slot in 0..8 {
            let (mut world, id) = training(Role::Swordsman, 240.);
            world.players.get_mut(&id).unwrap().y = 160.;
            let mut layout = ArenaLayout::training();
            layout.obstacles.clear();
            world.arena = Arena::new(layout);
            let enemy_id = 1000 + slot;
            let mut enemy = Actor::new(enemy_id, Role::Monk, 140., 160., 14);
            enemy.rest = 0.;
            world.enemies.insert(enemy_id, enemy);
            let mut attacked = false;
            for _ in 0..240 {
                world.step(assets());
                if world.enemies[&enemy_id].motion == Motion::Attack {
                    attacked = true;
                    break;
                }
            }
            assert!(attacked, "approach slot {slot} never attacked");
        }
    }

    #[test]
    fn boss_charge_telegraphs_then_hits_once_along_its_movement() {
        let (mut world, id) = training(Role::Swordsman, 230.);
        let boss = world.id();
        let mut enemy = Encounter::Boss.spawn(boss, 158., 211.);
        enemy.rest = 0.;
        world.enemies.insert(boss, enemy);
        world.step(assets());
        assert_eq!(world.enemies[&boss].motion, Motion::EnemyCharge);
        assert!(world.enemies[&boss].threat.is_some());
        for _ in 0..15 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].hp, PLAYER_HP);
        assert_eq!(world.enemies[&boss].x, 158.);
        step_until(&mut world, |world| world.players[&id].hp < PLAYER_HP);
        assert!(world.enemies[&boss].x > 212.);
        let hp = world.players[&id].hp;
        for _ in 0..9 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].hp, hp);
    }

    #[test]
    fn super_breaks_hitstun_and_blocks_damage_until_recovery() {
        for role in Role::ALL {
            let mut world = World::new();
            world.enemies.clear();
            world.pickup = None;
            let id = world.join("테스트");
            world.command(id, Command::Role { role });
            let actor = world.players.get_mut(&id).unwrap();
            assert!(actor.damage(20, Impact::Normal(Direction::East), world.tick));
            assert_eq!(actor.motion, Motion::Hit);
            assert!(actor.impulse.0 > 0.);
            input(&mut world, id, 1, None, Some(Action::Super));
            let motion = role.super_move();
            let actor = world.players.get_mut(&id).unwrap();
            assert_eq!(actor.motion, motion);
            assert_eq!(actor.hp, 180);
            assert_eq!(actor.impulse, (0., 0.));
            assert!(!actor.damage(20, Impact::Normal(Direction::East), world.tick));

            let mut active_frames = BTreeSet::new();
            let recover = (0..45).any(|_| {
                world.step(assets());
                let actor = world.players.get_mut(&id).unwrap();
                assert_eq!(actor.motion, motion, "{role:?} ended before recovery");
                if actor.frame(assets()).hitbox.is_some() {
                    active_frames.insert(actor.pose);
                    assert!(actor.immune, "{role:?} lost immunity during a strike");
                }
                if actor.immune {
                    let hp = actor.hp;
                    assert!(!actor.damage(20, Impact::Normal(Direction::East), world.tick));
                    assert_eq!(actor.hp, hp);
                    assert_eq!(actor.impulse, (0., 0.));
                    false
                } else {
                    assert!(actor.damage(20, Impact::Normal(Direction::East), world.tick));
                    true
                }
            });
            assert!(recover && active_frames.len() >= 2, "{role:?}");
            let cooldown = world.players[&id].super_ms;
            assert!(cooldown > 0);
            input(&mut world, id, 2, None, Some(Action::Super));
            assert_eq!(world.players[&id].super_ms, cooldown);
        }
    }

    #[test]
    fn overlapping_hits_preserve_hitstun_until_the_third_basic_hit() {
        let mut world = World::new();
        world.enemies.clear();
        let id = world.join("테스트");
        let incoming = Impact::Normal(Direction::East);
        assert!(world.players.get_mut(&id).unwrap().damage(10, incoming, 0));
        input(&mut world, id, 1, Some(Direction::East), None);
        for _ in 0..8 {
            world.step(assets());
        }
        let actor = world.players.get_mut(&id).unwrap();
        let progress = actor.motion_ms;
        assert!(actor.damage(10, incoming, world.tick));
        assert_eq!(actor.hp, 180);
        assert_eq!(actor.motion_ms, progress);
        for _ in 0..8 {
            world.step(assets());
        }
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.motion, Motion::Walk);
        assert!(actor.damage(10, incoming, world.tick));
        assert_eq!(actor.hp, 170);
        assert_eq!(actor.motion, Motion::Knockback);
        assert_eq!(actor.motion_ms, 0.);
        assert_eq!(actor.impulse, (11., 0.));
        let x = actor.x;
        world.step(assets());
        assert!(world.players[&id].x > x);
    }

    #[test]
    fn jump_breaks_hitstun_and_keeps_movement_when_hit_in_air() {
        let mut world = World::new();
        world.enemies.clear();
        let id = world.join("테스트");
        let incoming = Impact::Normal(Direction::West);
        assert!(world.players.get_mut(&id).unwrap().damage(10, incoming, 0));
        input(&mut world, id, 1, Some(Direction::East), Some(Action::Jump));
        assert_eq!(world.players[&id].motion, Motion::Jump);
        assert_eq!(world.players[&id].impulse, (0., 0.));
        for _ in 0..8 {
            world.step(assets());
        }
        let actor = world.players.get_mut(&id).unwrap();
        assert!(actor.damage(10, incoming, world.tick));
        assert_eq!(actor.hp, 180);
        assert_eq!(actor.motion, Motion::Jump);
        assert!(actor.elevation > 0.);
        let x = actor.x;
        for _ in 0..5 {
            world.step(assets());
        }
        assert!((world.players[&id].x - x - 24.6).abs() < 0.01);
        assert!(world.players[&id].jump_ms.is_some());
        world.step(assets());
        assert!(world.players[&id].jump_ms.is_none());
    }

    #[test]
    fn super_throws_survivors_and_defeated_enemies_outward() {
        let mut world = World::new();
        world.enemies.clear();
        let id = world.join("테스트");
        world.command(id, Command::Role { role: Role::Monk });
        let left = world.id();
        let right = world.id();
        for (enemy_id, x, hp) in [(left, 194., 1), (right, 240., 60)] {
            let mut actor = Actor::new(enemy_id, Role::Swordsman, x, 211., hp);
            actor.speed = 0.;
            actor.rest = 10000.;
            world.enemies.insert(enemy_id, actor);
        }
        input(&mut world, id, 1, None, Some(Action::Super));
        for _ in 0..25 {
            world.step(assets());
        }
        let defeated = &world.enemies[&left];
        let surviving = &world.enemies[&right];
        assert_eq!(defeated.motion, Motion::Down);
        assert_eq!(surviving.motion, Motion::Knockback);
        assert!(194. - defeated.x > 35. && surviving.x - 240. > 35.);
        assert_eq!(defeated.y, 211.);
        assert_eq!(surviving.y, 211.);
    }

    #[test]
    fn monk_super_expands_through_three_stages_and_hits_each_enemy_once() {
        let (mut world, id) = training(Role::Monk, 216.);
        world.targets.clear();
        world.pickup = None;
        let mut victims = Vec::new();
        for distance in [35., 58., 72., 85.] {
            let victim = world.id();
            let mut enemy = Actor::new(victim, Role::Swordsman, 216. + distance, 211., 200);
            enemy.speed = 0.;
            enemy.rest = 10000.;
            world.enemies.insert(victim, enemy);
            victims.push(victim);
        }
        input(&mut world, id, 1, None, Some(Action::Super));
        let mut stages = [0; 4];
        let mut hits = [0; 4];
        for _ in 0..42 {
            let health: Vec<_> = victims
                .iter()
                .map(|victim| world.enemies[victim].hp)
                .collect();
            world.step(assets());
            for (index, victim) in victims.iter().enumerate() {
                if world.enemies[victim].hp < health[index] {
                    hits[index] += 1;
                    stages[index] = match world.players[&id].pose {
                        4..=5 => 1,
                        6..=7 => 2,
                        8..=9 => 3,
                        pose => panic!("unexpected damage pose {pose}"),
                    };
                }
            }
        }
        assert_eq!(hits, [1, 1, 1, 0]);
        assert_eq!(stages, [1, 2, 3, 0]);
        assert_eq!(world.players[&id].motion, Motion::Idle);
        assert!(!world.players[&id].immune);
    }

    #[test]
    fn mage_gravity_field_pulls_distant_enemies_into_the_center_then_throws_them_out() {
        let mut actor = Actor::new_player(1, Role::Mage, 216., 160.);
        actor.start(Motion::GravityWell, Direction::East);
        let mut spec = Motion::GravityWell.ground_super().unwrap();
        spec.rx *= PLAYER_ATTACK_RANGE_SCALE;
        spec.ry *= PLAYER_ATTACK_RANGE_SCALE;
        spec.beam_length *= PLAYER_ATTACK_RANGE_SCALE;
        spec.beam_y_length *= PLAYER_ATTACK_RANGE_SCALE;
        spec.beam_half_width *= PLAYER_ATTACK_RANGE_SCALE;
        let mut victims = BTreeMap::from([
            (2, Actor::new(2, Role::Swordsman, 276., 180., 200)),
            (3, Actor::new(3, Role::Swordsman, 296., 160., 200)),
        ]);
        let mut layout = ArenaLayout::random();
        layout.obstacles.clear();
        let mut rng = StdRng::seed_from_u64(42);
        actor.pose = 2;
        for tick in 1..=14 {
            ground_attack(&mut actor, &mut victims, &spec, tick, &mut rng, &layout);
        }
        let victim = &victims[&2];
        assert_eq!(victim.hp, 200, "pulling alone must not deal damage");
        assert!((victim.x - actor.x).hypot(victim.y - actor.y) <= 8.01);
        assert_eq!(victims[&3].x, 296., "outside the extended field");
        actor.pose = spec.strike;
        ground_attack(&mut actor, &mut victims, &spec, 20, &mut rng, &layout);
        let victim = &victims[&2];
        assert!(victim.hp < 200);
        assert_eq!(victim.motion, Motion::Knockback);
        assert!(
            victim.impulse.0 > 0. && victim.impulse.1 > 0.,
            "burst throws away from the center"
        );
        assert!((victim.impulse.0.hypot(victim.impulse.1) - SUPER_IMPULSE).abs() < 0.001);
    }

    #[test]
    fn mage_super_keeps_its_circle_and_hits_once_along_four_compact_lasers() {
        let mut actor = Actor::new_player(1, Role::Mage, 216., 160.);
        actor.start(Motion::GravityWell, Direction::East);
        let mut spec = Motion::GravityWell.ground_super().unwrap();
        spec.rx *= PLAYER_ATTACK_RANGE_SCALE;
        spec.ry *= PLAYER_ATTACK_RANGE_SCALE;
        spec.beam_length *= PLAYER_ATTACK_RANGE_SCALE;
        spec.beam_y_length *= PLAYER_ATTACK_RANGE_SCALE;
        spec.beam_half_width *= PLAYER_ATTACK_RANGE_SCALE;
        let offsets = [
            (0., 0., true),
            (35., 20., true),
            (70., 0., true),
            (-70., 0., true),
            (0., 48., true),
            (0., -48., true),
            (77., 9., true),
            (79., 0., false),
            (70., 12., false),
            (60., 60., false),
        ];
        let mut victims = BTreeMap::new();
        for (index, &(dx, dy, _)) in offsets.iter().enumerate() {
            let id = index as u32 + 2;
            victims.insert(
                id,
                Actor::new(id, Role::Swordsman, 216. + dx, 160. + dy, 200),
            );
        }
        let mut layout = ArenaLayout::random();
        layout.obstacles.clear();
        let mut rng = StdRng::seed_from_u64(42);
        actor.pose = 0;
        ground_attack(&mut actor, &mut victims, &spec, 10, &mut rng, &layout);
        assert!(victims.values().all(|victim| victim.hp == 200));
        assert_eq!(
            victims[&4].x, 286.,
            "windup must not move targets before pulling starts"
        );
        actor.pose = spec.strike;
        ground_attack(&mut actor, &mut victims, &spec, 20, &mut rng, &layout);
        for (index, &(_, _, hit)) in offsets.iter().enumerate() {
            assert_eq!(victims[&(index as u32 + 2)].hp < 200, hit, "target {index}");
        }
        let health: Vec<_> = victims.values().map(|victim| victim.hp).collect();
        ground_attack(&mut actor, &mut victims, &spec, 30, &mut rng, &layout);
        assert_eq!(
            victims.values().map(|victim| victim.hp).collect::<Vec<_>>(),
            health
        );
    }

    #[test]
    fn ground_supers_hit_once_and_stay_local_to_the_cast_center() {
        for (role, motion, damage) in [
            (Role::Mage, Motion::GravityWell, 6),
            (Role::Monk, Motion::ThunderSlam, 7),
            (Role::Saint, Motion::Sanctuary, 7),
        ] {
            let mut world = World::new();
            world.enemies.clear();
            world.pickup = None;
            let id = world.join("테스트");
            world.command(id, Command::Role { role });
            world.players.get_mut(&id).unwrap().hp = 100;
            let near = world.id();
            let far = world.id();
            for (target, x) in [(near, 252.), (far, 360.)] {
                let mut enemy = Actor::new(target, Role::Swordsman, x, 211., 40);
                enemy.speed = 0.;
                enemy.rest = 10_000.;
                world.enemies.insert(target, enemy);
            }
            input(
                &mut world,
                id,
                1,
                Some(Direction::West),
                Some(Action::Super),
            );
            assert_eq!(world.players[&id].motion, motion);
            assert!(world.players[&id].immune);
            for _ in 0..40 {
                world.step(assets());
            }
            assert_eq!(world.enemies[&near].hp, 40 - damage);
            assert_eq!(world.enemies[&far].hp, 40);
            assert_eq!(
                world.players[&id].hp,
                if role == Role::Saint { 140 } else { 100 }
            );
            assert!(!world.players[&id].immune);
        }
    }

    #[test]
    fn sanctuary_heals_the_living_team_once_at_twenty_percent_of_each_maximum() {
        let (mut world, saint) = training(Role::Saint, 216.);
        world.pickup = None;
        world.players.get_mut(&saint).unwrap().hp = 140;
        let far = world.join("테스트");
        let almost_full = world.join("테스트");
        let down = world.join("테스트");
        let ally = world.players.get_mut(&far).unwrap();
        ally.x = 50.;
        ally.y = 55.;
        ally.max_hp = 300;
        ally.hp = 98;
        world.players.get_mut(&almost_full).unwrap().hp = 195;
        let fallen = world.players.get_mut(&down).unwrap();
        fallen.hp = 0;
        fallen.start(Motion::Down, Direction::South);

        input(&mut world, saint, 1, None, Some(Action::Super));
        for _ in 0..7 {
            world.step(assets());
        }
        assert_eq!(world.players[&saint].hp, 140);
        assert_eq!(world.players[&far].hp, 98);
        step_until(&mut world, |world| world.players[&far].hp > 98);
        let tick = world.tick;
        for (id, hp) in [(saint, 180), (far, 158), (almost_full, 200)] {
            let ally = &world.players[&id];
            assert_eq!(ally.hp, hp);
            let heal = ally.sanctuary_heal.as_ref().unwrap();
            assert_eq!(heal.tick, tick);
        }
        assert_eq!(world.players[&down].hp, 0);
        assert!(world.players[&down].sanctuary_heal.is_none());
        for _ in 0..28 {
            world.step(assets());
        }
        assert_eq!(world.players[&saint].hp, 180);
        assert_eq!(world.players[&far].hp, 158);
    }

    #[test]
    fn pvp_melee_scores_once_and_respawns_without_pve_content() {
        let mut world = World::for_mode(RoomMode::Pvp);
        let attacker = world.join("검사");
        let opponent = world.join("상대");
        let first = &world.players[&attacker];
        let second = &world.players[&opponent];
        assert!(distance_sq(first.x, first.y, second.x, second.y) > 120. * 120.);
        world.tick = world.settings.timings.protection_ticks();
        for (id, x, hp) in [(attacker, 216., 150), (opponent, 238., 1)] {
            let actor = world.players.get_mut(&id).unwrap();
            (actor.x, actor.y, actor.hp) = (x, 211., hp);
        }
        input(
            &mut world,
            attacker,
            1,
            Some(Direction::East),
            Some(Action::Attack),
        );
        step_until(&mut world, |world| world.players[&opponent].hp == 0);
        assert_eq!(world.players[&attacker].hp, 150);
        assert_eq!(world.players[&attacker].pvp_score.unwrap().knockouts, 1);
        assert_eq!(world.players[&opponent].pvp_score.unwrap().defeats, 1);
        world.command(opponent, Command::Respawn);
        assert_eq!(world.players[&opponent].hp, 0);
        for _ in 0..world.settings.timings.respawn_ticks() {
            world.step(assets());
        }
        world.command(opponent, Command::Respawn);
        let respawned = &world.players[&opponent];
        assert_eq!(respawned.hp, respawned.max_hp);
        assert_eq!(respawned.pvp_score.unwrap().defeats, 1);
        assert!(respawned.dodge_until > world.tick);
        assert_eq!(world.players[&attacker].pvp_score.unwrap().knockouts, 1);

        world.tick = 1799;
        world.step(assets());
        let snapshot = serde_json::to_value(&world).unwrap();
        assert!(world.enemies.is_empty() && world.targets.is_empty() && world.pickup.is_none());
        assert_eq!(snapshot["powerPickups"]["storms"], serde_json::json!([]));
        assert_eq!(snapshot["powerPickups"]["growth"], serde_json::json!([]));
        assert!(world.players[&attacker].surge.is_none());
        assert_eq!(world.wave, 0);
        assert_eq!(world.players[&attacker].hp, 150);
        assert_eq!(world.best_record().score, 0);
    }

    #[test]
    fn pvp_projectile_skips_its_caster_and_credits_the_knockout() {
        let mut world = World::for_mode(RoomMode::Pvp);
        let attacker = world.join("마법사");
        let opponent = world.join("상대");
        world.command(attacker, Command::Role { role: Role::Mage });
        world.tick = world.settings.timings.protection_ticks();
        let mage = world.players.get_mut(&attacker).unwrap();
        (mage.x, mage.y) = (205., 211.);
        let rival = world.players.get_mut(&opponent).unwrap();
        (rival.x, rival.y, rival.hp) = (265., 211., 1);
        input(
            &mut world,
            attacker,
            1,
            Some(Direction::East),
            Some(Action::Attack),
        );
        step_until(&mut world, |world| !world.shots.is_empty());
        world.players.get_mut(&attacker).unwrap().x = 240.;
        step_until(&mut world, |world| world.players[&opponent].hp == 0);
        let mage = &world.players[&attacker];
        assert_eq!(mage.hp, mage.max_hp);
        assert_eq!(mage.hit_event, 1);
        assert_eq!(mage.pvp_score.unwrap().knockouts, 1);
        assert_eq!(world.players[&opponent].pvp_score.unwrap().defeats, 1);
    }

    #[test]
    fn pvp_sanctuary_heals_its_caster_without_healing_other_players() {
        let mut world = World::for_mode(RoomMode::Pvp);
        let saint = world.join("성자");
        let opponent = world.join("상대");
        world.command(saint, Command::Role { role: Role::Saint });
        world.tick = world.settings.timings.protection_ticks();
        for (id, x) in [(saint, 216.), (opponent, 430.)] {
            let actor = world.players.get_mut(&id).unwrap();
            (actor.x, actor.y, actor.hp) = (x, 211., 130);
        }
        input(&mut world, saint, 1, None, Some(Action::Super));
        step_until(&mut world, |world| {
            world.players[&saint].sanctuary_heal.is_some()
        });
        let caster = &world.players[&saint];
        assert_eq!(caster.hp, 130 + caster.max_hp / 5);
        assert_eq!(world.players[&opponent].hp, 130);
        assert!(world.players[&opponent].sanctuary_heal.is_none());
    }

    #[test]
    fn a_pickup_is_consumed_once_and_chat_expires() {
        let mut world = World::new();
        world.enemies.clear();
        let first = world.join("테스트");
        let second = world.join("테스트");
        for actor in world.players.values_mut() {
            actor.x = 216.;
            actor.y = 180.;
            actor.hp = 150;
        }
        world.command(
            first,
            Command::Chat {
                text: "같이 가요! <b>⚡</b>".into(),
            },
        );
        world.command(
            first,
            Command::Chat {
                text: "너무 빠른 메시지".into(),
            },
        );
        world.step(assets());
        assert!(world.pickup.is_none());
        assert_eq!(world.players[&first].hp, 158);
        assert_eq!(world.players[&second].hp, 150);
        let first_view = serde_json::to_value(&world.players[&first]).unwrap();
        let second_view = serde_json::to_value(&world.players[&second]).unwrap();
        assert_eq!(first_view["lastItemUse"]["kind"], "health");
        assert!(second_view["lastItemUse"].is_null());
        assert!(first_view["inventory"].is_null());
        assert_eq!(
            world.players[&first].bubble.as_ref().unwrap().text,
            "같이 가요! <b>⚡</b>"
        );
        for _ in 0..149 {
            world.step(assets());
        }
        assert!(world.players[&first].bubble.is_none());
    }

    #[test]
    fn ordinary_defeats_drop_fewer_potions_in_survival_and_scenario() {
        let count_drops = |mode| {
            let mut world = World::for_mode(mode);
            world.join("처치 테스트");
            world.enemies.clear();
            for _ in 0..64 {
                let id = world.id();
                let mut enemy = Actor::new(id, Role::Monk, 270., 200., 0);
                enemy.defeated_at = 1;
                world.enemies.insert(id, enemy);
            }
            world.step(assets());
            let pickups = serde_json::to_value(&world.power_pickups).unwrap();
            pickups["potions"].as_array().unwrap().len()
        };
        let survival = count_drops(RoomMode::Survival);
        let scenario = count_drops(RoomMode::Scenario);
        assert!((1..32).contains(&survival));
        assert!((survival + 1..32).contains(&scenario));
    }

    #[test]
    fn simultaneous_boss_defeats_each_drop_one_potion() {
        let mut world = World::new();
        world.enemies.clear();
        let full = world.join("먼저 도착");
        let injured = world.join("치유 대상");
        world.players.get_mut(&injured).unwrap().y = 260.;
        world.command(full, Command::Role { role: Role::Monk });
        let mut slain = Vec::new();
        for x in [194., 240.] {
            let id = world.id();
            let mut enemy = Actor::new(id, Role::Swordsman, x, 211., 5);
            enemy.encounter = Some(Encounter::Boss);
            enemy.speed = 0.;
            enemy.rest = 10_000.;
            world.enemies.insert(id, enemy);
            slain.push(id);
        }
        input(&mut world, full, 1, None, Some(Action::Super));
        step_until(&mut world, |world| {
            slain.iter().all(|id| world.enemies[id].hp == 0)
        });
        let born = world.tick;
        let drops =
            |world: &World| serde_json::to_value(&world.power_pickups).unwrap()["potions"].clone();
        assert_eq!(
            drops(&world),
            serde_json::json!([
                { "x": 194., "y": 211., "born": born, "kind": "health" },
                { "x": 240., "y": 211., "born": born, "kind": "health" }
            ])
        );
        for _ in 0..8 {
            world.step(assets());
        }
        assert_eq!(drops(&world).as_array().unwrap().len(), 2);

        for id in [full, injured] {
            let actor = world.players.get_mut(&id).unwrap();
            (actor.x, actor.y) = (194., 211.);
            actor.path_start = [actor.x, actor.y];
        }
        let actor = world.players.get_mut(&injured).unwrap();
        actor.hp = 197;
        let stats = actor.stats.as_mut().unwrap();
        let (max_mana, _) = stats.mana();
        assert!(stats.spend(35));
        world.advance_power_pickups();
        assert_eq!(world.players[&full].hp, world.players[&full].max_hp);
        assert_eq!(world.players[&injured].hp, 200);
        let notice = serde_json::to_value(&world.players[&injured]).unwrap();
        assert_eq!(notice["lastItemUse"]["kind"], "health");
        assert!(notice["inventory"].is_null());
        assert_eq!(
            drops(&world),
            serde_json::json!([{ "x": 240., "y": 211., "born": born, "kind": "health" }])
        );
        world.power_pickups.drop_potion(345., 211., born);
        assert_eq!(drops(&world)[1]["kind"], "mana");
        let actor = world.players.get_mut(&injured).unwrap();
        actor.x = 345.;
        actor.path_start = [345., 211.];
        world.advance_power_pickups();
        assert_eq!(
            world.players[&injured].stats.as_ref().unwrap().mana().0,
            max_mana - 15
        );
        assert_eq!(drops(&world).as_array().unwrap().len(), 1);
        let actor = world.players.get_mut(&full).unwrap();
        actor.x = 240.;
        actor.path_start = [240., 211.];
        world.advance_power_pickups();
        assert_eq!(drops(&world).as_array().unwrap().len(), 1);
        world.tick = born + 1350;
        world.advance_power_pickups();
        assert_eq!(drops(&world), serde_json::json!([]));
    }

    #[test]
    fn potion_slots_restore_resources_only_when_used_and_survive_respawn() {
        let mut world = World::for_mode(RoomMode::Scenario);
        let id = world.join("물약 사용자");
        let actor = &world.players[&id];
        let (x, y) = (actor.x, actor.y);
        for _ in 0..6 {
            world.power_pickups.drop_potion(x, y, 0);
        }
        world.tick = 8;
        let actor = world.players.get_mut(&id).unwrap();
        actor.hp -= 4;
        world.advance_power_pickups();
        let actor = world.players.get_mut(&id).unwrap();
        assert_eq!(actor.max_hp - actor.hp, 4);
        assert!(actor.last_item_use.is_none());
        actor.hp = actor.max_hp;
        let count = |world: &World, kind: &str| {
            serde_json::to_value(&world.players[&id]).unwrap()["inventory"][kind]
                .as_u64()
                .unwrap()
        };
        world.command(id, Command::UseItem { seq: 1, slot: 1 });
        world.command(id, Command::UseItem { seq: 2, slot: 2 });
        assert_eq!((count(&world, "health"), count(&world, "mana")), (4, 2));
        let actor = world.players.get_mut(&id).unwrap();
        actor.hp -= 40;
        let stats = actor.stats.as_mut().unwrap();
        let (max_mana, _) = stats.mana();
        assert!(stats.spend(37));
        world.command(id, Command::UseItem { seq: 3, slot: 3 });
        world.command(id, Command::UseItem { seq: 4, slot: 1 });
        world.command(id, Command::UseItem { seq: 5, slot: 2 });
        world.command(id, Command::UseItem { seq: 5, slot: 2 });
        let actor = &world.players[&id];
        assert_eq!(actor.max_hp - actor.hp, 32);
        assert_eq!(actor.stats.as_ref().unwrap().mana().0, max_mana - 17);
        assert_eq!((count(&world, "health"), count(&world, "mana")), (3, 1));

        world.players.get_mut(&id).unwrap().hp = 0;
        world.command(id, Command::UseItem { seq: 6, slot: 2 });
        world.step(assets());
        world.room_tick = world.players[&id].respawn_at.unwrap();
        world.command(id, Command::Respawn);
        assert!(world.players[&id].hp > 0);
        assert_eq!(count(&world, "mana"), 1);
    }
    fn stationary_enemy(world: &mut World, x: f32, y: f32) -> u32 {
        let id = world.id();
        let mut enemy = Actor::new(id, Role::Swordsman, x, y, 200);
        enemy.speed = 0.;
        enemy.rest = 10_000.;
        world.enemies.insert(id, enemy);
        id
    }

    #[test]
    fn ordinary_enemies_attack_platform_riders_from_every_side() {
        let props: Vec<_> = ArenaLayout::training()
            .active_obstacles()
            .filter(|p| p.standable)
            .copied()
            .collect();
        for prop in props {
            for role in [Role::Swordsman, Role::Monk, Role::Saint, Role::Mage] {
                let cx = prop.rect.x + prop.rect.width / 2.;
                let cy = prop.rect.y + prop.rect.height / 2.;
                for (x, y) in [
                    (prop.rect.x - 9., cy),
                    (prop.rect.x + prop.rect.width + 9., cy),
                    (cx, prop.rect.y - 7.),
                    (cx, prop.rect.y + prop.rect.height + 6.),
                ] {
                    let (mut world, id) = training(Role::Swordsman, cx);
                    world.targets.clear();
                    world.pickup = None;
                    let player = world.players.get_mut(&id).unwrap();
                    player.y = cy;
                    player.ground_elevation = prop.elevation;
                    player.elevation = prop.elevation;
                    player.combat_chances.evasion_per_luck = 0.;
                    let victim_hp = player.hp;
                    let enemy = world.id();
                    let mut actor = Actor::new(enemy, role, x, y, 200);
                    actor.speed = 0.;
                    actor.rest = 0.;
                    world.enemies.insert(enemy, actor);
                    assert!(!world.arena.layout.clear_path((x, y), (cx, cy)));
                    assert!(
                        world
                            .arena
                            .layout
                            .clear_attack_path((x, y), (cx, cy), ATTACK_HEIGHT)
                    );
                    assert!(
                        (0..65).any(|_| {
                            world.step(assets());
                            world.players[&id].hp < victim_hp
                        }),
                        "{role:?} at {x},{y} could not hit platform at {cx},{cy}"
                    );
                }
            }
        }
    }

    #[test]
    fn approaching_enemies_keep_closing_until_they_can_damage_a_platform_rider() {
        for role in [Role::Swordsman, Role::Monk, Role::Saint, Role::Mage] {
            let (mut world, id) = training(Role::Swordsman, 216.);
            world.targets.clear();
            world.pickup = None;
            let player = world.players.get_mut(&id).unwrap();
            player.y = 124.5;
            player.ground_elevation = 14.;
            player.elevation = 14.;
            player.combat_chances.evasion_per_luck = 0.;
            let hp = player.hp;
            let enemy = world.id();
            let mut mob = Actor::new(enemy, role, 315., 124.5, 200);
            mob.speed = 55.;
            mob.rest = 0.;
            world.enemies.insert(enemy, mob);
            assert!(
                (0..150).any(|_| {
                    world.step(assets());
                    world.players[&id].hp < hp
                }),
                "{role:?} stopped outside actual attack reach"
            );
        }
    }

    #[test]
    fn attack_sight_over_low_props_still_stops_at_tall_barriers() {
        let mut layout = ArenaLayout::training();
        assert!(!layout.clear_path((99., 200.), (99., 170.)));
        assert!(layout.clear_attack_path((99., 200.), (99., 170.), ATTACK_HEIGHT));
        let prop = layout
            .obstacles
            .iter_mut()
            .find(|p| p.rect.x == 81.)
            .unwrap();
        prop.elevation = 64.;
        prop.standable = false;
        assert!(!layout.clear_attack_path((99., 200.), (99., 170.), ATTACK_HEIGHT));
    }

    #[test]
    fn jumping_crosses_low_crates_but_ground_movement_still_collides() {
        let layout = ArenaLayout::training();
        for jumping in [false, true] {
            let mut actor = Actor::new_player(1, Role::Swordsman, 99., 194.);
            if jumping {
                actor.accept_action(Action::Jump, Some(Direction::North), 0);
            }
            for tick in 1..25 {
                actor.step(assets(), &layout, Some(Direction::North), tick);
            }
            if jumping {
                assert!(actor.y < 150.);
                assert_eq!(actor.ground_elevation, 0.);
                assert_eq!(actor.elevation, 0.);
            } else {
                assert!(actor.y >= 189.);
            }
        }
    }

    #[test]
    fn low_platform_landing_supports_walking_jumping_again_and_dropping_off() {
        let layout = ArenaLayout::training();
        let mut actor = Actor::new_player(1, Role::Swordsman, 99., 194.);
        actor.accept_action(Action::Jump, Some(Direction::North), 0);
        for tick in 1..6 {
            actor.step(assets(), &layout, Some(Direction::North), tick);
        }
        for tick in 6..24 {
            actor.step(assets(), &layout, None, tick);
        }
        assert_eq!(actor.ground_elevation, 12.);
        assert_eq!(actor.elevation, 12.);
        assert!(actor.jump_ms.is_none());
        assert!(!layout.walkable(actor.x, actor.y));
        assert!(layout.walkable_at(actor.x, actor.y, actor.elevation));
        actor.accept_action(Action::Jump, None, 24);
        actor.step(assets(), &layout, None, 25);
        assert!(actor.elevation > 12.);
        for tick in 26..46 {
            actor.step(assets(), &layout, None, tick);
        }
        assert_eq!(actor.elevation, 12.);
        for tick in 46..82 {
            actor.step(assets(), &layout, Some(Direction::East), tick);
        }
        assert_eq!(actor.ground_elevation, 0.);
        assert_eq!(actor.elevation, 0.);
        assert!(layout.walkable(actor.x, actor.y));
    }

    #[test]
    fn height_metadata_keeps_closed_scenario_barriers_above_every_normal_jump() {
        for scenario in [
            ScenarioId::Ruins,
            ScenarioId::Marsh,
            ScenarioId::Glacier,
            ScenarioId::Eclipse,
            ScenarioId::Fortress,
        ] {
            let layout = ArenaLayout::scenario(scenario);
            for prop in layout.active_obstacles().filter(|prop| !prop.standable) {
                assert!(prop.elevation > 38.);
                let x = prop.rect.x + prop.rect.width / 2.;
                let y = prop.rect.y + prop.rect.height / 2.;
                assert!(!layout.walkable_at(x, y, 38.));
            }
        }
        let json = serde_json::to_value(ArenaLayout::training()).unwrap();
        let crate_prop = json["obstacles"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["art"] == "crates")
            .unwrap();
        assert_eq!(crate_prop["elevation"], 12.);
        assert_eq!(crate_prop["standable"], true);
    }

    fn team_impact(lift: bool) -> Impact {
        Impact::Technique {
            direction: Direction::East,
            chain: None,
            basic: false,
            lift,
            shove: Some(if lift { 32. } else { 0. }),
        }
    }

    #[test]
    fn teammate_catches_launched_enemy_once_with_bonus_and_a_shared_notice() {
        let mut enemy = Actor::new(10, Role::Swordsman, 200., 200., 100);
        let mut rng = StdRng::seed_from_u64(5);
        let damage = AttackDamage::encounter(7, Motion::Attack);
        assert!(matches!(
            enemy.receive_from(damage, team_impact(true), Some(1), 100, &mut rng),
            ContactResult::Hit { .. }
        ));
        assert_eq!(enemy.hp, 94);
        assert_eq!(enemy.team_opener, Some(1));
        assert!(matches!(
            enemy.receive_from(damage, team_impact(false), Some(1), 101, &mut rng),
            ContactResult::Blocked
        ));
        assert!(matches!(
            enemy.receive_from(damage, team_impact(false), Some(2), 101, &mut rng),
            ContactResult::Hit { .. }
        ));
        assert_eq!(enemy.hp, 86); // 25% more power, then the same armor reduction.
        assert!(enemy.lift_ms.is_some());
        assert!(enemy.elevation >= 16.);
        let notice = enemy.team_hit.as_ref().unwrap();
        assert_eq!((notice.opener, notice.finisher, notice.tick), (1, 2, 101));
        assert!(matches!(
            enemy.receive_from(damage, team_impact(true), Some(3), 102, &mut rng),
            ContactResult::Blocked
        ));
        enemy.dodge_until = 0;
        enemy.receive_from(damage, team_impact(true), Some(3), 103, &mut rng);
        assert_eq!(enemy.hp, 80);
        assert_eq!(enemy.team_hit.as_ref().unwrap().tick, 101);
        assert_eq!(enemy.team_until, 118); // Follow-ups never extend the original window.
        enemy.receive_from(damage, team_impact(true), Some(3), 119, &mut rng);
        assert_eq!(enemy.team_until, 118); // Still airborne: expiration cannot re-arm a loop.
        assert!(!enemy.cooperative_ready(Some(2), 120));
        let json = serde_json::to_value(&enemy).unwrap();
        assert_eq!(json["teamHit"]["finisher"], 2);
        assert!(json.get("teamUntil").is_none());
    }

    #[test]
    fn team_followup_excludes_ground_hits_expired_windows_players_and_immune_bosses() {
        let damage = AttackDamage::encounter(7, Motion::Attack);
        let mut rng = StdRng::seed_from_u64(1);
        for kind in 0..4 {
            let mut target = if kind == 2 {
                Actor::new_player(10, Role::Swordsman, 200., 200.)
            } else {
                Actor::new(10, Role::Swordsman, 200., 200., 100)
            };
            target.knockback_immune = kind == 3;
            target.receive_from(damage, team_impact(kind != 0), Some(1), 100, &mut rng);
            let at = if kind == 1 { 119 } else { 101 };
            assert!(!target.cooperative_ready(Some(2), at));
            target.receive_from(damage, team_impact(false), Some(2), at, &mut rng);
            assert!(target.team_hit.is_none());
        }
    }

    #[test]
    fn real_ally_laser_catches_a_flying_enemy_and_deduplicates_its_active_frames() {
        let (mut world, opener) = training(Role::Monk, 150.);
        world.targets.clear();
        let mage = world.join("동료");
        world.command(mage, Command::Role { role: Role::Mage });
        let ally = world.players.get_mut(&mage).unwrap();
        ally.x = 160.;
        ally.y = 211.;
        ally.direction = Direction::East;
        let victim = stationary_enemy(&mut world, 250., 211.);
        let mut rng = StdRng::seed_from_u64(1);
        world.enemies.get_mut(&victim).unwrap().receive_from(
            AttackDamage::encounter(7, Motion::Attack),
            team_impact(true),
            Some(opener),
            world.tick,
            &mut rng,
        );
        input(
            &mut world,
            mage,
            1,
            Some(Direction::East),
            Some(Action::Ultimate),
        );
        step_until(&mut world, |world| {
            world.enemies[&victim].team_hit.is_some()
        });
        assert_eq!(
            world.enemies[&victim].team_hit.as_ref().unwrap().finisher,
            mage
        );
        let hp = world.enemies[&victim].hp;
        for _ in 0..12 {
            world.step(assets());
        }
        assert_eq!(world.enemies[&victim].hp, hp);
    }

    #[test]
    fn new_charge_skills_advance_hit_forward_once_and_leave_rear_targets_alone() {
        for role in [Role::Guardian] {
            let (mut world, id) = training(role, 150.);
            world.targets.clear();
            let ahead = stationary_enemy(&mut world, 192., 211.);
            let behind = stationary_enemy(&mut world, 105., 211.);
            input(
                &mut world,
                id,
                1,
                Some(Direction::East),
                Some(Action::Ultimate),
            );
            for _ in 0..25 {
                world.step(assets());
            }
            assert!(world.players[&id].x > 170., "{role:?} must advance");
            assert!(
                world.enemies[&ahead].hp < 200,
                "{role:?} must hit along the advance"
            );
            assert!(
                world.enemies[&ahead].hp >= 180,
                "one cast must not repeatedly hit"
            );
            assert_eq!(world.enemies[&behind].hp, 200);
        }
    }

    #[test]
    fn assassin_stealth_costs_mana_lasts_three_seconds_and_keeps_attacks_available() {
        let (mut world, id) = training(Role::Assassin, 150.);
        let mana = world.players[&id].stats.as_ref().unwrap().mana().0;
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        let actor = &world.players[&id];
        assert_eq!(actor.stealth_ms, 3000);
        assert_eq!(actor.ultimate_ms, 8000);
        assert_eq!(actor.stats.as_ref().unwrap().mana().0, mana - 12);
        assert_eq!(actor.motion, Motion::Idle);
        assert!(!actor.visible_immunity());
        input(&mut world, id, 2, None, Some(Action::Ultimate));
        assert_eq!(
            world.players[&id].stats.as_ref().unwrap().mana().0,
            mana - 12
        );
        input(&mut world, id, 3, None, Some(Action::Attack));
        assert_eq!(world.players[&id].motion, Motion::Attack);
        for _ in 0..60 {
            world.step(assets());
        }
        assert!(world.players[&id].stealth_ms > 0);
        for _ in 0..32 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].stealth_ms, 0);
        for _ in 0..100 {
            world.step(assets());
        }
        assert!(world.players[&id].ultimate_ms > 0);
        let mana = world.players[&id].stats.as_ref().unwrap().mana().0;
        input(&mut world, id, 4, None, Some(Action::Ultimate));
        assert_eq!(world.players[&id].stealth_ms, 0);
        assert_eq!(world.players[&id].stats.as_ref().unwrap().mana().0, mana);
        for _ in 0..55 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].ultimate_ms, 0);
        input(&mut world, id, 5, None, Some(Action::Ultimate));
        assert_eq!(world.players[&id].stealth_ms, 3000);
    }

    #[test]
    fn monsters_stop_chasing_stealth_then_resume_or_choose_a_visible_teammate() {
        for cooperative in [false, true] {
            let (mut world, id) = training(Role::Assassin, 216.);
            let ally = cooperative.then(|| world.join("동료"));
            if let Some(ally) = ally {
                let actor = world.players.get_mut(&ally).unwrap();
                actor.x = 90.;
                actor.y = 211.;
            }
            let enemy = stationary_enemy(&mut world, 300., 211.);
            world.enemies.get_mut(&enemy).unwrap().speed = 50.;
            input(&mut world, id, 1, None, Some(Action::Ultimate));
            for _ in 0..10 {
                world.step(assets());
            }
            let mob = &world.enemies[&enemy];
            if cooperative {
                assert!(mob.x < 300.);
                assert_eq!(mob.motion, Motion::Walk);
            } else {
                assert_eq!(mob.x, 300.);
                assert_eq!(mob.motion, Motion::Idle);
            }
            world.players.get_mut(&id).unwrap().stealth_ms = 0;
            let before = world.enemies[&enemy].x;
            world.step(assets());
            assert!(world.enemies[&enemy].x < before);
        }
    }

    #[test]
    fn stealth_cancels_targeted_boss_seals_and_does_not_grant_damage_immunity() {
        let (mut world, id) = training(Role::Assassin, 250.);
        let enemy = world.id();
        let mut boss = Encounter::RuinGuardian.spawn(enemy, 215., 211.);
        boss.hp = boss.max_hp / 2;
        boss.rest = 0.;
        boss.pattern = 1;
        assert!(boss.try_encounter_attack(
            &world.players[&id],
            Direction::East,
            &world.arena.layout
        ));
        assert_eq!(boss.motion, Motion::EnemySeal);
        world.enemies.insert(enemy, boss);
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        world.step(assets());
        assert!(world.enemies[&enemy].threat.is_none());
        let boss = world.enemies.get_mut(&enemy).unwrap();
        boss.rest = 0.;
        assert!(!boss.try_encounter_attack(
            &world.players[&id],
            Direction::East,
            &world.arena.layout
        ));
        let actor = world.players.get_mut(&id).unwrap();
        let hp = actor.hp;
        assert!(actor.damage(7, Impact::Normal(Direction::East), world.tick));
        assert_eq!(actor.hp, hp - 7);
        actor.apply_damage(actor.hp, Impact::Normal(Direction::East), world.tick);
        assert_eq!(actor.stealth_ms, 0);
    }

    #[test]
    fn assassin_basic_is_stronger_but_no_longer_reaches_the_previous_outer_range() {
        let (mut world, id) = training(Role::Assassin, 150.);
        world.targets.clear();
        let mut settings = world.settings;
        settings.combat.critical_per_luck = 0.;
        world.set_settings(settings);
        let near = stationary_enemy(&mut world, 176., 211.);
        let far = stationary_enemy(&mut world, 195., 211.);
        input(&mut world, id, 1, None, Some(Action::Attack));
        step_until(&mut world, |world| world.enemies[&near].hp < 200);
        assert_eq!(world.enemies[&near].hp, 195);
        assert_eq!(world.enemies[&far].hp, 200);
    }

    #[test]
    fn aegis_protects_nearby_living_allies_then_expires_and_halves_damage() {
        let (mut world, id) = training(Role::Guardian, 216.);
        let near = world.join("동료");
        let far = world.join("멀리");
        {
            let ally = world.players.get_mut(&near).unwrap();
            ally.x = 245.;
            ally.y = 211.;
        }
        {
            let ally = world.players.get_mut(&far).unwrap();
            ally.x = 430.;
            ally.y = 211.;
        }
        input(&mut world, id, 1, None, Some(Action::Super));
        step_until(&mut world, |world| world.players[&id].guard_ms > 0);
        assert_eq!(world.players[&near].guard_ms, 3000);
        assert_eq!(world.players[&far].guard_ms, 0);
        let ally = world.players.get_mut(&near).unwrap();
        let hp = ally.hp;
        ally.apply_damage(11, Impact::Normal(Direction::East), world.tick);
        assert_eq!(ally.hp, hp - 6);
        for _ in 0..93 {
            world.step(assets());
        }
        assert_eq!(world.players[&near].guard_ms, 0);
    }

    #[test]
    fn pvp_aegis_does_not_protect_the_opponent() {
        let mut world = World::for_mode(RoomMode::Pvp);
        let id = world.join("수호기사");
        let opponent = world.join("상대");
        world.command(
            id,
            Command::Role {
                role: Role::Guardian,
            },
        );
        for (id, x) in [(id, 216.), (opponent, 250.)] {
            let actor = world.players.get_mut(&id).unwrap();
            actor.x = x;
            actor.y = 211.;
            actor.dodge_until = 0;
        }
        input(&mut world, id, 1, None, Some(Action::Super));
        step_until(&mut world, |world| world.players[&id].guard_ms > 0);
        assert_eq!(world.players[&opponent].guard_ms, 0);
    }

    #[test]
    fn summoned_spirits_attack_while_idle_respect_cooldown_and_expire() {
        let (mut world, id) = training(Role::Summoner, 150.);
        world.targets.clear();
        let victim = stationary_enemy(&mut world, 250., 211.);
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        assert_eq!(world.players[&id].summon_count, 1);
        assert_eq!(world.players[&id].motion, Motion::Idle);
        world.step(assets());
        let hp = world.enemies[&victim].hp;
        assert!(hp < 200);
        for _ in 0..15 {
            world.step(assets());
        }
        assert_eq!(world.enemies[&victim].hp, hp);
        for _ in 0..15 {
            world.step(assets());
        }
        assert!(world.enemies[&victim].hp < hp);
        for _ in 0..160 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].summon_count, 0);
        let hp = world.enemies[&victim].hp;
        for _ in 0..35 {
            world.step(assets());
        }
        assert_eq!(world.enemies[&victim].hp, hp);
    }

    #[test]
    fn spirits_wait_for_hit_recovery_instead_of_wasting_a_full_attack_cooldown() {
        let (mut world, id) = training(Role::Summoner, 150.);
        world.targets.clear();
        world.pickup = None;
        let victim = stationary_enemy(&mut world, 240., 211.);
        world.enemies.get_mut(&victim).unwrap().damage(
            3,
            Impact::Normal(Direction::East),
            world.tick,
        );
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        world.step(assets());
        assert_eq!(world.players[&id].summon_cooldown_ms, 0);
        assert_eq!(world.players[&id].summon_pulse_ms, 0);
        assert_eq!(world.enemies[&victim].hp, 197);
        for _ in 0..10 {
            world.step(assets());
        }
        assert!(world.enemies[&victim].hp < 197);
    }

    #[test]
    fn spirits_on_a_platform_damage_ground_enemies_and_choose_an_available_target() {
        let (mut world, id) = training(Role::Summoner, 99.);
        world.targets.clear();
        world.pickup = None;
        let caster = world.players.get_mut(&id).unwrap();
        caster.y = 173.;
        caster.elevation = 12.;
        caster.ground_elevation = 12.;
        let protected = stationary_enemy(&mut world, 135., 173.);
        let available = stationary_enemy(&mut world, 160., 173.);
        world.enemies.get_mut(&protected).unwrap().dodge_until = 100;
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        world.step(assets());
        assert_eq!(world.players[&id].ground_elevation, 12.);
        assert_eq!(world.enemies[&protected].hp, 200);
        assert!(world.enemies[&available].hp < 200);
    }

    #[test]
    fn spirit_legion_summons_three_and_role_change_removes_them() {
        let (mut world, id) = training(Role::Summoner, 216.);
        input(&mut world, id, 1, None, Some(Action::Super));
        step_until(&mut world, |world| world.players[&id].summon_count == 3);
        assert_eq!(world.players[&id].summon_ms, 8000);
        {
            let mut caster = Actor::new_player(99, Role::Summoner, 0., 0.);
            caster.call_spirits(3, 8000);
            caster.grant_experience(100);
            caster.activate_surge(world.tick);
            assert!(caster.surge_active());
            assert_eq!(caster.summon_count, 3);
            let until = caster.surge.as_ref().unwrap().until;
            caster.expire_surge(until);
            assert_eq!(caster.summon_count, 3);
        }
        step_until(&mut world, |world| world.players[&id].motion.looping());
        world.command(
            id,
            Command::Role {
                role: Role::Assassin,
            },
        );
        assert_eq!(world.players[&id].summon_ms, 0);
        assert_eq!(world.players[&id].summon_count, 0);
    }

    #[test]
    fn spirits_only_attack_opponents_in_pvp_and_credit_the_caster() {
        let mut world = World::for_mode(RoomMode::Pvp);
        let id = world.join("소환사");
        let opponent = world.join("상대");
        world.command(
            id,
            Command::Role {
                role: Role::Summoner,
            },
        );
        let hp = world.players[&id].hp;
        for (id, x) in [(id, 150.), (opponent, 240.)] {
            let actor = world.players.get_mut(&id).unwrap();
            actor.x = x;
            actor.y = 211.;
            actor.dodge_until = 0;
            actor.combat_chances.evasion_per_luck = 0.;
        }
        world.players.get_mut(&opponent).unwrap().hp = 1;
        input(&mut world, id, 1, None, Some(Action::Ultimate));
        world.step(assets());
        assert_eq!(world.players[&id].hp, hp);
        assert_eq!(world.players[&opponent].hp, 0);
        assert_eq!(world.players[&id].pvp_score.as_ref().unwrap().knockouts, 1);
    }

    #[test]
    fn archer_basic_fires_three_physical_arrows_and_confirms_each_hit() {
        let (mut world, id) = training(Role::Archer, 55.);
        world.targets.clear();
        world.pickup = None;
        let mut settings = world.settings;
        settings.combat.critical_per_luck = 0.;
        world.set_settings(settings);
        let victim = stationary_enemy(&mut world, 190., 211.);
        input(&mut world, id, 1, None, Some(Action::Attack));
        let mut hits = 0;
        let mut arrows = 0;
        for _ in 0..80 {
            if world.players[&id]
                .combo
                .is_some_and(|c| c.follow_at.is_some() && !c.requested)
            {
                attack_press(&mut world, id);
            }
            let hp = world.enemies[&victim].hp;
            world.step(assets());
            hits += u8::from(world.enemies[&victim].hp < hp);
            arrows += world
                .shots
                .iter()
                .filter(|shot| shot.role == Role::Archer)
                .count();
        }
        assert!(arrows > 0);
        assert_eq!(world.players[&id].ack, 3);
        assert_eq!(hits, 3);
        assert_eq!(world.enemies[&victim].hp, 188);
        assert_eq!(world.players[&id].hit_event, 3);
        assert!(world.projectile_casts.is_empty());
        assert!(world.spell_bursts.is_empty());
    }

    #[test]
    fn archer_arrow_rain_reaches_farther_forward_and_hits_each_target_once() {
        let (mut world, id) = training(Role::Archer, 216.);
        world.targets.clear();
        world.pickup = None;
        let mut settings = world.settings;
        settings.combat.critical_per_luck = 0.;
        world.set_settings(settings);
        let near = stationary_enemy(&mut world, 284., 211.);
        let rear = stationary_enemy(&mut world, 216., 211.);
        let extended = stationary_enemy(&mut world, 390., 211.);
        let far = stationary_enemy(&mut world, 435., 211.);
        input(&mut world, id, 1, None, Some(Action::Super));
        assert_eq!(world.players[&id].motion, Motion::ArrowRain);
        assert_eq!(world.players[&id].cast_center, Some([326.5, 211.]));
        for _ in 0..42 {
            world.step(assets());
        }
        assert_eq!(world.enemies[&near].hp, 194);
        assert_eq!(world.enemies[&extended].hp, 194);
        assert_eq!(world.enemies[&rear].hp, 200);
        assert_eq!(world.enemies[&far].hp, 200);
        assert_eq!(world.players[&id].stats.as_ref().unwrap().mana().0, 66);
    }

    #[test]
    fn mage_basic_pierces_two_enemies_and_retires_the_cast() {
        let (mut world, id) = training(Role::Mage, 200.);
        world.targets.clear();
        let mut settings = world.settings;
        settings.combat.critical_per_luck = 0.;
        world.set_settings(settings);
        let first = stationary_enemy(&mut world, 250., 211.);
        let second = stationary_enemy(&mut world, 280., 211.);
        let third = stationary_enemy(&mut world, 310., 211.);
        world
            .players
            .get_mut(&id)
            .unwrap()
            .start(Motion::Attack, Direction::East);
        step_until(&mut world, |world| !world.shots.is_empty());
        step_until(&mut world, |world| world.shots.is_empty());
        assert_eq!(world.enemies[&first].hp, 198);
        assert_eq!(world.enemies[&second].hp, 198);
        assert_eq!(world.enemies[&third].hp, 200);
        assert_eq!(world.players[&id].hit_event, 1);
        assert!(world.projectile_casts.is_empty());
        assert!(world.spell_bursts.is_empty());
    }

    #[test]
    fn directed_spells_hit_forward_targets_once_without_splash_or_projectiles() {
        for (role, range, damage) in [(Role::Mage, 306., 10), (Role::Archer, 255., 10)] {
            let (mut world, id) = training(role, 55.);
            world.targets.clear();
            let mut settings = world.settings;
            settings.combat.critical_per_luck = 0.;
            world.set_settings(settings);
            let mut victims = Vec::new();
            for (x, y) in [
                (100., 211.),
                (55. + range * 0.5, 211.),
                (55. + range - 5., 211.),
                (55. + range + 10., 211.),
                (220., 235.),
                (40., 211.),
            ] {
                victims.push(stationary_enemy(&mut world, x, y));
            }
            input(&mut world, id, 1, None, Some(Action::Ultimate));
            let mut hits = [0; 6];
            for _ in 0..30 {
                let health: Vec<_> = victims.iter().map(|v| world.enemies[v].hp).collect();
                world.step(assets());
                for (index, victim) in victims.iter().enumerate() {
                    hits[index] += u8::from(world.enemies[victim].hp < health[index]);
                }
                assert!(world.shots.is_empty());
            }
            assert_eq!(hits, [1, 1, 1, 0, 0, 0]);
            assert_eq!(world.players[&id].x, 55.);
            assert_eq!(world.players[&id].motion, Motion::Idle);
            for victim in &victims[..3] {
                assert_eq!(world.enemies[victim].hp, 200 - damage);
            }
            assert!(world.spell_bursts.is_empty());
        }
    }

    #[test]
    fn monk_and_saint_sectors_hit_groups_once_in_all_eight_directions() {
        for role in [Role::Monk, Role::Saint] {
            for direction in [
                Direction::East,
                Direction::West,
                Direction::North,
                Direction::South,
                Direction::Northeast,
                Direction::Northwest,
                Direction::Southeast,
                Direction::Southwest,
            ] {
                let (mut world, id) = training(role, 220.);
                world.targets.clear();
                world.arena.layout.obstacles.clear();
                world.players.get_mut(&id).unwrap().y = 160.;
                let mut settings = world.settings;
                settings.combat.critical_per_luck = 0.;
                world.set_settings(settings);
                let (dx, dy) = direction.vector();
                let mut front = Vec::new();
                for offset in [-0.6_f32, 0., 0.6] {
                    let (sin, cos) = offset.sin_cos();
                    front.push(stationary_enemy(
                        &mut world,
                        220. + (dx * cos - dy * sin) * 35.,
                        160. + (dx * sin + dy * cos) * 35.,
                    ));
                }
                let rear = stationary_enemy(&mut world, 220. - dx * 55., 160. - dy * 55.);
                let far = stationary_enemy(&mut world, 220. + dx * 110., 160. + dy * 110.);
                world
                    .players
                    .get_mut(&id)
                    .unwrap()
                    .start(Motion::Attack, direction);
                for _ in 0..20 {
                    world.step(assets());
                }
                let damage = if role == Role::Monk { 5 } else { 3 };
                for target in front {
                    assert_eq!(
                        world.enemies[&target].hp,
                        200 - damage,
                        "{role:?} {direction:?}"
                    );
                }
                assert_eq!(world.enemies[&rear].hp, 200);
                assert_eq!(
                    world.enemies[&far].hp,
                    200,
                    "{role:?} {direction:?} far {:?}",
                    (world.enemies[&far].x, world.enemies[&far].y)
                );
                assert_eq!(world.players[&id].hit_event, 1);
            }
        }
    }

    #[test]
    fn saint_protection_and_monk_uppercut_do_not_hit_rear_targets() {
        for role in [Role::Monk, Role::Saint] {
            let (mut world, id) = training(role, 220.);
            world.targets.clear();
            let rear = stationary_enemy(&mut world, 190., 211.);
            world
                .players
                .get_mut(&id)
                .unwrap()
                .start(Motion::Ultimate, Direction::East);
            for _ in 0..25 {
                world.step(assets());
            }
            assert_eq!(world.enemies[&rear].hp < 200, false);
        }
    }
    #[test]
    fn pvp_mage_laser_credits_each_forward_knockout_once() {
        let mut world = World::for_mode(RoomMode::Pvp);
        world.arena.layout.obstacles.clear();
        let caster = world.join("마법사");
        world.command(caster, Command::Role { role: Role::Mage });
        let mut rivals = Vec::new();
        for (x, y) in [(200., 211.), (230., 211.), (260., 211.), (265., 211.)] {
            let id = world.join("상대");
            let actor = world.players.get_mut(&id).unwrap();
            (actor.x, actor.y, actor.hp) = (x, y, 1);
            rivals.push(id);
        }
        world.tick = world.settings.timings.protection_ticks();
        let mut settings = world.settings;
        settings.combat.critical_per_luck = 0.;
        settings.combat.evasion_per_luck = 0.;
        world.set_settings(settings);
        let actor = world.players.get_mut(&caster).unwrap();
        (actor.x, actor.y) = (150., 211.);
        actor.start(Motion::Ultimate, Direction::East);
        step_until(&mut world, |world| {
            world.players[&caster].pvp_score.unwrap().knockouts == 4
        });
        for _ in 0..8 {
            world.step(assets());
        }
        assert_eq!(world.players[&caster].pvp_score.unwrap().knockouts, 4);
        assert_eq!(world.players[&caster].hit_event, 1);
        assert_eq!(world.players[&caster].hp, world.players[&caster].max_hp);
        for rival in rivals {
            assert_eq!(world.players[&rival].hp, 0);
            assert_eq!(world.players[&rival].pvp_score.unwrap().defeats, 1);
        }
        assert!(world.projectile_casts.is_empty());
    }
    #[test]
    fn fortress_world_rescues_teammates_and_retries_a_destroyed_cart_on_the_room_clock() {
        let mut world = World::for_room(RoomMode::Scenario, ScenarioId::Fortress);
        let id = world.join("호위");
        let ally = world.join("구조");
        {
            let p = world.players.get_mut(&id).unwrap();
            p.x = 430.;
            p.y = 960.;
        }
        world.step(assets());
        world.enemies.clear();
        {
            let p = world.players.get_mut(&ally).unwrap();
            p.x = 440.;
            p.y = 960.;
            p.hp = 0;
        }
        for _ in 0..90 {
            world.step(assets());
        }
        assert!(world.players[&ally].hp > 0);
        let x = world
            .scenario
            .as_ref()
            .unwrap()
            .mission
            .as_ref()
            .unwrap()
            .cart
            .x;
        world
            .scenario
            .as_mut()
            .unwrap()
            .mission
            .as_mut()
            .unwrap()
            .cart
            .hp = 1;
        stationary_enemy(&mut world, x + 10., 960.);
        for _ in 0..30 {
            world.step(assets());
        }
        assert!(world.scenario.as_ref().unwrap().phase == scenario::Phase::Retry);
        let paused_tick = world.tick;
        for _ in 0..151 {
            world.step(assets());
        }
        assert!(world.scenario.as_ref().unwrap().phase == scenario::Phase::Explore);
        assert!(world.tick <= paused_tick + 1);
        assert!(world.enemies.is_empty());
        assert_eq!(world.players[&id].hp, world.players[&id].max_hp);
    }
    #[test]
    fn companion_fights_for_the_player_without_friendly_fire_and_can_be_recalled_after_death() {
        let mut world = World::for_room(RoomMode::Scenario, ScenarioId::Fortress);
        let id = world.join("지원 요청");
        {
            let p = world.players.get_mut(&id).unwrap();
            p.x = 430.;
            p.y = 960.;
        }
        world.step(assets());
        world.enemies.clear();
        world.command(id, Command::Companion { summon: true });
        let npc_id = world.players.values().find(|a| a.npc).unwrap().id;
        let victim = stationary_enemy(&mut world, 478., 960.);
        let hp = world.players[&id].hp;
        for _ in 0..120 {
            world.step(assets());
        }
        assert!(world.enemies[&victim].hp < 200);
        assert_eq!(world.players[&id].hp, hp);
        assert_eq!(world.count(), 1);
        world.players.get_mut(&npc_id).unwrap().hp = 0;
        world.step(assets());
        world.command(id, Command::Companion { summon: true });
        assert_eq!(world.players[&npc_id].hp, 0);
        world.room_tick = world.companion_ready_at;
        world.command(id, Command::Companion { summon: true });
        assert!(world.players.values().any(|a| a.npc && a.hp > 0));
        assert!(!world.players.contains_key(&npc_id));
    }

    #[test]
    fn companion_follows_a_real_route_and_does_not_steal_pickups() {
        let mut world = World::for_room(RoomMode::Scenario, ScenarioId::Fortress);
        let id = world.join("동행");
        world.command(id, Command::Companion { summon: true });
        let npc_id = world.players.values().find(|a| a.npc).unwrap().id;
        let p = world.players.get_mut(&id).unwrap();
        p.x = 260.;
        p.y = 960.;
        let before = world.players[&npc_id].x;
        for _ in 0..30 {
            world.step(assets());
        }
        assert!(world.players[&npc_id].x > before + 20.);
        world.enemies.clear();
        world.players.get_mut(&id).unwrap().x = 114.;
        {
            let npc = world.players.get_mut(&npc_id).unwrap();
            npc.x = 430.;
            npc.y = 960.;
            npc.hp = 100;
        }
        world.pickup = Some(Pickup {
            id: 999,
            x: 430.,
            y: 960.,
        });
        world.step(assets());
        assert!(world.pickup.is_some());
    }
    #[test]
    fn slow_ground_changes_real_walk_speed_and_jumping_clears_the_effect() {
        let (mut normal, id) = training(Role::Swordsman, 150.);
        let (mut slow, slow_id) = training(Role::Swordsman, 150.);
        slow.arena.layout.hazards.push(hazards::Hazard {
            rect: Rect {
                x: 100.,
                y: 190.,
                width: 300.,
                height: 70.,
            },
            kind: hazards::HazardKind::Slow,
        });
        input(&mut normal, id, 1, Some(Direction::East), None);
        input(&mut slow, slow_id, 1, Some(Direction::East), None);
        for _ in 0..20 {
            normal.step(assets());
            slow.step(assets());
        }
        let ratio = (slow.players[&slow_id].x - 150.) / (normal.players[&id].x - 150.);
        assert!((ratio - 0.65).abs() < 0.002);
        assert_eq!(slow.players[&slow_id].terrain_speed_scale, Some(0.65));
        input(
            &mut slow,
            slow_id,
            2,
            Some(Direction::East),
            Some(Action::Jump),
        );
        for _ in 0..4 {
            slow.step(assets());
        }
        assert!(slow.players[&slow_id].elevation > 2.);
        assert!(slow.players[&slow_id].terrain_speed_scale.is_none());
    }

    #[test]
    fn quiet_area_regeneration_does_not_cancel_ground_damage() {
        let mut world = World::for_mode(RoomMode::Scenario);
        let id = world.join("독성 지대");
        world.defeats = 1;
        let zone = &world.arena.layout.hazards[0];
        let (x, y) = (zone.rect.x + 10., zone.rect.y + 10.);
        let actor = world.players.get_mut(&id).unwrap();
        actor.x = x;
        actor.y = y;
        actor.hp = 100;
        for _ in 0..30 {
            world.step(assets());
        }
        assert_eq!(world.players[&id].hp, 98);
    }
    #[test]
    fn one_press_lands_only_one_basic_hit_for_every_role_even_with_release_packets() {
        for role in Role::ALL {
            let (mut world, id) = training(role, 250.);
            world.targets.truncate(1);
            attack_press(&mut world, id);
            step_until(&mut world, |world| world.players[&id].hit_event == 1);
            let repeated = world.players[&id].ack;
            input(&mut world, id, repeated, None, Some(Action::Attack));
            for _ in 0..27 {
                let seq = world.players[&id].ack + 1;
                input(&mut world, id, seq, None, None);
                world.step(assets());
                assert_eq!(world.players[&id].hit_event, 1, "{role:?} auto-followed");
            }
            assert!(world.players[&id].combo.is_none());
        }
    }

    #[test]
    fn early_presses_are_not_buffered_and_each_landed_stage_needs_a_new_press() {
        for role in Role::ALL {
            let (mut world, id) = training(role, 250.);
            world.targets.truncate(1);
            attack_press(&mut world, id);
            attack_press(&mut world, id);
            attack_press(&mut world, id);
            for expected in 1..=3 {
                step_until(&mut world, |world| world.players[&id].hit_event == expected);
                for _ in 0..2 {
                    world.step(assets());
                    assert_eq!(world.players[&id].hit_event, expected);
                }
                if expected < 3 {
                    attack_press(&mut world, id);
                }
            }
            assert_eq!(world.players[&id].ack, 5);
        }
    }

    #[test]
    fn late_input_starts_over_and_landing_closes_the_air_followup_window() {
        let (mut world, id) = training(Role::Swordsman, 250.);
        world.targets.truncate(1);
        attack_press(&mut world, id);
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        for _ in 0..26 {
            world.step(assets());
        }
        attack_press(&mut world, id);
        assert_eq!(world.players[&id].motion, Motion::Attack);
        let (mut world, id) = training(Role::Swordsman, 245.);
        world.targets.truncate(1);
        input(&mut world, id, 1, None, Some(Action::Jump));
        world.step(assets());
        attack_press(&mut world, id);
        step_until(&mut world, |world| world.players[&id].hit_event == 1);
        step_until(&mut world, |world| world.players[&id].jump_ms.is_none());
        assert!(world.players[&id].combo.is_none());
        attack_press(&mut world, id);
        assert_eq!(world.players[&id].motion, Motion::Attack);
    }
}
