use super::{Actor, ArenaLayout, Direction, Role};

/// Local tactics use clear ground paths; blocked approaches retain the shared
/// navigation field. Attacks take priority, so ranged enemies cannot kite forever.
pub(super) fn heading(
    enemy: &Actor,
    target: &Actor,
    layout: &ArenaLayout,
    range: f32,
    tick: u64,
) -> Option<Direction> {
    let dx = enemy.x - target.x;
    let dy = enemy.y - target.y;
    let distance = dx.hypot(dy);
    let ranged = matches!(enemy.role, Role::Mage | Role::Archer);
    let destination = if ranged && distance < range && enemy.rest > 0. {
        // Back away only during recovery, then strafe instead of standing still.
        let (ux, uy) = if distance > 0.1 {
            (dx / distance, dy / distance)
        } else {
            Direction::ALL[enemy.id as usize % 8].vector()
        };
        if distance < 42. {
            (enemy.x + ux * 18., enemy.y + uy * 18.)
        } else {
            let side = if (tick / 90 + u64::from(enemy.id)).is_multiple_of(2) {
                1.
            } else {
                -1.
            };
            (enemy.x - uy * side * 18., enemy.y + ux * side * 18.)
        }
    } else if !ranged && distance > range.max(58.) && distance < 150. {
        // Stable approach slots spread attackers around the player. Once close,
        // commit to the player instead of circling an unreachable attack point.
        let angle = (enemy.id % 8) as f32 * std::f32::consts::FRAC_PI_4;
        (target.x + angle.cos() * 52., target.y + angle.sin() * 52.)
    } else {
        return None;
    };
    let from = (enemy.x, enemy.y);
    if !layout.clear_path(from, destination) {
        return None;
    }
    let direction = Direction::toward(destination.0 - enemy.x, destination.1 - enemy.y);
    let (vx, vy) = direction.vector();
    layout
        .clear_path(from, (enemy.x + vx * 6., enemy.y + vy * 6.))
        .then_some(direction)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> ArenaLayout {
        let mut layout = ArenaLayout::training();
        layout.obstacles.clear();
        layout
    }

    #[test]
    fn melee_flanks_from_distinct_slots_then_commits_at_close_range() {
        let target = Actor::new(100, Role::Swordsman, 240., 160., 200);
        let mut enemy = Actor::new(2, Role::Monk, 140., 160., 14);
        let first = heading(&enemy, &target, &layout(), 19., 1).unwrap();
        enemy.id = 6;
        let second = heading(&enemy, &target, &layout(), 19., 1).unwrap();
        assert_ne!(first, second);
        assert!(first.vector().0 > 0. && second.vector().0 > 0.);
        enemy.x = 190.;
        assert!(heading(&enemy, &target, &layout(), 19., 1).is_none());
    }

    #[test]
    fn ranged_retreats_only_during_recovery_and_strafes_at_safe_distance() {
        let target = Actor::new(100, Role::Swordsman, 240., 160., 200);
        let mut enemy = Actor::new(2, Role::Mage, 210., 160., 14);
        enemy.rest = 500.;
        let retreat = heading(&enemy, &target, &layout(), 66., 1).unwrap();
        assert!(retreat.vector().0 < 0.);
        enemy.x = 185.;
        let strafe = heading(&enemy, &target, &layout(), 66., 1).unwrap();
        assert_eq!(strafe.vector().0, 0.);
        assert_ne!(strafe.vector().1, 0.);
        enemy.rest = 0.;
        assert!(heading(&enemy, &target, &layout(), 66., 1).is_none());
        enemy.rest = 500.;
        enemy.x = 150.;
        assert!(heading(&enemy, &target, &layout(), 66., 1).is_none());
    }

    #[test]
    fn retreat_does_not_walk_through_walls_or_leave_the_arena() {
        let target = Actor::new(100, Role::Swordsman, 55., 160., 200);
        let mut enemy = Actor::new(2, Role::Mage, 28., 160., 14);
        enemy.rest = 500.;
        assert!(heading(&enemy, &target, &layout(), 66., 1).is_none());

        let blocked = ArenaLayout::training();
        // Check all legal close-range positions against the actual prop layout.
        for x in (30..450).step_by(10) {
            for y in (60..260).step_by(10) {
                enemy.x = x as f32;
                enemy.y = y as f32;
                if let Some(direction) = heading(&enemy, &target, &blocked, 66., 1) {
                    let (dx, dy) = direction.vector();
                    assert!(
                        blocked
                            .clear_path((enemy.x, enemy.y), (enemy.x + dx * 6., enemy.y + dy * 6.))
                    );
                }
            }
        }
    }
}
