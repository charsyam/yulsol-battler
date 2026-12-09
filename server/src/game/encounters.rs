use super::settings::DropChances;
use super::{
    ATTACK_HEIGHT, Actor, ArenaLayout, AttackDamage, ContactResult, Direction, Impact, Motion,
    ONLINE_MOVE_SCALE, ProjectileCast, Rect, Role, RoomMode, STEP, Shot,
};
use rand::rngs::StdRng;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;

const VOLLEY_SPACING: f32 = 0.42;
pub(super) const ENEMY_MOVE_BOOST: f32 = 1.05;

pub(super) fn potion_drop_chance(
    rates: DropChances,
    mode: RoomMode,
    encounter: Option<Encounter>,
) -> f64 {
    let percent = match encounter {
        Some(unit) if unit.is_boss() => rates.boss,
        Some(unit) if unit.is_elite() => rates.elite,
        _ if mode == RoomMode::Scenario => rates.scenario,
        _ => rates.survival,
    };
    percent / 100.
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Encounter {
    Elite,
    Boss,
    Briarling,
    StoneHound,
    SporeWeaver,
    TunnelMaw,
    ShardWisp,
    IronBulwark,
    RuinGuardian,
    FenStalker,
    BogLantern,
    MireColossus,
    RimeWolf,
    IceMantis,
    GlacierWarden,
}

impl Encounter {
    pub(super) fn is_scenario_boss(self) -> bool {
        matches!(
            self,
            Self::RuinGuardian | Self::MireColossus | Self::GlacierWarden
        )
    }

    pub(super) fn is_boss(self) -> bool {
        self == Self::Boss || self.is_scenario_boss()
    }

    pub(super) fn is_elite(self) -> bool {
        matches!(
            self,
            Self::Elite | Self::StoneHound | Self::TunnelMaw | Self::IronBulwark | Self::IceMantis
        )
    }

    pub(super) fn wave(wave: u32) -> [Option<Self>; 2] {
        [
            (wave > 0 && wave.is_multiple_of(3)).then_some(Self::Elite),
            (wave > 0 && wave.is_multiple_of(5)).then_some(Self::Boss),
        ]
    }

    pub(super) fn spawn(self, id: u32, x: f32, y: f32) -> Actor {
        let (role, hp, speed) = match self {
            Self::Elite => (Role::Monk, 36, 45.),
            Self::Boss => (Role::Swordsman, 96, 47.),
            Self::Briarling => (Role::Monk, 15, 51.),
            Self::StoneHound => (Role::Monk, 30, 58.),
            Self::SporeWeaver => (Role::Mage, 26, 40.),
            Self::TunnelMaw => (Role::Monk, 38, 55.),
            Self::ShardWisp => (Role::Mage, 34, 52.),
            Self::IronBulwark => (Role::Saint, 44, 38.),
            Self::RuinGuardian => (Role::Swordsman, 150, 47.),
            Self::FenStalker => (Role::Monk, 23, 57.),
            Self::BogLantern => (Role::Mage, 32, 43.),
            Self::MireColossus => (Role::Monk, 164, 42.),
            Self::RimeWolf => (Role::Monk, 24, 64.),
            Self::IceMantis => (Role::Saint, 47, 48.),
            Self::GlacierWarden => (Role::Swordsman, 180, 43.),
        };
        let mut actor = Actor::new(id, role, x, y, hp);
        actor.encounter = Some(self);
        actor.knockback_immune = self.is_boss();
        actor.speed = speed * (0.8 * ENEMY_MOVE_BOOST) * ONLINE_MOVE_SCALE;
        actor
    }

    fn patterns(self, wounded: bool) -> &'static [Motion] {
        match self {
            Self::Elite => &[Motion::EnemyCleave],
            Self::Boss => &[Motion::EnemyCharge, Motion::EnemyQuake],
            Self::Briarling => &[Motion::EnemyCleave],
            Self::StoneHound => &[Motion::EnemyCharge],
            Self::SporeWeaver => &[Motion::EnemySpores],
            Self::TunnelMaw => &[Motion::EnemyBurrow, Motion::EnemyCleave],
            Self::ShardWisp => &[Motion::EnemyVolley],
            Self::IronBulwark => &[Motion::EnemyCleave, Motion::EnemyQuake],
            Self::FenStalker => &[
                Motion::EnemyBurrow,
                Motion::EnemyCharge,
                Motion::EnemyCleave,
            ],
            Self::BogLantern => &[Motion::EnemySpores, Motion::EnemyVolley],
            Self::RimeWolf => &[Motion::EnemyCharge, Motion::EnemySweep],
            Self::IceMantis => &[Motion::EnemyFaults, Motion::EnemySweep, Motion::EnemyCross],
            Self::MireColossus if wounded => &[
                Motion::EnemyBurrow,
                Motion::EnemyRing,
                Motion::EnemyQuake,
                Motion::EnemySpores,
            ],
            Self::MireColossus => &[Motion::EnemySpores, Motion::EnemySweep, Motion::EnemyQuake],
            Self::GlacierWarden if wounded => &[
                Motion::EnemySeal,
                Motion::EnemyCross,
                Motion::EnemyRing,
                Motion::EnemyFaults,
            ],
            Self::GlacierWarden => &[
                Motion::EnemyFaults,
                Motion::EnemyVolley,
                Motion::EnemyCross,
                Motion::EnemySweep,
            ],
            Self::RuinGuardian if wounded => &[
                Motion::EnemyRing,
                Motion::EnemySeal,
                Motion::EnemyFaults,
                Motion::EnemyVolley,
                Motion::EnemyCross,
                Motion::EnemySweep,
            ],
            Self::RuinGuardian => &[
                Motion::EnemySweep,
                Motion::EnemyCharge,
                Motion::EnemyFaults,
                Motion::EnemyQuake,
                Motion::EnemyCross,
            ],
        }
    }

    pub(super) fn monster_body(self) -> Option<Rect> {
        let (width, height) = match self {
            Self::Briarling => (26., 25.),
            Self::StoneHound => (30., 31.),
            Self::SporeWeaver => (30., 30.),
            Self::TunnelMaw => (32., 26.),
            Self::ShardWisp => (27., 36.),
            Self::IronBulwark => (40., 45.),
            Self::Boss => (54., 68.),
            Self::RuinGuardian => (71., 88.),
            Self::FenStalker => (37., 28.),
            Self::BogLantern => (28., 34.),
            Self::MireColossus => (74., 69.),
            Self::RimeWolf => (33., 33.),
            Self::IceMantis => (40., 45.),
            Self::GlacierWarden => (70., 86.),
            Self::Elite => return None,
        };
        Some(Rect {
            x: -width / 2.,
            y: -height,
            width,
            height,
        })
    }

    fn damage(self, damage: u16) -> u16 {
        match self {
            Self::Briarling => 7,
            Self::StoneHound => 13,
            Self::FenStalker | Self::RimeWolf => 12,
            _ => damage,
        }
    }
}

impl Actor {
    pub(super) fn guarded_damage(&self, damage: AttackDamage, impact: Impact, amount: u16) -> u16 {
        if self.encounter != Some(Encounter::IronBulwark)
            || !self.motion.looping()
            || damage.magical()
        {
            return amount;
        }
        let incoming = match impact {
            Impact::Normal(direction) | Impact::Technique { direction, .. } => direction.vector(),
            Impact::Super { origin, .. } => {
                Direction::toward(self.x - origin[0], self.y - origin[1]).vector()
            }
            Impact::Storm(_) | Impact::Seal(_) => return amount,
        };
        let front = self.direction.vector();
        if front.0 * incoming.0 + front.1 * incoming.1 < -0.5 {
            amount.div_ceil(4)
        } else {
            amount
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Warning {
    pub(crate) frames: [u16; 8],
    range: f32,
    damage: u16,
    knockback: f32,
}

impl Motion {
    pub(crate) const ENCOUNTER_MOTIONS: [Self; 11] = [
        Self::EnemyCleave,
        Self::EnemyCharge,
        Self::EnemyQuake,
        Self::EnemySpores,
        Self::EnemyBurrow,
        Self::EnemyVolley,
        Self::EnemyCross,
        Self::EnemySweep,
        Self::EnemyRing,
        Self::EnemyFaults,
        Self::EnemySeal,
    ];

    pub(crate) fn warning(self) -> Option<Warning> {
        let (frames, range, damage, knockback) = match self {
            Self::EnemyCleave => ([160, 160, 160, 160, 75, 75, 100, 125], 46., 14, 20.),
            Self::EnemyCharge => ([175, 175, 175, 175, 120, 120, 130, 150], 112., 18, 28.),
            Self::EnemyQuake => ([210, 210, 210, 210, 90, 90, 145, 155], 62., 22, 34.),
            Self::EnemySpores => ([210, 200, 210, 210, 160, 170, 180, 130], 172., 10, 4.),
            Self::EnemyBurrow => ([180, 145, 160, 175, 105, 100, 130, 140], 148., 15, 18.),
            Self::EnemyVolley => ([170, 155, 155, 145, 105, 105, 120, 150], 196., 10, 6.),
            Self::EnemyCross => ([225, 240, 225, 240, 95, 100, 180, 160], 151., 25, 28.),
            Self::EnemySweep => ([155, 175, 195, 210, 105, 110, 165, 160], 103., 17, 23.),
            Self::EnemyRing => ([230, 225, 235, 230, 115, 130, 160, 140], 132., 22, 27.),
            Self::EnemyFaults => ([195, 200, 205, 220, 180, 220, 240, 180], 166., 19, 14.),
            Self::EnemySeal => ([300, 300, 280, 190, 80, 95, 180, 160], 170., 24, 0.),
            _ => return None,
        };
        Some(Warning {
            frames,
            range,
            damage,
            knockback,
        })
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum Area {
    Lane {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        from: f32,
        to: f32,
        half_width: f32,
    },
    Ellipse {
        x: f32,
        y: f32,
        rx: f32,
        ry: f32,
    },
    Pods {
        centers: [[f32; 2]; 3],
        rx: f32,
        ry: f32,
    },
    Cone {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        reach: f32,
        spread: f32,
    },
    Cross {
        x: f32,
        y: f32,
        reach: f32,
        half_width: f32,
    },
    Sweep {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        radius: f32,
        angle: f32,
    },
    Ring {
        x: f32,
        y: f32,
        rx: f32,
        ry: f32,
        inner: f32,
    },
    Faults {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        from: f32,
        to: f32,
        half_width: f32,
        lane_spacing: f32,
    },
}

impl Area {
    fn contains(self, x: f32, y: f32) -> bool {
        match self {
            Self::Lane {
                x: ox,
                y: oy,
                dx,
                dy,
                from,
                to,
                half_width,
            } => {
                let (x, y) = (x - ox, y - oy);
                let forward = x * dx + y * dy;
                (from..=to).contains(&forward) && (x * dy - y * dx).abs() <= half_width
            }
            Self::Ellipse {
                x: ox,
                y: oy,
                rx,
                ry,
            } => ((x - ox) / rx).powi(2) + ((y - oy) / ry).powi(2) <= 1.,
            Self::Pods { centers, rx, ry } => centers
                .into_iter()
                .any(|[ox, oy]| ((x - ox) / rx).powi(2) + ((y - oy) / ry).powi(2) <= 1.),
            Self::Cone {
                x: ox,
                y: oy,
                dx,
                dy,
                reach,
                spread,
            } => {
                let (x, y) = (x - ox, y - oy);
                let forward = x * dx + y * dy;
                (0. ..=reach).contains(&forward) && (x * dy - y * dx).abs() <= 9. + forward * spread
            }
            Self::Cross {
                x: ox,
                y: oy,
                reach,
                half_width,
            } => {
                let (x, y) = ((x - ox).abs(), (y - oy).abs());
                (x <= reach && y <= half_width) || (y <= reach && x <= half_width)
            }
            Self::Sweep {
                x: ox,
                y: oy,
                dx,
                dy,
                radius,
                angle,
            } => {
                let (x, y) = (x - ox, y - oy);
                let distance = x.hypot(y);
                distance <= radius && x * dx + y * dy >= distance * angle.cos()
            }
            Self::Ring {
                x: ox,
                y: oy,
                rx,
                ry,
                inner,
            } => {
                let distance = ((x - ox) / rx).powi(2) + ((y - oy) / ry).powi(2);
                (inner * inner..=1.).contains(&distance)
            }
            Self::Faults { .. } => (0..3).any(|index| self.fault_lane(index).contains(x, y)),
        }
    }

    fn fault_lane(self, index: usize) -> Self {
        let Self::Faults {
            x,
            y,
            dx,
            dy,
            from,
            to,
            half_width,
            lane_spacing,
        } = self
        else {
            return self;
        };
        let shift = [0., -lane_spacing, lane_spacing][index];
        Self::Lane {
            x: x - dy * shift,
            y: y + dx * shift,
            dx,
            dy,
            from,
            to,
            half_width,
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Threat {
    area: Area,
    active_area: Option<Area>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) target: Option<u32>,
    #[serde(skip)]
    traveled: f32,
}

fn plan(
    actor: &Actor,
    target: &Actor,
    motion: Motion,
    direction: Direction,
    warning: Warning,
    layout: &ArenaLayout,
) -> Option<Area> {
    let (x, y) = (actor.x, actor.y);
    let (dx, dy) = direction.vector();
    if matches!(motion, Motion::EnemyVolley | Motion::EnemySpores)
        && !layout.clear_attack_path((x, y), (target.x, target.y), ATTACK_HEIGHT)
    {
        return None;
    }
    if motion == Motion::EnemyBurrow && !layout.clear_path((x, y), (target.x, target.y)) {
        return None;
    }
    Some(match motion {
        Motion::EnemyQuake => Area::Ellipse {
            x,
            y,
            rx: warning.range,
            ry: 41.,
        },
        Motion::EnemySpores => Area::Pods {
            centers: [
                [target.x - 20., target.y - 12.],
                [target.x + 20., target.y - 12.],
                [target.x, target.y + 18.],
            ],
            rx: 24.,
            ry: 21.,
        },
        Motion::EnemyBurrow => Area::Ellipse {
            x: target.x,
            y: target.y,
            rx: 30.,
            ry: 23.,
        },
        Motion::EnemyVolley => Area::Cone {
            x,
            y,
            dx,
            dy,
            reach: warning.range,
            spread: VOLLEY_SPACING.tan(),
        },
        Motion::EnemyCross => Area::Cross {
            x,
            y,
            reach: warning.range,
            half_width: 24.,
        },
        Motion::EnemySweep => Area::Sweep {
            x,
            y,
            dx,
            dy,
            radius: warning.range,
            angle: PI * 0.37,
        },
        Motion::EnemyRing => Area::Ring {
            x,
            y,
            rx: warning.range,
            ry: 92.,
            inner: 0.4,
        },
        Motion::EnemySeal => Area::Ellipse {
            x,
            y,
            rx: warning.range,
            ry: warning.range,
        },
        Motion::EnemyFaults => Area::Faults {
            x,
            y,
            dx,
            dy,
            from: -14.,
            to: warning.range,
            half_width: 17.,
            lane_spacing: 48.,
        },
        _ => {
            let mut to = 0.;
            for step in 1..=warning.range as u32 {
                let distance = step as f32;
                let (tx, ty) = (x + dx * distance, y + dy * distance);
                if !layout.walkable(tx, ty) {
                    break;
                }
                to = distance;
            }
            Area::Lane {
                x,
                y,
                dx,
                dy,
                from: 0.,
                to,
                half_width: 16.,
            }
        }
    })
}

impl Actor {
    pub(super) fn try_encounter_attack(
        &mut self,
        target: &Actor,
        direct: Direction,
        layout: &ArenaLayout,
    ) -> bool {
        if target.hp == 0 || target.stealth_ms > 0 {
            return false;
        }
        let Some(encounter) = self.encounter else {
            return false;
        };
        let wounded = self.hp <= self.max_hp / 2;
        let patterns = encounter.patterns(wounded);
        for offset in 0..patterns.len() {
            let index = (self.pattern + offset) % patterns.len();
            let motion = patterns[index];
            let warning = motion.warning().expect("encounter has a warning pattern");
            if (target.x - self.x).hypot(target.y - self.y) > warning.range + 16. {
                continue;
            }
            let Some(area) = plan(self, target, motion, direct, warning, layout) else {
                continue;
            };
            let aim = match area {
                Area::Ring { x, y, rx, ry, .. } => Area::Ellipse { x, y, rx, ry },
                area => area,
            };
            if !aim.contains(target.x, target.y) {
                continue;
            }
            if self.rest == 0. {
                self.start(motion, direct);
                self.pattern = (index + 1) % patterns.len();
                self.rest = match encounter {
                    unit if unit.is_scenario_boss() && wounded => 1300.,
                    Encounter::RimeWolf => 1250.,
                    _ => 1650.,
                };
                self.threat = Some(Threat {
                    area,
                    active_area: None,
                    target: (motion == Motion::EnemySeal).then_some(target.id),
                    traveled: 0.,
                });
            }
            return true;
        }
        false
    }
}

pub(super) fn strike(
    actor: &mut Actor,
    victims: &mut BTreeMap<u32, Actor>,
    warning: Warning,
    tick: u64,
    rng: &mut StdRng,
    layout: &ArenaLayout,
) {
    let fade = if matches!(actor.motion, Motion::EnemySpores | Motion::EnemyFaults) {
        7
    } else {
        6
    };
    if !(4..fade).contains(&actor.pose) {
        return;
    }
    let Some(mut threat) = actor.threat else {
        return;
    };
    if actor.motion == Motion::EnemySeal {
        if actor.pose == 4 && !actor.launched {
            actor.launched = true;
            if let Some(victim) = threat
                .target
                .and_then(|id| victims.get_mut(&id))
                .filter(|victim| victim.stealth_ms == 0)
            {
                let direction = Direction::toward(victim.x - actor.x, victim.y - actor.y);
                let damage = AttackDamage::encounter(warning.damage, actor.motion);
                victim.receive_attack(damage, Impact::Seal(direction), tick, rng);
            }
        }
        return;
    }
    let mut area = threat.area.fault_lane(actor.pose - 4);
    if actor.motion == Motion::EnemyBurrow
        && !actor.launched
        && let Area::Ellipse { x, y, .. } = area
    {
        actor.launched = true;
        if !layout.clear_path((actor.x, actor.y), (x, y)) {
            actor.start(Motion::Idle, actor.direction);
            return;
        }
        actor.x = x;
        actor.y = y;
    }
    if actor.motion == Motion::EnemyCharge
        && let Area::Lane {
            x,
            y,
            dx,
            dy,
            to,
            half_width,
            ..
        } = area
    {
        let (px, py) = (actor.x, actor.y);
        let before = threat.traveled;
        let duration = f32::from(warning.frames[4] + warning.frames[5]) * 1.15;
        let next = (before + to * STEP / duration).min(to);
        actor.translate(layout, x + dx * next - px, y + dy * next - py);
        let now = ((actor.x - x) * dx + (actor.y - y) * dy).max(0.);
        actor.vx += (actor.x - px) * 1000. / STEP;
        actor.vy += (actor.y - py) * 1000. / STEP;
        area = Area::Lane {
            x,
            y,
            dx,
            dy,
            from: before.min(now),
            to: (now + 7.).min(to),
            half_width,
        };
        threat.traveled = now;
        threat.active_area = Some(area);
        actor.threat = Some(threat);
    }

    let base = actor
        .encounter
        .map_or(warning.damage, |encounter| encounter.damage(warning.damage));
    let damage = AttackDamage::encounter(base, actor.motion);
    for victim in victims
        .values_mut()
        .filter(|victim| victim.hp > 0 && victim.elevation - victim.ground_elevation <= 1.)
    {
        if actor.contacts.contains(&victim.id) || !area.contains(victim.x, victim.y) {
            continue;
        }
        let direction = if matches!(
            actor.motion,
            Motion::EnemyQuake
                | Motion::EnemyCross
                | Motion::EnemyBurrow
                | Motion::EnemyRing
                | Motion::EnemySweep
        ) {
            Direction::toward(victim.x - actor.x, victim.y - actor.y)
        } else {
            actor.direction
        };
        let contact = victim.receive_attack(
            damage,
            Impact::Technique {
                direction,
                chain: None,
                basic: false,
                lift: false,
                shove: Some(warning.knockback),
            },
            tick,
            rng,
        );
        if !matches!(contact, ContactResult::Blocked) {
            actor.contacts.insert(victim.id);
        }
    }
}

pub(super) fn launch_volley(
    actor: &mut Actor,
    shots: &mut Vec<Shot>,
    casts: &mut BTreeMap<u32, ProjectileCast>,
    next_id: &mut u32,
    warning: Warning,
) {
    if actor.pose != 4 || actor.launched {
        return;
    }
    actor.launched = true;
    let cast = *next_id;
    let angles = [-VOLLEY_SPACING, 0., VOLLEY_SPACING];
    let (aim_x, aim_y) = actor.direction.vector();
    casts.insert(
        cast,
        ProjectileCast {
            owner: actor.id,
            chain: None,
            motion: actor.motion,
            remaining: angles.len(),
            landed: false,
            contacts: BTreeSet::new(),
        },
    );
    for offset in angles {
        let (sin, cos) = offset.sin_cos();
        let (dx, dy) = (aim_x * cos - aim_y * sin, aim_x * sin + aim_y * cos);
        shots.push(Shot {
            id: *next_id,
            x: actor.x + dx * 13.,
            y: actor.y - 14. + dy * 13.,
            vx: dx * 206.,
            vy: dy * 206.,
            direction: Direction::East,
            motion: actor.motion,
            role: actor.role,
            width: 16.,
            height: 8.,
            angle: dy.atan2(dx),
            side: offset != 0.,
            cast,
            player: false,
            damage: AttackDamage::encounter(warning.damage, Motion::EnemyVolley),
            height_z: actor.elevation + ATTACK_HEIGHT,
            left: warning.range,
            pierce: 1,
        });
        *next_id += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Action;
    use rand::SeedableRng;

    #[test]
    fn reinforcement_rolls_start_at_three_and_favor_larger_late_waves() {
        let mut rng = StdRng::seed_from_u64(42);
        let settings = super::super::GameSettings::default();
        for wave in 0..4 {
            assert_eq!(settings.reinforcement_count(wave, false, &mut rng), 3);
        }
        for (wave, boss, range) in [(4, false, 3..=4), (5, true, 4..=5), (30, true, 4..=10)] {
            assert!(
                (0..100)
                    .all(|_| range.contains(&settings.reinforcement_count(wave, boss, &mut rng)))
            );
        }
        let rolls: Vec<_> = (0..1000)
            .map(|_| settings.reinforcement_count(28, false, &mut rng))
            .collect();
        assert_eq!(rolls.iter().min(), Some(&3));
        assert_eq!(rolls.iter().max(), Some(&10));
        assert!(rolls.iter().sum::<usize>() > rolls.len() * 7);
    }
    #[test]
    fn scenario_ground_attacks_have_distinct_footprints() {
        let layout = ArenaLayout::scenario(crate::game::ScenarioId::Ruins);
        let caster = Encounter::SporeWeaver.spawn(1, 344., 505.);
        let target = Actor::new(2, Role::Monk, 415., 505., 200);
        let warning = |motion: Motion| motion.warning().unwrap();
        let spores = plan(
            &caster,
            &target,
            Motion::EnemySpores,
            Direction::East,
            warning(Motion::EnemySpores),
            &layout,
        )
        .unwrap();
        assert!(spores.contains(target.x + 33., target.y - 11.));
        assert!(!spores.contains(target.x, target.y + 45.));
        let burrow = plan(
            &caster,
            &target,
            Motion::EnemyBurrow,
            Direction::East,
            warning(Motion::EnemyBurrow),
            &layout,
        )
        .unwrap();
        assert!(burrow.contains(target.x, target.y));
        assert!(!burrow.contains(target.x + 33., target.y - 11.));
        let cross = plan(
            &caster,
            &target,
            Motion::EnemyCross,
            Direction::East,
            warning(Motion::EnemyCross),
            &layout,
        )
        .unwrap();
        assert!(cross.contains(caster.x, caster.y + 90.));
        assert!(!cross.contains(caster.x + 40., caster.y + 40.));
        assert_ne!(
            Encounter::RuinGuardian.patterns(false),
            Encounter::RuinGuardian.patterns(true)
        );
    }

    #[test]
    fn boss_area_attacks_hit_platform_riders_but_still_allow_jump_dodges() {
        let layout = ArenaLayout::training();
        let mut caster = Encounter::Boss.spawn(1, 99., 192.);
        let motion = Motion::EnemyQuake;
        let warning = motion.warning().unwrap();
        let mut rider = Actor::new_player(2, Role::Swordsman, 99., 173.);
        rider.ground_elevation = 12.;
        rider.elevation = 12.;
        rider.combat_chances.evasion_per_luck = 0.;
        let mut jumping = Actor::new_player(3, Role::Swordsman, 99., 173.);
        jumping.ground_elevation = 12.;
        jumping.elevation = 30.;
        jumping.jump_ms = Some(100.);
        let mut victims = BTreeMap::from([(2, rider), (3, jumping)]);
        let area = plan(
            &caster,
            &victims[&2],
            motion,
            Direction::North,
            warning,
            &layout,
        )
        .unwrap();
        caster.start(motion, Direction::North);
        caster.pose = 4;
        caster.threat = Some(Threat {
            area,
            active_area: None,
            target: None,
            traveled: 0.,
        });
        let mut rng = StdRng::seed_from_u64(0);
        strike(&mut caster, &mut victims, warning, 100, &mut rng, &layout);
        assert!(victims[&2].hp < 200);
        assert_eq!(victims[&3].hp, 200);
    }

    #[test]
    fn volley_spawns_three_diverging_bolts_once() {
        let mut caster = Encounter::ShardWisp.spawn(1, 344., 505.);
        caster.start(Motion::EnemyVolley, Direction::East);
        caster.pose = 4;
        let (mut shots, mut casts, mut next_id) = (Vec::new(), BTreeMap::new(), 2);
        let warning = Motion::EnemyVolley.warning().unwrap();
        for _ in 0..2 {
            launch_volley(&mut caster, &mut shots, &mut casts, &mut next_id, warning);
        }
        assert_eq!(shots.len(), 3);
        assert_eq!(casts.len(), 1);
        assert!(shots.iter().all(|shot| !shot.player && shot.vx > 0.));
        assert!(shots[0].vy < 0. && shots[1].vy == 0. && shots[2].vy > 0.);
    }

    #[test]
    fn guardian_sweep_leaves_the_rear_safe_and_ring_leaves_the_core_safe() {
        let layout = ArenaLayout::scenario(crate::game::ScenarioId::Ruins);
        let guardian = Encounter::RuinGuardian.spawn(1, 4420., 1340.);
        let target = Actor::new(2, Role::Monk, 4500., 1340., 200);
        let area = |motion: Motion| {
            plan(
                &guardian,
                &target,
                motion,
                Direction::East,
                motion.warning().unwrap(),
                &layout,
            )
            .unwrap()
        };
        let sweep = area(Motion::EnemySweep);
        assert!(sweep.contains(guardian.x + 42., guardian.y + 64.));
        assert!(!sweep.contains(guardian.x - 42., guardian.y));
        assert!(!sweep.contains(guardian.x + 110., guardian.y));
        let ring = area(Motion::EnemyRing);
        assert!(ring.contains(guardian.x, guardian.y - 65.));
        assert!(!ring.contains(guardian.x + 40., guardian.y));
        assert!(!ring.contains(guardian.x, guardian.y + 96.));
    }

    #[test]
    fn guardian_faults_strike_three_separate_lanes_in_order() {
        let layout = ArenaLayout::scenario(crate::game::ScenarioId::Ruins);
        let mut guardian = Encounter::RuinGuardian.spawn(1, 4420., 1340.);
        let mut victims = BTreeMap::from([
            (2, Actor::new(2, Role::Monk, 4490., 1340., 200)),
            (3, Actor::new(3, Role::Monk, 4490., 1292., 200)),
            (4, Actor::new(4, Role::Monk, 4490., 1388., 200)),
            (5, Actor::new(5, Role::Monk, 4490., 1365., 200)),
        ]);
        let motion = Motion::EnemyFaults;
        let warning = motion.warning().unwrap();
        let area = plan(
            &guardian,
            &victims[&2],
            motion,
            Direction::East,
            warning,
            &layout,
        )
        .unwrap();
        guardian.start(motion, Direction::East);
        guardian.threat = Some(Threat {
            area,
            active_area: None,
            target: None,
            traveled: 0.,
        });
        let mut rng = StdRng::seed_from_u64(0);
        for pose in 3..=6 {
            guardian.pose = pose;
            strike(
                &mut guardian,
                &mut victims,
                warning,
                pose as u64 * 10,
                &mut rng,
                &layout,
            );
            for id in 2..=5 {
                assert_eq!(victims[&id].hp < 200, id < 5 && pose >= id as usize + 2);
            }
        }
        assert_eq!(guardian.contacts, BTreeSet::from([2, 3, 4]));
    }

    #[test]
    fn guardian_takes_damage_during_cast_and_opens_wounded_phase_with_ring() {
        let layout = ArenaLayout::scenario(crate::game::ScenarioId::Ruins);
        let mut guardian = Encounter::RuinGuardian.spawn(1, 4420., 1340.);
        let target = Actor::new(2, Role::Monk, 4450., 1340., 200);
        guardian.rest = 0.;
        assert!(guardian.try_encounter_attack(&target, Direction::East, &layout));
        assert_eq!(guardian.motion, Motion::EnemySweep);
        assert!(guardian.damage(79, Impact::Normal(Direction::West), 1));
        assert_eq!(guardian.hp, 71);
        assert_eq!(guardian.motion, Motion::EnemySweep);
        guardian.start(Motion::Idle, Direction::East);
        guardian.rest = 0.;
        assert!(guardian.try_encounter_attack(&target, Direction::East, &layout));
        assert_eq!(guardian.motion, Motion::EnemyRing);
    }

    #[test]
    fn guardian_seal_tracks_one_target_and_requires_a_roll_at_impact() {
        let layout = ArenaLayout::scenario(crate::game::ScenarioId::Ruins);
        let warning = Motion::EnemySeal.warning().unwrap();
        for motion in [
            Motion::Idle,
            Motion::Jump,
            Motion::Ultimate,
            Motion::ThunderSlam,
            Motion::Roll,
        ] {
            let mut guardian = Encounter::RuinGuardian.spawn(1, 4420., 1340.);
            guardian.hp = guardian.max_hp / 2;
            guardian.rest = 0.;
            guardian.pattern = 1;
            let target = Actor::new_player(2, Role::Monk, 4455., 1340.);
            let bystander = Actor::new_player(3, Role::Monk, 4455., 1340.);
            assert!(guardian.try_encounter_attack(&target, Direction::East, &layout));
            assert_eq!(guardian.motion, Motion::EnemySeal);
            assert_eq!(guardian.threat.unwrap().target, Some(target.id));
            let max_hp = target.hp;
            let mut victims = BTreeMap::from([(2, target), (3, bystander)]);
            let target = victims.get_mut(&2).unwrap();
            target.x = 4050.;
            target.surge.as_mut().unwrap().until = 100;
            let mut rng = StdRng::seed_from_u64(0);
            guardian.pose = 3;
            if motion == Motion::Roll {
                target.accept_action(Action::Roll, Some(Direction::West), 19);
            } else {
                target.start(motion, Direction::West);
                if motion == Motion::Jump {
                    target.jump_ms = Some(30.);
                    target.elevation = 16.;
                }
            }
            assert_eq!(target.motion, motion);
            strike(&mut guardian, &mut victims, warning, 19, &mut rng, &layout);
            assert_eq!(victims[&2].hp, max_hp);
            guardian.pose = 4;
            strike(&mut guardian, &mut victims, warning, 20, &mut rng, &layout);
            assert_eq!(
                victims[&2].hp == max_hp,
                motion == Motion::Roll,
                "{motion:?}"
            );
            assert_eq!(victims[&3].hp, max_hp);
            let after = victims[&2].hp;
            victims
                .get_mut(&2)
                .unwrap()
                .start(Motion::Idle, Direction::West);
            strike(&mut guardian, &mut victims, warning, 21, &mut rng, &layout);
            assert_eq!(victims[&2].hp, after);
        }
    }
}
