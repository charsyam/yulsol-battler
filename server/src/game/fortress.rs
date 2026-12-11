use super::{
    Actor, AttackDamage, ContactResult, Direction, Encounter, Impact, Motion, ScenarioId, World,
    scenario::Phase,
};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Cart {
    pub x: f32,
    pub y: f32,
    pub hp: u16,
    #[serde(rename = "maxHp")]
    max_hp: u16,
    pulse_ms: u16,
    attack_serial: u32,
    #[serde(skip)]
    attack_cooldown: u16,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Seal {
    pub x: f32,
    pub y: f32,
    progress: u16,
    pulse_ms: u16,
}

#[derive(Serialize)]
pub(super) struct Rescue {
    id: u32,
    progress: u16,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Fortress {
    pub cart: Cart,
    seals: [Seal; 2],
    pub rescues: Vec<Rescue>,
    pub retry_at: Option<u64>,
    pub blessing_percent: u8,
    exposed_ticks: u16,
    status: &'static str,
    #[serde(skip)]
    elapsed: u32,
    #[serde(skip)]
    thrown: BTreeSet<u32>,
}

impl Default for Fortress {
    fn default() -> Self {
        Self {
            cart: Cart {
                x: 430.,
                y: 960.,
                hp: 400,
                max_hp: 400,
                pulse_ms: 0,
                attack_serial: 0,
                attack_cooldown: 0,
            },
            seals: [
                Seal {
                    x: 2255.,
                    y: 885.,
                    progress: 0,
                    pulse_ms: 0,
                },
                Seal {
                    x: 2385.,
                    y: 1035.,
                    progress: 0,
                    pulse_ms: 0,
                },
            ],
            rescues: Vec::new(),
            retry_at: None,
            blessing_percent: 0,
            exposed_ticks: 0,
            status: "공성추 곁으로 이동하세요",
            elapsed: 0,
            thrown: BTreeSet::new(),
        }
    }
}

pub(super) enum Progress {
    Waiting,
    Reinforce((f32, f32)),
    Passed,
    Failed,
}

fn near(actor: &Actor, x: f32, y: f32, range: f32) -> bool {
    (actor.x - x).hypot(actor.y - y) <= range
}

impl Fortress {
    pub fn start(&mut self, stage: u8) {
        self.elapsed = 0;
        self.retry_at = None;
        self.exposed_ticks = 0;
        self.thrown.clear();
        self.rescues.clear();
        self.status = match stage {
            0 => {
                self.cart.x = 430.;
                self.cart.hp = 400;
                self.cart.attack_cooldown = 0;
                self.cart.pulse_ms = 0;
                self.blessing_percent = 0;
                "공성추 곁에서 호위하세요 · 적이 붙으면 전진이 멈춥니다"
            }
            1 => {
                for s in &mut self.seals {
                    s.progress = 0;
                    s.pulse_ms = 0;
                }
                self.blessing_percent = 0;
                "봉인석 해제 시 파티 공격력 +5% · 원 안에 머무르세요"
            }
            _ => "부하를 지휘관에게 날려 맞히면 5초간 방어가 해제됩니다",
        };
    }

    pub fn companion_destination(&self, stage: u8, human: (f32, f32)) -> Option<(f32, f32)> {
        match stage {
            0 => Some((self.cart.x + 28., self.cart.y + 28.)),
            1 => self
                .seals
                .iter()
                .filter(|s| s.progress < 240)
                .max_by(|a, b| {
                    (a.x - human.0)
                        .hypot(a.y - human.1)
                        .total_cmp(&(b.x - human.0).hypot(b.y - human.1))
                })
                .map(|s| (s.x, s.y)),
            _ => None,
        }
    }

    pub fn destination(&self, stage: u8) -> Option<(f32, f32)> {
        match stage {
            0 => Some((self.cart.x, self.cart.y)),
            1 => self
                .seals
                .iter()
                .find(|s| s.progress < 240)
                .map(|s| (s.x, s.y)),
            _ => None,
        }
    }

    pub fn advance(&mut self, stage: u8, players: Vec<&Actor>, enemies: &[&Actor]) -> Progress {
        self.elapsed += 1;
        match stage {
            0 => {
                let threats = enemies
                    .iter()
                    .filter(|e| {
                        e.hp > 0
                            && e.motion != Motion::Knockback
                            && e.lift_ms.is_none()
                            && near(e, self.cart.x, self.cart.y, 65.)
                    })
                    .count();
                let escort = players.iter().any(|p| {
                    p.hp > 0
                        && near(p, self.cart.x, self.cart.y, 115.)
                        && p.elevation - p.ground_elevation < 15.
                });
                if threats > 0 {
                    self.status = "공성추가 공격받고 있습니다! 적을 처치하거나 밀어내세요";
                    if self.elapsed.is_multiple_of(30) {
                        self.cart.hp = self.cart.hp.saturating_sub((threats.min(6) * 8) as u16);
                    }
                } else if escort {
                    self.cart.x = (self.cart.x + 0.7).min(1360.);
                    self.status = "공성추 전진 중 · 곁에서 호위하세요";
                } else {
                    self.status = "공성추가 기다립니다 · 곁으로 돌아오세요";
                }
                if self.cart.hp == 0 {
                    return Progress::Failed;
                }
                if self.cart.x >= 1360. {
                    return Progress::Passed;
                }
                if self.elapsed.is_multiple_of(240) {
                    return Progress::Reinforce((self.cart.x + 120., self.cart.y));
                }
            }
            1 => {
                for seal in &mut self.seals {
                    let blocked = enemies.iter().any(|e| {
                        e.hp > 0
                            && e.motion != Motion::Knockback
                            && e.lift_ms.is_none()
                            && near(e, seal.x, seal.y, 65.)
                    });
                    if !blocked
                        && players.iter().any(|p| {
                            p.hp > 0
                                && p.motion == Motion::Idle
                                && p.elevation - p.ground_elevation < 1.
                                && near(p, seal.x, seal.y, 42.)
                        })
                    {
                        if seal.progress == 239 {
                            seal.pulse_ms = 1200;
                        }
                        seal.progress = (seal.progress + 1).min(240);
                    }
                }
                self.blessing_percent =
                    self.seals.iter().filter(|s| s.progress == 240).count() as u8 * 5;
                if self.seals.iter().all(|s| s.progress == 240) {
                    return Progress::Passed;
                }
                if self.elapsed.is_multiple_of(300) {
                    return Progress::Reinforce((2320., 960.));
                }
            }
            _ => {
                self.exposed_ticks = self.exposed_ticks.saturating_sub(1);
                if enemies
                    .iter()
                    .any(|e| e.encounter == Some(Encounter::RuinGuardian) && e.hp == 0)
                    || !enemies
                        .iter()
                        .any(|e| e.encounter == Some(Encounter::RuinGuardian))
                {
                    return Progress::Passed;
                }
                self.status = if self.exposed_ticks > 0 {
                    "지휘관 방어 해제! 함께 공격하세요"
                } else {
                    "부하를 지휘관에게 날려 맞히면 5초간 방어가 해제됩니다"
                };
                if self.elapsed.is_multiple_of(360) {
                    return Progress::Reinforce((4250., 960.));
                }
            }
        }
        Progress::Waiting
    }
}

impl World {
    pub(super) fn sync_fortress_blessing(&mut self) {
        let blessing = self
            .scenario
            .as_ref()
            .and_then(|s| s.mission.as_ref())
            .map_or(0, |m| m.blessing_percent);
        for actor in self.players.values_mut() {
            actor.blessing_percent = blessing;
        }
    }

    // Uses the room clock so a wipe can recover even while the combat clock is paused.
    pub(super) fn fortress_checkpoint_step(&mut self) -> bool {
        let Some(scenario) = self
            .scenario
            .as_mut()
            .filter(|s| s.id == ScenarioId::Fortress)
        else {
            return false;
        };
        if scenario.phase == Phase::Complete {
            return true;
        }
        if self.players.values().all(|p| p.hp == 0) {
            scenario.phase = Phase::Retry;
        }
        if scenario.phase != Phase::Retry {
            return false;
        }
        let mission = scenario.mission.as_mut().unwrap();
        let deadline = *mission.retry_at.get_or_insert(self.room_tick + 150);
        mission.status = "구간 실패 · 5초 후 현재 구간에서 재도전합니다";
        if self.room_tick < deadline {
            return true;
        }
        let checkpoint = scenario.checkpoint();
        scenario.phase = Phase::Explore;
        scenario.mission.as_mut().unwrap().start(scenario.stage);
        for (index, actor) in self.players.values_mut().enumerate() {
            restore(
                actor,
                (
                    checkpoint.0 + (index % 4) as f32 * 18.,
                    checkpoint.1 + (index / 4) as f32 * 18.,
                ),
                100,
                self.tick,
            );
            actor.respawns_used = 0;
            actor.respawns_remaining = Some(self.settings.timings.respawn_limit);
        }
        self.enemies.clear();
        self.shots.clear();
        self.projectile_casts.clear();
        self.spell_bursts.clear();
        self.companion_rescue = None;
        self.power_pickups = Default::default();
        self.pickup = None;
        self.sync_fortress_blessing();
        true
    }

    pub(super) fn advance_fortress_support(&mut self) {
        let Some(scenario) = self
            .scenario
            .as_mut()
            .filter(|s| s.id == ScenarioId::Fortress)
        else {
            return;
        };
        if matches!(scenario.phase, Phase::Complete | Phase::Retry) {
            return;
        }
        let mission = scenario.mission.as_mut().unwrap();
        for seal in &mut mission.seals {
            seal.pulse_ms = seal.pulse_ms.saturating_sub(33);
        }
        let dead: Vec<_> = self
            .players
            .values()
            .filter(|p| p.hp == 0)
            .map(|p| (p.id, p.x, p.y))
            .collect();
        mission
            .rescues
            .retain(|r| dead.iter().any(|(id, _, _)| *id == r.id));
        let mut revived = Vec::new();
        for (id, x, y) in dead {
            let helping = self.players.values().any(|p| {
                p.hp > 0
                    && p.motion == Motion::Idle
                    && p.input.is_none()
                    && p.elevation - p.ground_elevation < 1.
                    && self.tick >= p.dodge_until
                    && near(p, x, y, 38.)
                    && self.arena.layout.clear_attack_path((p.x, p.y), (x, y), 16.)
            });
            let index = mission
                .rescues
                .iter()
                .position(|r| r.id == id)
                .unwrap_or_else(|| {
                    mission.rescues.push(Rescue { id, progress: 0 });
                    mission.rescues.len() - 1
                });
            let rescue = &mut mission.rescues[index];
            rescue.progress = if helping {
                (rescue.progress + 1).min(90)
            } else {
                0
            };
            if rescue.progress == 90 {
                revived.push(id);
            }
        }
        for id in revived {
            let actor = self.players.get_mut(&id).unwrap();
            restore(actor, (actor.x, actor.y), 40, self.tick);
        }
        if scenario.stage == 0 && scenario.phase == Phase::Fight {
            mission.cart.pulse_ms = mission.cart.pulse_ms.saturating_sub(33);
            mission.cart.attack_cooldown = mission.cart.attack_cooldown.saturating_sub(1);
            let escorted = self.players.values().any(|p| {
                p.hp > 0
                    && near(p, mission.cart.x, mission.cart.y, 115.)
                    && p.elevation - p.ground_elevation < 15.
            });
            if escorted && mission.cart.attack_cooldown == 0 {
                let mut fired = false;
                for enemy in self.enemies.values_mut().filter(|e| e.hp > 0) {
                    let dx = enemy.x - mission.cart.x;
                    let dy = enemy.y - mission.cart.y;
                    if !(-15. ..=130.).contains(&dx)
                        || dy.abs() > 75.
                        || enemy.elevation - enemy.ground_elevation >= 15.
                        || !self.arena.layout.clear_attack_path(
                            (mission.cart.x, mission.cart.y),
                            (enemy.x, enemy.y),
                            16.,
                        )
                    {
                        continue;
                    }
                    let impact = Impact::Technique {
                        direction: Direction::East,
                        chain: None,
                        basic: false,
                        lift: false,
                        shove: Some(32.),
                    };
                    let result = enemy.receive_from(
                        AttackDamage::ram(),
                        impact,
                        None,
                        self.tick,
                        &mut self.combat_rng,
                    );
                    if !matches!(result, ContactResult::Blocked) {
                        fired = true;
                    }
                    if matches!(result, ContactResult::Hit { .. }) && enemy.hp == 0 {
                        self.defeats += 1;
                    }
                }
                if fired {
                    mission.cart.pulse_ms = 300;
                    mission.cart.attack_cooldown = 60;
                    mission.cart.attack_serial = mission.cart.attack_serial.wrapping_add(1);
                }
            }
        }
        if scenario.stage != 2 || scenario.phase != Phase::Fight {
            return;
        }
        let Some(boss) = self
            .enemies
            .values()
            .find(|e| e.hp > 0 && e.encounter == Some(Encounter::RuinGuardian))
        else {
            return;
        };
        let (boss_id, x, y) = (boss.id, boss.x, boss.y);
        let collisions: Vec<_> = self
            .enemies
            .values()
            .filter(|e| {
                e.id != boss_id
                    && e.hp > 0
                    && (e.motion == Motion::Knockback || e.lift_ms.is_some())
                    && e.team_opener.is_some()
                    && !mission.thrown.contains(&e.id)
                    && near(e, x, y, 80.)
                    && self.arena.layout.clear_attack_path((e.x, e.y), (x, y), 32.)
            })
            .map(|e| e.id)
            .collect();
        if !collisions.is_empty() {
            mission.thrown.extend(collisions);
            mission.exposed_ticks = 150;
            let boss = self.enemies.get_mut(&boss_id).unwrap();
            boss.guard_ms = 0;
            if !boss.immune {
                boss.apply_damage(
                    (boss.max_hp / 12).max(1),
                    Impact::Normal(Direction::East),
                    self.tick,
                );
            }
            if boss.hp == 0 {
                self.defeats += 1;
            }
        }
        if let Some(boss) = self.enemies.get_mut(&boss_id) {
            boss.guard_ms = if mission.exposed_ticks > 0 { 0 } else { 1000 };
        }
    }
}

pub(super) fn restore(actor: &mut Actor, position: (f32, f32), hp_percent: u16, tick: u64) {
    let stats = actor.stats.as_ref().expect("player stats");
    let mut fresh = Actor::with_roll(
        actor.id,
        actor.role,
        position.0,
        position.1,
        stats.roll,
        stats.overrides,
    );
    fresh.account_id = actor.account_id;
    fresh.npc = actor.npc;
    fresh.blessing_percent = actor.blessing_percent;
    fresh.name = actor.name.take();
    fresh.inventory = actor.inventory;
    fresh.ack = actor.ack;
    fresh.combo_serial = actor.combo_serial;
    fresh.hit_event = actor.hit_event;
    fresh.combat_chances = actor.combat_chances;
    fresh.respawns_used = actor.respawns_used;
    fresh.respawns_remaining = actor.respawns_remaining;
    fresh.last_chat = actor.last_chat;
    fresh.growth_cooldown_until = actor.growth_cooldown_until;
    fresh.surge = actor.surge.map(|mut s| {
        s.until = 0;
        s
    });
    if hp_percent < 100 {
        fresh.ground_elevation = actor.ground_elevation;
        fresh.elevation = actor.ground_elevation;
    }
    fresh.hp = ((u32::from(fresh.max_hp) * u32::from(hp_percent)) / 100).max(1) as u16;
    fresh.protection_ms = super::RESPAWN_PROTECTION_MS;
    fresh.dodge_until = tick + u64::from(super::RESPAWN_PROTECTION_MS) * 30 / 1000;
    *actor = fresh;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Role, RoomMode, scenario::FORTRESS_STAGES};

    fn room(stage: u8) -> (World, u32) {
        let mut world = World::for_room(RoomMode::Scenario, ScenarioId::Fortress);
        let id = world.join("원정대");
        world.arena.open_gates(stage);
        let scenario = world.scenario.as_mut().unwrap();
        scenario.stage = stage;
        scenario.phase = Phase::Explore;
        let center = FORTRESS_STAGES[stage as usize].center;
        let p = world.players.get_mut(&id).unwrap();
        p.x = center.0;
        p.y = center.1;
        world.advance_scenario();
        (world, id)
    }

    #[test]
    fn escort_requires_company_and_clear_space_and_can_fail() {
        let mut mission = Fortress::default();
        mission.start(0);
        let mut p = Actor::new_player(1, Role::Monk, 900., 960.);
        mission.advance(0, vec![&p], &[]);
        assert_eq!(mission.cart.x, 430.);
        p.x = 430.;
        mission.advance(0, vec![&p], &[]);
        assert!(mission.cart.x > 430.);
        let mut enemy = Encounter::Briarling.spawn(2, 450., 960.);
        let x = mission.cart.x;
        for _ in 0..30 {
            mission.advance(0, vec![&p], &[&enemy]);
        }
        assert_eq!(mission.cart.x, x);
        assert_eq!(mission.cart.hp, 392);
        enemy.motion = Motion::Knockback;
        mission.advance(0, vec![&p], &[&enemy]);
        assert!(mission.cart.x > x);
        enemy.motion = Motion::Idle;
        mission.cart.hp = 1;
        mission.elapsed = 29;
        assert!(matches!(
            mission.advance(0, vec![&p], &[&enemy]),
            Progress::Failed
        ));
    }

    #[test]
    fn seals_support_solo_sequential_and_cooperative_simultaneous_progress() {
        for cooperative in [false, true] {
            let mut mission = Fortress::default();
            mission.start(1);
            let mut p = Actor::new_player(1, Role::Summoner, 2255., 885.);
            let q = Actor::new_player(2, Role::Assassin, 2385., 1035.);
            let enemy = Encounter::Briarling.spawn(3, 2255., 885.);
            mission.advance(1, vec![&p], &[&enemy]);
            assert_eq!(mission.seals[0].progress, 0);
            for _ in 0..240 {
                mission.advance(1, if cooperative { vec![&p, &q] } else { vec![&p] }, &[]);
            }
            assert_eq!(mission.seals[0].progress, 240);
            if !cooperative {
                assert_eq!(mission.seals[1].progress, 0);
                p.x = q.x;
                p.y = q.y;
                for _ in 0..240 {
                    mission.advance(1, vec![&p], &[]);
                }
            }
            assert_eq!(mission.seals[1].progress, 240);
            assert!(matches!(
                mission.advance(1, vec![&p], &[]),
                Progress::Passed
            ));
        }
    }

    #[test]
    fn fortress_does_not_open_a_gate_just_because_monsters_are_dead() {
        let (mut world, id) = room(0);
        world.enemies.clear();
        world.advance_scenario();
        assert_eq!(world.scenario.as_ref().unwrap().stage, 0);
        for _ in 0..1400 {
            let x = world
                .scenario
                .as_ref()
                .unwrap()
                .mission
                .as_ref()
                .unwrap()
                .cart
                .x;
            world.players.get_mut(&id).unwrap().x = x;
            world.enemies.clear();
            world.advance_scenario();
            if world.scenario.as_ref().unwrap().stage == 1 {
                break;
            }
        }
        assert_eq!(world.scenario.as_ref().unwrap().stage, 1);
        assert!(world.arena.layout.clear_path((1476., 960.), (1578., 960.)));
        assert!(!world.arena.layout.clear_path((3156., 960.), (3258., 960.)));
    }

    #[test]
    fn wipe_restarts_only_the_current_stage_and_clears_combat_state() {
        let (mut world, id) = room(1);
        let player = world.players.get_mut(&id).unwrap();
        player.hp = 0;
        player.respawns_used = 2;
        assert!(world.fortress_checkpoint_step());
        assert!(
            world
                .scenario
                .as_ref()
                .unwrap()
                .mission
                .as_ref()
                .unwrap()
                .retry_at
                .is_some()
        );
        world.room_tick = 150;
        world.fortress_checkpoint_step();
        let scenario = world.scenario.as_ref().unwrap();
        assert_eq!(scenario.stage, 1);
        assert!(scenario.phase == Phase::Explore);
        assert_eq!(world.players[&id].hp, world.players[&id].max_hp);
        assert_eq!(world.players[&id].respawns_used, 0);
        assert_eq!(world.players[&id].x, FORTRESS_STAGES[1].checkpoint.0);
        assert!(world.enemies.is_empty());
        assert!(world.arena.layout.clear_path((1476., 960.), (1578., 960.)));
    }

    #[test]
    fn rescue_requires_three_uninterrupted_seconds_and_preserves_respawn_charges() {
        let (mut world, id) = room(1);
        world.enemies.clear();
        let ally = world.join("동료");
        let p = world.players.get_mut(&id).unwrap();
        p.x = 2300.;
        p.y = 960.;
        let q = world.players.get_mut(&ally).unwrap();
        q.x = 2310.;
        q.y = 960.;
        q.hp = 0;
        q.respawns_used = 1;
        for _ in 0..89 {
            world.advance_fortress_support();
        }
        assert_eq!(world.players[&ally].hp, 0);
        world.players.get_mut(&id).unwrap().x = 2400.;
        world.advance_fortress_support();
        world.players.get_mut(&id).unwrap().x = 2300.;
        world.advance_fortress_support();
        assert_eq!(
            world
                .scenario
                .as_ref()
                .unwrap()
                .mission
                .as_ref()
                .unwrap()
                .rescues[0]
                .progress,
            1
        );
        for _ in 0..89 {
            world.advance_fortress_support();
        }
        assert_eq!(
            world.players[&ally].hp,
            world.players[&ally].max_hp * 40 / 100
        );
        assert_eq!(world.players[&ally].respawns_used, 1);
    }

    #[test]
    fn thrown_minion_opens_boss_defense_once_and_boss_defeat_completes_the_mission() {
        let (mut world, id) = room(2);
        let boss = world
            .enemies
            .values()
            .find(|e| e.encounter == Some(Encounter::RuinGuardian))
            .unwrap();
        let (boss_id, x, y, hp) = (boss.id, boss.x, boss.y, boss.hp);
        let minion = world
            .enemies
            .values_mut()
            .find(|e| e.encounter == Some(Encounter::Briarling))
            .unwrap();
        minion.x = x + 30.;
        minion.y = y;
        minion.motion = Motion::Knockback;
        minion.team_opener = Some(id);
        world.advance_fortress_support();
        assert!(world.enemies[&boss_id].hp < hp);
        assert_eq!(world.enemies[&boss_id].guard_ms, 0);
        let hp = world.enemies[&boss_id].hp;
        world.advance_fortress_support();
        assert_eq!(world.enemies[&boss_id].hp, hp);
        world
            .scenario
            .as_mut()
            .unwrap()
            .mission
            .as_mut()
            .unwrap()
            .exposed_ticks = 0;
        world.advance_fortress_support();
        assert!(world.enemies[&boss_id].guard_ms > 0);
        world.enemies.get_mut(&boss_id).unwrap().hp = 0;
        world.advance_scenario();
        assert!(world.scenario.as_ref().unwrap().phase == Phase::Complete);
        assert!(world.enemies.is_empty());
    }

    #[test]
    fn escort_route_and_seals_are_walkable() {
        let (mut world, _) = room(0);
        for x in (430..=1360).step_by(10) {
            assert!(world.arena.layout.walkable(x as f32, 960.));
        }
        world.arena.open_gates(1);
        for target in [(2255., 885.), (2385., 1035.)] {
            assert!(world.arena.layout.walkable(target.0, target.1));
            assert!(
                world
                    .arena
                    .guide_toward(FORTRESS_STAGES[1].checkpoint, target)
                    .is_some()
            );
        }
    }
    #[test]
    fn ram_requires_an_escort_hits_forward_once_and_respects_protection_and_walls() {
        let (mut world, id) = room(0);
        world.enemies.clear();
        world
            .enemies
            .insert(900, Actor::new(900, Role::Monk, 480., 960., 200));
        world
            .enemies
            .insert(901, Actor::new(901, Role::Monk, 390., 960., 200));
        world
            .enemies
            .insert(902, Actor::new(902, Role::Monk, 480., 1040., 200));
        world.players.get_mut(&id).unwrap().x = 114.;
        world.advance_fortress_support();
        assert_eq!(world.enemies[&900].hp, 200);
        world.players.get_mut(&id).unwrap().x = 430.;
        world.enemies.get_mut(&900).unwrap().dodge_until = 100;
        world.advance_fortress_support();
        assert_eq!(world.enemies[&900].hp, 200);
        assert_eq!(
            world
                .scenario
                .as_ref()
                .unwrap()
                .mission
                .as_ref()
                .unwrap()
                .cart
                .attack_cooldown,
            0
        );
        world.enemies.get_mut(&900).unwrap().dodge_until = 0;
        world.advance_fortress_support();
        assert!(world.enemies[&900].hp < 200);
        assert_eq!(world.enemies[&900].motion, Motion::Knockback);
        assert!(world.enemies[&900].impulse.0 > 0.);
        assert_eq!(world.enemies[&901].hp, 200);
        assert_eq!(world.enemies[&902].hp, 200);
        let hp = world.enemies[&900].hp;
        world.advance_fortress_support();
        assert_eq!(world.enemies[&900].hp, hp);
        world
            .scenario
            .as_mut()
            .unwrap()
            .mission
            .as_mut()
            .unwrap()
            .cart
            .x = 1480.;
        world
            .scenario
            .as_mut()
            .unwrap()
            .mission
            .as_mut()
            .unwrap()
            .cart
            .attack_cooldown = 0;
        world.players.get_mut(&id).unwrap().x = 1470.;
        world.enemies.clear();
        world
            .enemies
            .insert(903, Actor::new(903, Role::Monk, 1560., 960., 200));
        world.advance_fortress_support();
        assert_eq!(world.enemies[&903].hp, 200);
    }

    #[test]
    fn seal_blessing_is_shared_with_npcs_and_joiners_and_survives_only_cleared_checkpoints() {
        let (mut world, id) = room(1);
        world.enemies.clear();
        world.recruit_companion(id, true);
        let hero = world.players.get_mut(&id).unwrap();
        hero.x = 2255.;
        hero.y = 885.;
        let mission = world.scenario.as_mut().unwrap().mission.as_mut().unwrap();
        mission.seals[0].progress = 239;
        world.advance_scenario();
        world.sync_fortress_blessing();
        let mission = world.scenario.as_ref().unwrap().mission.as_ref().unwrap();
        assert_eq!(mission.blessing_percent, 5);
        assert_eq!(mission.seals[0].pulse_ms, 1200);
        assert!(world.players.values().all(|a| a.blessing_percent == 5));
        let ally = world.join("중간 합류");
        world.sync_fortress_blessing();
        assert_eq!(world.players[&ally].blessing_percent, 5);
        world
            .scenario
            .as_mut()
            .unwrap()
            .mission
            .as_mut()
            .unwrap()
            .start(1);
        world.sync_fortress_blessing();
        assert!(world.players.values().all(|a| a.blessing_percent == 0));
        {
            let mission = world.scenario.as_mut().unwrap().mission.as_mut().unwrap();
            mission.seals[0].progress = 240;
            mission.seals[1].progress = 239;
        }
        let hero = world.players.get_mut(&id).unwrap();
        hero.x = 2385.;
        hero.y = 1035.;
        world.advance_scenario();
        world.sync_fortress_blessing();
        assert_eq!(world.scenario.as_ref().unwrap().stage, 2);
        assert!(world.players.values().all(|a| a.blessing_percent == 10));
        world.advance_fortress_support();
        assert_eq!(
            world
                .scenario
                .as_ref()
                .unwrap()
                .mission
                .as_ref()
                .unwrap()
                .seals[1]
                .pulse_ms,
            1167
        );
        for a in world.players.values_mut() {
            a.hp = 0;
        }
        world.fortress_checkpoint_step();
        world.room_tick += 150;
        world.fortress_checkpoint_step();
        assert!(world.players.values().all(|a| a.blessing_percent == 10));
    }
}
