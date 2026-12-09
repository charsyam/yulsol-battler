use super::{Actor, ArenaLayout, Direction, Impact, Motion, Rect, ScenarioId, World};
use serde::Serialize;

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub(super) enum HazardKind {
    Damage,
    Slow,
}

#[derive(Clone, Serialize)]
pub(super) struct Hazard {
    #[serde(flatten)]
    pub rect: Rect,
    pub kind: HazardKind,
}

impl Hazard {
    pub fn contains(&self, actor: &Actor) -> bool {
        actor.elevation <= 2.
            && actor.x >= self.rect.x
            && actor.x < self.rect.x + self.rect.width
            && actor.y >= self.rect.y
            && actor.y < self.rect.y + self.rect.height
    }
}

pub(super) fn for_scenario(id: ScenarioId) -> Vec<Hazard> {
    id.stages()
        .iter()
        .flat_map(|stage| {
            let (x, y) = stage.center;
            [
                Hazard {
                    rect: Rect {
                        x: x + 45.,
                        y: y - 75.,
                        width: 90.,
                        height: 60.,
                    },
                    kind: HazardKind::Damage,
                },
                Hazard {
                    rect: Rect {
                        x: x - 90.,
                        y: y + 50.,
                        width: 100.,
                        height: 70.,
                    },
                    kind: HazardKind::Slow,
                },
            ]
        })
        .collect()
}

impl ArenaLayout {
    pub(super) fn ground_hazard(&self, actor: &Actor) -> Option<HazardKind> {
        self.hazards
            .iter()
            .find(|zone| zone.contains(actor))
            .map(|zone| zone.kind)
    }
    pub(super) fn terrain_speed(&self, actor: &Actor) -> f32 {
        if self
            .hazards
            .iter()
            .any(|z| z.kind == HazardKind::Slow && z.contains(actor))
        {
            0.65
        } else {
            1.
        }
    }
}

impl World {
    pub(super) fn advance_ground_hazards(&mut self) {
        for actor in self.players.values_mut().chain(self.enemies.values_mut()) {
            actor.terrain_effect = self
                .arena
                .layout
                .ground_hazard(actor)
                .filter(|_| actor.hp > 0);
            if actor.terrain_effect != Some(HazardKind::Damage)
                || !actor.can_take_damage(Impact::Normal(Direction::South), u64::MAX)
            {
                actor.hazard_ticks = 0;
                continue;
            }
            actor.hazard_ticks += 1;
            if actor.hazard_ticks < 30 {
                continue;
            }
            actor.hazard_ticks = 0;
            actor.hp = actor.hp.saturating_sub(2);
            actor.flash = 165.;
            if actor.hp == 0 {
                actor.start(Motion::Down, actor.direction);
                actor.defeated_at = self.tick;
                actor.jump_ms = None;
                actor.lift_ms = None;
                actor.elevation = 0.;
                actor.input = None;
                actor.stealth_ms = 0;
                if actor.stats.is_none() {
                    self.defeats += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Role, RoomMode};

    fn exposed() -> (World, u32) {
        let mut world = World::for_mode(RoomMode::Scenario);
        let id = world.join("지형 검증");
        let zone = world
            .arena
            .layout
            .hazards
            .iter()
            .find(|z| z.kind == HazardKind::Damage)
            .unwrap();
        let actor = world.players.get_mut(&id).unwrap();
        actor.x = zone.rect.x + 20.;
        actor.y = zone.rect.y + 20.;
        (world, id)
    }

    #[test]
    fn all_scenarios_have_visible_walkable_zones_away_from_spawns_and_seals() {
        for id in [
            ScenarioId::Ruins,
            ScenarioId::Marsh,
            ScenarioId::Glacier,
            ScenarioId::Eclipse,
            ScenarioId::Fortress,
        ] {
            let layout = ArenaLayout::scenario(id);
            assert_eq!(layout.hazards.len(), id.stages().len() * 2);
            for stage in id.stages() {
                let spawn = Actor::new(1, Role::Mage, stage.checkpoint.0, stage.checkpoint.1, 200);
                assert!(layout.ground_hazard(&spawn).is_none());
            }
            for zone in &layout.hazards {
                for (x, y) in [
                    (zone.rect.x + 8., zone.rect.y + 8.),
                    (
                        zone.rect.x + zone.rect.width - 8.,
                        zone.rect.y + zone.rect.height - 8.,
                    ),
                ] {
                    assert!(layout.walkable(x, y), "unwalkable hazard at {x},{y}");
                }
            }
            let serialized = serde_json::to_value(&layout).unwrap();
            assert!(serialized["hazards"].is_array());
        }
        assert!(ArenaLayout::training().hazards.is_empty());
        let layout = ArenaLayout::scenario(ScenarioId::Fortress);
        for (x, y) in [(2255., 885.), (2385., 1035.)] {
            assert!(
                layout
                    .ground_hazard(&Actor::new(1, Role::Monk, x, y, 200))
                    .is_none()
            );
        }
    }

    #[test]
    fn damage_requires_a_full_second_resets_on_exit_and_does_not_stagger() {
        let (mut world, id) = exposed();
        for _ in 0..29 {
            world.advance_ground_hazards();
        }
        assert_eq!(world.players[&id].hp, 200);
        world.advance_ground_hazards();
        assert_eq!(world.players[&id].hp, 198);
        assert_eq!(world.players[&id].motion, Motion::Idle);
        assert_eq!(world.players[&id].dodge_until, 0);
        let x = world.players[&id].x;
        world.players.get_mut(&id).unwrap().x = 114.;
        world.advance_ground_hazards();
        world.players.get_mut(&id).unwrap().x = x;
        for _ in 0..29 {
            world.advance_ground_hazards();
        }
        assert_eq!(world.players[&id].hp, 198);
        world.players.get_mut(&id).unwrap().elevation = 10.;
        world.advance_ground_hazards();
        assert_eq!(world.players[&id].hazard_ticks, 0);
        assert!(world.players[&id].terrain_effect.is_none());
    }

    #[test]
    fn skill_invulnerability_protects_against_hazards_but_hit_recovery_does_not() {
        let (mut world, id) = exposed();
        world.players.get_mut(&id).unwrap().dodge_until = 100;
        for _ in 0..30 {
            world.advance_ground_hazards();
        }
        assert_eq!(world.players[&id].hp, 198);
        world.players.get_mut(&id).unwrap().protection_ms = 2000;
        for _ in 0..30 {
            world.advance_ground_hazards();
        }
        assert_eq!(world.players[&id].hp, 198);
        let actor = world.players.get_mut(&id).unwrap();
        actor.protection_ms = 0;
        actor.immune = true;
        for _ in 0..30 {
            world.advance_ground_hazards();
        }
        assert_eq!(world.players[&id].hp, 198);
    }

    #[test]
    fn hazard_deaths_are_counted_once_and_companions_take_the_same_damage() {
        let (mut world, id) = exposed();
        world.recruit_companion(id, true);
        let (x, y) = (world.players[&id].x, world.players[&id].y);
        world.players.get_mut(&id).unwrap().hp = 1;
        let npc = world.players.values_mut().find(|a| a.npc).unwrap();
        npc.x = x;
        npc.y = y;
        let npc_id = npc.id;
        world
            .enemies
            .insert(900, Actor::new(900, Role::Monk, x, y, 1));
        world.tick = 30;
        for _ in 0..30 {
            world.advance_ground_hazards();
        }
        assert_eq!(world.players[&id].hp, 0);
        assert_eq!(world.players[&id].motion, Motion::Down);
        assert_eq!(world.players[&npc_id].hp, 198);
        assert_eq!(world.enemies[&900].defeated_at, 30);
        assert_eq!(world.defeats, 1);
        world.advance_ground_hazards();
        assert_eq!(world.defeats, 1);
    }
}
