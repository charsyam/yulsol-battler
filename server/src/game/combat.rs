use super::*;

#[derive(Serialize)]
pub(super) struct SpellBurst {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub until: u64,
}

// Filled sectors deliberately do not sample transparent pixels in the FX sheet.
#[derive(Clone, Copy)]
pub(super) struct StrikeShape {
    x: f32,
    y: f32,
    radius: f32,
    facing: f32,
    half_angle: f32,
}

impl StrikeShape {
    pub fn new(actor: &Actor) -> Option<Self> {
        if actor.stats.is_none() || actor.motion.air_strike() {
            return None;
        }
        let basic = matches!(
            actor.motion,
            Motion::Attack | Motion::AttackVertical | Motion::AttackLift
        );
        let (radius, degrees) = match (actor.role, actor.motion) {
            (Role::Monk, Motion::Ultimate) => (44., 40.),
            (Role::Monk, Motion::AttackLift) => (56., 45.),
            (Role::Monk, _) if basic => (42., 45.),
            (Role::Saint, _) if basic => (50., 45.),
            (Role::Assassin, Motion::Ultimate) => (45., 32.),
            (Role::Guardian, Motion::Ultimate) => (52., 50.),
            (Role::Assassin, _) if basic => (32., 32.),
            (Role::Guardian, _) if basic => (42., 45.),
            _ => return None,
        };
        let (dx, dy) = actor.direction.vector();
        Some(Self {
            x: actor.x.round(),
            y: actor.y.round() - actor.elevation.round() - 15.,
            radius: radius
                * actor.attack_scale()
                * PLAYER_ATTACK_RANGE_SCALE
                * if basic { PLAYER_BASIC_REACH_SCALE } else { 1. },
            facing: dy.atan2(dx),
            half_angle: if actor.cast_spread {
                (degrees + 45_f32).min(180.)
            } else {
                degrees
            }
            .to_radians(),
        })
    }

    pub fn hits(self, hurt: Rect) -> bool {
        let bounds = Rect {
            x: self.x - self.radius,
            y: self.y - self.radius,
            width: self.radius * 2.,
            height: self.radius * 2.,
        };
        each_contact(bounds, hurt, |x, y| {
            let (dx, dy) = (x - self.x, y - self.y);
            let delta = (dy.atan2(dx) - self.facing)
                .sin()
                .atan2((dy.atan2(dx) - self.facing).cos());
            dx * dx + dy * dy <= self.radius * self.radius && delta.abs() <= self.half_angle
        })
    }
}

pub(super) fn circle_hits(x: f32, y: f32, radius: f32, hurt: Rect) -> bool {
    let dx = x - x.clamp(hurt.x, hurt.x + hurt.width);
    let dy = y - y.clamp(hurt.y, hurt.y + hurt.height);
    dx * dx + dy * dy <= radius * radius
}

pub(super) fn projectile_aim(actor: &Actor, victims: &BTreeMap<u32, Actor>) -> (f32, f32, f32) {
    let (dx, dy) = actor.direction.vector();
    if actor.stats.is_none() || actor.motion.air_strike() {
        return (dx, dy, 0.);
    }
    let candidate = victims
        .values()
        .filter_map(|victim| {
            if victim.hp == 0 || victim.id == actor.id {
                return None;
            }
            let (x, y) = (victim.x - actor.x, victim.y - actor.y);
            let distance = x.hypot(y);
            if !(12. ..=180.).contains(&distance) {
                return None;
            }
            let correction = (dx * y - dy * x).atan2(dx * x + dy * y);
            (correction.abs() <= 15_f32.to_radians()).then_some((
                distance,
                x / distance,
                y / distance,
                correction,
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    candidate.map_or((dx, dy, 0.), |(_, x, y, angle)| (x, y, angle))
}

pub(super) struct DirectedStrike {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    length: f32,
    half_width: f32,
}

impl DirectedStrike {
    pub fn new(actor: &Actor, scale: f32) -> Self {
        let (dx, dy) = actor.direction.vector();
        Self {
            x: actor.x,
            y: actor.y,
            dx,
            dy,
            length: if actor.role == Role::Archer {
                300.
            } else {
                360.
            } * scale,
            half_width: if actor.role == Role::Archer { 8. } else { 12. } * scale,
        }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        let (x, y) = (x - self.x, y - self.y);
        let forward = x * self.dx + y * self.dy;
        forward >= 0.
            && forward <= self.length
            && (x * self.dy - y * self.dx).abs() <= self.half_width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directed_spells_keep_forward_length_and_width_in_all_eight_directions() {
        for role in [Role::Mage, Role::Archer] {
            let mut actor = Actor::new_player(1, role, 200., 160.);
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
                actor.direction = direction;
                let beam = DirectedStrike::new(&actor, PLAYER_ATTACK_RANGE_SCALE);
                let (dx, dy) = direction.vector();
                let length = if role == Role::Mage { 306. } else { 255. };
                let width = if role == Role::Mage { 10.2 } else { 6.8 };
                assert!(beam.contains(200. + dx * (length - 1.), 160. + dy * (length - 1.)));
                assert!(!beam.contains(200. + dx * (length + 2.), 160. + dy * (length + 2.)));
                assert!(!beam.contains(200. - dx * 5., 160. - dy * 5.));
                assert!(beam.contains(
                    200. + dx * 60. - dy * (width - 1.),
                    160. + dy * 60. + dx * (width - 1.)
                ));
                assert!(!beam.contains(
                    200. + dx * 60. - dy * (width + 2.),
                    160. + dy * 60. + dx * (width + 2.)
                ));
            }
        }
    }

    #[test]
    fn aim_assist_only_adjusts_forward_ground_shots_within_fifteen_degrees() {
        let mut mage = Actor::new_player(1, Role::Mage, 200., 211.);
        mage.direction = Direction::East;
        mage.motion = Motion::Attack;
        for (angle, corrected) in [(10_f32, true), (20., false), (170., false)] {
            let angle = angle.to_radians();
            let victim = Actor::new(
                2,
                Role::Swordsman,
                200. + angle.cos() * 80.,
                211. + angle.sin() * 80.,
                100,
            );
            let victims = BTreeMap::from([(2, victim)]);
            let (dx, dy, correction) = projectile_aim(&mage, &victims);
            assert_eq!(correction != 0., corrected);
            assert!((dx.hypot(dy) - 1.).abs() < 0.0001);
            assert!(correction.abs() <= 15_f32.to_radians());
            mage.motion = Motion::AirAttack;
            assert_eq!(projectile_aim(&mage, &victims), (1., 0., 0.));
            mage.motion = Motion::Attack;
        }
    }

    #[test]
    fn filled_sectors_keep_range_boundaries_and_expand_only_for_player_growth() {
        let mut actor = Actor::new_player(1, Role::Monk, 200., 211.);
        actor.direction = Direction::East;
        actor.motion = Motion::Attack;
        let shape = StrikeShape::new(&actor).unwrap();
        let point = |x, y| Rect {
            x,
            y,
            width: 1.,
            height: 1.,
        };
        assert!(shape.hits(point(249., 196.)));
        assert!(!shape.hits(point(253., 196.)));
        assert!(shape.hits(point(230., 216.)));
        assert!(!shape.hits(point(220., 226.)));
        assert!(!shape.hits(point(180., 196.)));
        assert!(!shape.hits(point(200., 225.)));
        actor.cast_spread = true;
        assert!(StrikeShape::new(&actor).unwrap().hits(point(200., 225.)));
        actor.stats = None;
        assert!(StrikeShape::new(&actor).is_none());
    }
}
