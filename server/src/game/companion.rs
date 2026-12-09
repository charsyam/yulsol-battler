use super::{Action, Actor, Direction, Motion, Role, RoomMode, World, scenario::Phase};
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Rescue {
    pub id: u32,
    pub progress: u16,
}

impl World {
    pub(super) fn dismiss_companion(&mut self) {
        let ids: Vec<_> = self
            .players
            .values()
            .filter(|a| a.npc)
            .map(|a| a.id)
            .collect();
        for id in ids {
            self.players.remove(&id);
            self.arena.leave(id);
            self.remove_growth_source(id);
            self.projectile_casts.retain(|_, cast| cast.owner != id);
        }
        self.shots
            .retain(|shot| self.projectile_casts.contains_key(&shot.cast));
        self.companion_rescue = None;
    }

    pub(super) fn recruit_companion(&mut self, owner: u32, summon: bool) {
        if self.mode != RoomMode::Scenario || self.count() != 1 {
            return;
        }
        let Some(human) = self.players.get(&owner).filter(|a| !a.npc && a.hp > 0) else {
            return;
        };
        if self
            .scenario
            .as_ref()
            .is_some_and(|s| matches!(s.phase, Phase::Retry | Phase::Complete))
        {
            return;
        }
        if !summon {
            if self.players.values().any(|a| a.npc) {
                self.dismiss_companion();
                self.companion_ready_at = self.room_tick + 300;
            }
            return;
        }
        if self.room_tick < self.companion_ready_at
            || self.players.values().any(|a| a.npc && a.hp > 0)
        {
            return;
        }
        let mut position = None;
        for radius in [28., 48., 72., 96.] {
            for (dx, dy) in [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)] {
                let (x, y) = (human.x + dx * radius, human.y + dy * radius);
                if self.arena.layout.walkable(x, y)
                    && self.arena.layout.clear_attack_path(
                        (human.x, human.y),
                        (x, y),
                        16. + human.ground_elevation,
                    )
                {
                    position = Some((x, y));
                    break;
                }
            }
            if position.is_some() {
                break;
            }
        }
        let Some((x, y)) = position else {
            return;
        };
        self.dismiss_companion();
        let id = self.id();
        let mut actor = Actor::with_roll(
            id,
            Role::Guardian,
            x,
            y,
            Default::default(),
            Default::default(),
        );
        actor.npc = true;
        actor.name = Some("지원기사 NPC".to_owned());
        actor.combat_chances = self.settings.combat;
        actor.dodge_until = self.tick + 60;
        self.players.insert(id, actor);
    }

    pub(super) fn prepare_companion(&mut self) {
        let Some(id) = self.players.values().find(|a| a.npc).map(|a| a.id) else {
            return;
        };
        let mut npc = self.players.remove(&id).expect("companion exists");
        npc.input = None;
        npc.input_until = self.tick + 2;
        if npc.hp == 0 {
            self.players.insert(id, npc);
            return;
        }
        let Some(human) = self.players.values().find(|a| !a.npc) else {
            return;
        };
        let human_distance = (human.x - npc.x).hypot(human.y - npc.y);
        let phase = self
            .scenario
            .as_ref()
            .map(|s| s.phase)
            .unwrap_or(Phase::Complete);
        let objective = self.scenario.as_ref().and_then(|s| {
            s.mission.as_ref().and_then(|m| {
                (s.phase == Phase::Fight)
                    .then(|| m.companion_destination(s.stage, (human.x, human.y)))
                    .flatten()
            })
        });
        // Protect a rescue or a nearby objective; do not chase monsters across the map.
        let anchor = if human.hp == 0 {
            (human.x, human.y)
        } else {
            objective.unwrap_or((human.x, human.y))
        };
        let target = self
            .enemies
            .values()
            .filter(|e| {
                e.hp > 0
                    && e.stealth_ms == 0
                    && (e.x - npc.x).hypot(e.y - npc.y) <= 220.
                    && (e.x - anchor.0).hypot(e.y - anchor.1) <= 230.
            })
            .min_by(|a, b| {
                (a.x - npc.x)
                    .hypot(a.y - npc.y)
                    .total_cmp(&(b.x - npc.x).hypot(b.y - npc.y))
            });
        let can_fight = phase == Phase::Fight && (human_distance < 360. || human.hp == 0);
        if can_fight && let Some(target) = target {
            let dx = target.x - npc.x;
            let dy = target.y - npc.y;
            let distance = dx.hypot(dy);
            let direction = Direction::toward(dx, dy);
            let visible = self.arena.layout.clear_attack_path(
                (npc.x, npc.y),
                (target.x, target.y),
                16. + npc.ground_elevation,
            );
            if npc
                .combo
                .is_some_and(|combo| combo.follow_at.is_some() && !combo.requested)
            {
                npc.accept_action(Action::Attack, Some(direction), self.tick);
            } else if npc.motion.looping() {
                let can_super = npc
                    .stats
                    .as_ref()
                    .is_some_and(|s| s.can_spend(super::SKILL_MANA_COSTS.super_move));
                let can_ultimate = npc
                    .stats
                    .as_ref()
                    .is_some_and(|s| s.can_spend(super::SKILL_MANA_COSTS.ultimate));
                if can_super && npc.hp < npc.max_hp / 2 && npc.super_ms == 0 {
                    npc.accept_action(Action::Super, Some(direction), self.tick);
                } else if visible
                    && (40. ..=115.).contains(&distance)
                    && npc.ultimate_ms == 0
                    && can_ultimate
                {
                    npc.accept_action(Action::Ultimate, Some(direction), self.tick);
                } else if visible && distance <= 36. + target.ground_elevation.min(14.) {
                    npc.accept_action(Action::Attack, Some(direction), self.tick);
                }
            }
            if distance > 30. || !visible {
                npc.input = Some(self.arena.heading(&npc, target, direction));
            }
        } else {
            let goal = if human.hp == 0 {
                (human.x, human.y)
            } else if phase == Phase::Fight && human_distance < 360. {
                objective.unwrap_or((human.x, human.y))
            } else {
                (human.x, human.y)
            };
            let stopping = if human.hp == 0 {
                36.
            } else if objective.is_some() && phase == Phase::Fight && human_distance < 360. {
                20.
            } else {
                55.
            };
            if (npc.x - goal.0).hypot(npc.y - goal.1) > stopping
                && let Some([x, y]) = self.arena.guide_toward((npc.x, npc.y), goal)
            {
                npc.input = Some(Direction::toward(x - npc.x, y - npc.y));
            }
        }
        self.players.insert(id, npc);
    }

    pub(super) fn advance_companion_rescue(&mut self) {
        if self.mode != RoomMode::Scenario {
            return;
        }
        let Some(npc) = self.players.values().find(|a| a.npc && a.hp > 0) else {
            self.companion_rescue = None;
            return;
        };
        let target = self.players.values().find(|a| !a.npc && a.hp == 0);
        let Some(target) = target else {
            self.companion_rescue = None;
            return;
        };
        let helping = npc.motion == Motion::Idle
            && npc.input.is_none()
            && self.tick >= npc.dodge_until
            && npc.elevation - npc.ground_elevation < 1.
            && (npc.x - target.x).hypot(npc.y - target.y) <= 38.
            && self
                .arena
                .layout
                .clear_attack_path((npc.x, npc.y), (target.x, target.y), 16.);
        let id = target.id;
        if !helping {
            self.companion_rescue = None;
            return;
        }
        let rescue = self
            .companion_rescue
            .get_or_insert(Rescue { id, progress: 0 });
        if rescue.id != id {
            rescue.id = id;
            rescue.progress = 0;
        }
        rescue.progress += 1;
        if rescue.progress >= 90 {
            let actor = self.players.get_mut(&id).unwrap();
            super::fortress::restore(actor, (actor.x, actor.y), 40, self.tick);
            self.companion_rescue = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Encounter, ScenarioId};

    fn solo() -> (World, u32) {
        let mut world = World::for_room(RoomMode::Scenario, ScenarioId::Fortress);
        let id = world.join("혼자 원정");
        (world, id)
    }

    #[test]
    fn companion_is_optional_scenario_only_and_never_counts_as_a_connection() {
        for mode in [RoomMode::Survival, RoomMode::Pvp, RoomMode::Scenario] {
            let mut world = World::for_mode(mode);
            let id = world.join("혼자");
            world.command(id, super::super::Command::Companion { summon: true });
            assert_eq!(world.count(), 1);
            assert_eq!(
                world.players.values().filter(|a| a.npc).count(),
                usize::from(mode == RoomMode::Scenario)
            );
            if mode == RoomMode::Scenario {
                let npc = world.players.values().find(|a| a.npc).unwrap();
                assert!(npc.account_id.is_none());
                assert_eq!(npc.role, Role::Guardian);
                let snapshot = serde_json::to_value(&world).unwrap();
                assert_eq!(snapshot["players"][npc.id.to_string()]["npc"], true);
                for _ in 0..5 {
                    world.recruit_companion(id, true);
                }
                assert_eq!(world.players.len(), 2);
            }
        }
    }

    #[test]
    fn another_human_replaces_the_npc_and_the_last_departure_removes_it() {
        let (mut world, id) = solo();
        world.recruit_companion(id, true);
        let second = world.join("동료");
        assert_eq!(world.count(), 2);
        assert!(world.players.values().all(|a| !a.npc));
        world.recruit_companion(id, true);
        assert_eq!(world.players.len(), 2);
        world.leave(second);
        world.recruit_companion(id, true);
        assert_eq!(world.players.len(), 2);
        world.leave(id);
        assert_eq!(world.count(), 0);
        assert!(world.players.is_empty());
    }

    #[test]
    fn dismissing_has_a_cooldown_and_dead_or_finished_players_cannot_recruit() {
        let (mut world, id) = solo();
        world.recruit_companion(id, true);
        world.recruit_companion(id, false);
        world.recruit_companion(id, true);
        assert_eq!(world.players.len(), 1);
        world.room_tick = 300;
        world.players.get_mut(&id).unwrap().hp = 0;
        world.recruit_companion(id, true);
        assert_eq!(world.players.len(), 1);
        world.players.get_mut(&id).unwrap().hp = 200;
        world.scenario.as_mut().unwrap().phase = Phase::Complete;
        world.recruit_companion(id, true);
        assert_eq!(world.players.len(), 1);
        world.scenario.as_mut().unwrap().phase = Phase::Explore;
        world.recruit_companion(id, true);
        assert_eq!(world.players.len(), 2);
    }

    #[test]
    fn a_companion_cannot_start_an_encounter_without_a_human() {
        let (mut world, id) = solo();
        world.recruit_companion(id, true);
        let npc = world.players.values_mut().find(|a| a.npc).unwrap();
        npc.x = 430.;
        npc.y = 960.;
        world.advance_scenario();
        assert!(world.enemies.is_empty());
        let human = world.players.get_mut(&id).unwrap();
        human.x = 430.;
        human.y = 960.;
        world.advance_scenario();
        assert!(!world.enemies.is_empty());
    }

    #[test]
    fn support_targets_enemies_and_still_uses_basics_when_low_on_mana() {
        let (mut world, id) = solo();
        world.recruit_companion(id, true);
        world.scenario.as_mut().unwrap().phase = Phase::Fight;
        let npc = world.players.values_mut().find(|a| a.npc).unwrap();
        npc.x = 430.;
        npc.y = 960.;
        npc.hp = 50;
        let npc_id = npc.id;
        let balance = npc.stats.as_ref().unwrap().mana().0;
        npc.spend_mana(balance);
        let human = world.players.get_mut(&id).unwrap();
        human.x = 430.;
        human.y = 960.;
        world
            .enemies
            .insert(900, Encounter::Briarling.spawn(900, 450., 960.));
        world.prepare_companion();
        assert_eq!(world.players[&npc_id].motion, Motion::Attack);
        assert_eq!(world.players[&id].motion, Motion::Idle);
    }

    #[test]
    fn support_chooses_the_other_seal_and_rescues_in_legacy_scenarios() {
        let (mut world, id) = solo();
        world.recruit_companion(id, true);
        {
            let scenario = world.scenario.as_mut().unwrap();
            scenario.stage = 1;
            scenario.phase = Phase::Fight;
            scenario.mission.as_mut().unwrap().start(1);
        }
        world.arena.open_gates(1);
        let human = world.players.get_mut(&id).unwrap();
        human.x = 2255.;
        human.y = 885.;
        let npc = world.players.values_mut().find(|a| a.npc).unwrap();
        npc.x = 2385.;
        npc.y = 1035.;
        let npc_id = npc.id;
        world.prepare_companion();
        assert!(world.players[&npc_id].input.is_none());
        for _ in 0..240 {
            world.advance_scenario();
        }
        assert_eq!(world.scenario.as_ref().unwrap().stage, 2);
        for scenario in [
            ScenarioId::Ruins,
            ScenarioId::Marsh,
            ScenarioId::Glacier,
            ScenarioId::Eclipse,
        ] {
            let mut world = World::for_room(RoomMode::Scenario, scenario);
            let id = world.join("구조");
            world.recruit_companion(id, true);
            let p = world.players.get_mut(&id).unwrap();
            p.hp = 0;
            let (x, y) = (p.x, p.y);
            let npc = world.players.values_mut().find(|a| a.npc).unwrap();
            npc.x = x + 35.;
            npc.y = y;
            npc.dodge_until = 0;
            world.prepare_companion();
            for _ in 0..89 {
                world.advance_companion_rescue();
            }
            assert_eq!(world.players[&id].hp, 0);
            world.advance_companion_rescue();
            assert_eq!(world.players[&id].hp, world.players[&id].max_hp * 40 / 100);
            assert_eq!(world.players[&id].respawns_used, 0);
            assert_eq!(world.count(), 1);
        }
    }
}
