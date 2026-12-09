use super::{
    Actor, ArenaLayout, Direction, Impact, WALK_X, WALK_Y, World, arena::STORM_SPOTS, distance_sq,
};
use serde::Serialize;

const STORM_DAMAGE: u16 = 12;
const STORM_EFFECT: u64 = 13;
const PICKUP_RADIUS_SQ: f32 = 19. * 19.;
const POTION_DROP_LANDING: u64 = 7;
const POTION_DROP_LIFETIME: u64 = 45 * 30;

#[derive(Clone, Copy, Serialize)]
pub(super) struct Item {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) born: u64,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum PickupKind {
    Health,
    Mana,
    Growth,
    Storm,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Potion {
    Health,
    Mana,
}

#[derive(Clone, Copy, Default, Serialize)]
pub(super) struct Inventory {
    health: u32,
    mana: u32,
}

impl Inventory {
    fn count(&mut self, potion: Potion) -> &mut u32 {
        match potion {
            Potion::Health => &mut self.health,
            Potion::Mana => &mut self.mana,
        }
    }
}

#[derive(Serialize)]
pub(super) struct PotionUse {
    kind: Potion,
    tick: u64,
}

#[derive(Serialize)]
struct PotionDrop {
    #[serde(flatten)]
    item: Item,
    kind: Potion,
}

#[derive(Clone, Copy, Serialize)]
pub(super) struct PickupNotice {
    kind: PickupKind,
    tick: u64,
}

impl Actor {
    pub(super) fn reaches_pickup(&self, x: f32, y: f32) -> bool {
        if self.hp == 0 {
            return false;
        }
        let [sx, sy] = self.path_start;
        let (dx, dy) = (self.x - sx, self.y - sy);
        let length = dx * dx + dy * dy;
        let t = if length > 0. {
            (((x - sx) * dx + (y - sy) * dy) / length).clamp(0., 1.)
        } else {
            0.
        };
        distance_sq(sx + dx * t, sy + dy * t, x, y) <= PICKUP_RADIUS_SQ
    }

    pub(super) fn record_pickup(&mut self, kind: PickupKind, tick: u64) {
        self.last_pickup = Some(PickupNotice { kind, tick });
    }

    pub(super) fn collect_potion(&mut self, potion: Potion, tick: u64) -> bool {
        let Some(inventory) = &mut self.inventory else {
            return self.apply_potion(potion, tick);
        };
        let count = inventory.count(potion);
        *count = count.saturating_add(1);
        self.record_pickup(
            match potion {
                Potion::Health => PickupKind::Health,
                Potion::Mana => PickupKind::Mana,
            },
            tick,
        );
        true
    }

    pub(super) fn drink_potion(&mut self, slot: u8, tick: u64) {
        let potion = match slot {
            1 => Potion::Health,
            2 => Potion::Mana,
            _ => return,
        };
        let Some(mut inventory) = self.inventory else {
            return;
        };
        let count = inventory.count(potion);
        if *count > 0 && self.apply_potion(potion, tick) {
            *count -= 1;
            self.inventory = Some(inventory);
        }
    }

    fn apply_potion(&mut self, potion: Potion, tick: u64) -> bool {
        if self.hp == 0 {
            return false;
        }
        match potion {
            Potion::Health if self.hp < self.max_hp => {
                self.hp = self.hp.saturating_add(8).min(self.max_hp)
            }
            Potion::Mana
                if self
                    .stats
                    .as_mut()
                    .is_some_and(|stats| stats.restore_mana(20)) => {}
            _ => return false,
        }
        self.last_item_use = Some(PotionUse { kind: potion, tick });
        true
    }
}

#[derive(Serialize)]
struct StormEffect {
    x: f32,
    y: f32,
    started: u64,
    until: u64,
    bolts: Vec<Bolt>,
}

#[derive(Serialize)]
struct Bolt {
    x: f32,
    y: f32,
}

#[derive(Serialize)]
struct Growth {
    #[serde(flatten)]
    item: Item,
    owner: u32,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PowerPickups {
    potions: Vec<PotionDrop>,
    storms: Vec<Item>,
    growth: Vec<Growth>,
    storm_effect: Option<StormEffect>,
    #[serde(skip)]
    storm_cursor: usize,
    #[serde(skip)]
    potion_cursor: u8,
}

impl PowerPickups {
    pub(super) fn drop_potion(&mut self, x: f32, y: f32, tick: u64) {
        self.potion_cursor = (self.potion_cursor + 1) % 3;
        let kind = if self.potion_cursor == 0 {
            Potion::Mana
        } else {
            Potion::Health
        };
        self.potions.push(PotionDrop {
            item: Item { x, y, born: tick },
            kind,
        });
    }
}

impl World {
    pub(super) fn advance_power_pickups(&mut self) {
        let tick = self.tick;
        self.power_pickups.potions.retain(|drop| {
            let age = tick - drop.item.born;
            if age >= POTION_DROP_LIFETIME {
                return false;
            }
            if age < POTION_DROP_LANDING {
                return true;
            }
            !self.players.values_mut().any(|actor| {
                !actor.npc
                    && actor.reaches_pickup(drop.item.x, drop.item.y)
                    && actor.collect_potion(drop.kind, tick)
            })
        });
        if self
            .power_pickups
            .storm_effect
            .as_ref()
            .is_some_and(|effect| tick >= effect.until)
        {
            self.power_pickups.storm_effect = None;
        }
        if self.next_storm_at.is_some_and(|at| tick >= at) {
            self.next_storm_at = Some(tick + self.settings.timings.storm_ticks());
            self.drop_storm();
        }

        for actor in self.players.values_mut() {
            let Some((x, y, direction)) = actor.growth_drop.take() else {
                continue;
            };
            if actor.hp == 0
                || tick < actor.growth_cooldown_until
                || self
                    .power_pickups
                    .growth
                    .iter()
                    .any(|growth| growth.owner == actor.id)
            {
                continue;
            }
            let (x, y) = growth_position(x, y, direction, &self.arena.layout);
            self.power_pickups.growth.push(Growth {
                item: Item { x, y, born: tick },
                owner: actor.id,
            });
            actor.growth_cooldown_until = tick + self.settings.timings.growth_cooldown_ticks();
        }
        self.power_pickups.growth.retain(|growth| {
            let Some(actor) = self
                .players
                .values_mut()
                .find(|actor| !actor.npc && actor.reaches_pickup(growth.item.x, growth.item.y))
            else {
                return true;
            };
            actor.growth_until = tick + self.settings.timings.growth_duration_ticks();
            actor.record_pickup(PickupKind::Growth, tick);
            false
        });

        let mut collected = Vec::new();
        self.power_pickups.storms.retain(|item| {
            if let Some(actor) = self
                .players
                .values_mut()
                .find(|actor| !actor.npc && actor.reaches_pickup(item.x, item.y))
            {
                actor.record_pickup(PickupKind::Storm, tick);
                collected.push(*item);
                false
            } else {
                true
            }
        });
        for item in collected {
            self.strike_storm(item);
        }
    }

    pub(super) fn remove_growth_source(&mut self, id: u32) {
        self.power_pickups.growth.retain(|item| item.owner != id);
    }

    fn drop_storm(&mut self) {
        let start = self.power_pickups.storm_cursor % STORM_SPOTS.len();
        self.power_pickups.storm_cursor += 1;
        let offset = self.scenario.as_ref().map_or((0., 0.), |scenario| {
            let (x, y) = scenario.objective();
            (x - 230., y - 155.)
        });
        let spots = (0..STORM_SPOTS.len()).map(|shift| {
            let (x, y) = STORM_SPOTS[(start + shift) % STORM_SPOTS.len()];
            (x + offset.0, y + offset.1)
        });
        let fallback = (64..*WALK_Y.end() as u16).step_by(32).flat_map(|y| {
            (40..*WALK_X.end() as u16)
                .step_by(32)
                .map(move |x| (f32::from(x), f32::from(y)))
        });
        if let Some((x, y)) = spots.chain(fallback).find(|&(x, y)| {
            self.arena.layout.walkable(x, y)
                && self
                    .players
                    .values()
                    .filter(|actor| actor.hp > 0)
                    .all(|actor| distance_sq(x, y, actor.x, actor.y) > 30. * 30.)
                && self
                    .power_pickups
                    .storms
                    .iter()
                    .all(|item| distance_sq(x, y, item.x, item.y) > 28. * 28.)
        }) {
            self.power_pickups.storms.push(Item {
                x,
                y,
                born: self.tick,
            });
        }
    }

    fn strike_storm(&mut self, item: Item) {
        let mut bolts = Vec::new();
        for enemy in self.enemies.values_mut().filter(|enemy| enemy.hp > 0) {
            let direction = Direction::toward(enemy.x - item.x, enemy.y - item.y);
            if enemy.damage(STORM_DAMAGE, Impact::Storm(direction), self.tick) {
                bolts.push(Bolt {
                    x: enemy.x,
                    y: enemy.y,
                });
                if enemy.hp == 0 {
                    self.defeats += 1;
                }
            }
        }
        let stride = bolts.len().div_ceil(16).max(1);
        self.power_pickups.storm_effect = Some(StormEffect {
            x: item.x,
            y: item.y,
            started: self.tick,
            until: self.tick + STORM_EFFECT,
            bolts: bolts.into_iter().step_by(stride).collect(),
        });
    }
}

fn growth_position(x: f32, y: f32, facing: Direction, layout: &ArenaLayout) -> (f32, f32) {
    let (fx, fy) = facing.vector();
    let candidates = Direction::ALL
        .into_iter()
        .map(Direction::vector)
        .filter(|&(dx, dy)| {
            layout.clear_path((x, y), ((x + dx * 30.).round(), (y + dy * 30.).round()))
        })
        .min_by(|&(ax, ay), &(bx, by)| (ax * fx + ay * fy).total_cmp(&(bx * fx + by * fy)));
    candidates.map_or((x, y), |(dx, dy)| {
        ((x + dx * 30.).round(), (y + dy * 30.).round())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Role;

    #[test]
    fn storm_appears_after_sixty_seconds_and_hits_every_living_enemy_once() {
        let mut world = World::new();
        let storm_interval = world.settings.timings.storm_ticks();
        let first = world.join("테스트");
        let second = world.join("테스트");
        world.enemies.clear();
        let near = world.id();
        let far = world.id();
        for (id, x, y, hp) in [(near, 60., 70., 10), (far, 385., 224., 25)] {
            let mut enemy = Actor::new(id, Role::Swordsman, x, y, hp);
            enemy.dodge_until = storm_interval + 30;
            world.enemies.insert(id, enemy);
        }
        world.tick = storm_interval - 1;
        world.advance_power_pickups();
        assert!(world.power_pickups.storms.is_empty());
        world.tick += 1;
        world.advance_power_pickups();
        let item = world.power_pickups.storms[0];
        assert_eq!(item.born, storm_interval);
        assert_eq!(world.enemies[&far].hp, 25);
        for id in [first, second] {
            let actor = world.players.get_mut(&id).unwrap();
            (actor.x, actor.y) = (item.x, item.y);
        }
        world.tick += 1;
        world.advance_power_pickups();
        assert!(world.power_pickups.storms.is_empty());
        assert_eq!(world.enemies[&near].hp, 0);
        assert_eq!(world.enemies[&far].hp, 13);
        assert_eq!(world.defeats, 1);
        assert_eq!(
            world
                .power_pickups
                .storm_effect
                .as_ref()
                .unwrap()
                .bolts
                .len(),
            2
        );
        world.tick += 1;
        world.advance_power_pickups();
        assert_eq!(world.enemies[&far].hp, 13);
        world.tick = storm_interval * 2;
        world.advance_power_pickups();
        assert_eq!(world.power_pickups.storms[0].born, storm_interval * 2);
    }

    #[test]
    fn growth_drops_on_half_health_and_gives_only_one_player_ten_seconds() {
        let mut world = World::new();
        let first = world.join("테스트");
        let second = world.join("테스트");
        world.tick = 20;
        let source = world.players.get_mut(&first).unwrap();
        source.hp = 102;
        assert!(source.damage(1, Impact::Normal(Direction::West), world.tick));
        world.advance_power_pickups();
        assert!(world.power_pickups.growth.is_empty());
        world.tick += 8;
        assert!(world.players.get_mut(&first).unwrap().damage(
            1,
            Impact::Normal(Direction::West),
            world.tick
        ));
        world.advance_power_pickups();
        let item = world.power_pickups.growth[0].item;
        let cooldown = item.born + world.settings.timings.growth_cooldown_ticks();
        assert_eq!(world.players[&first].growth_cooldown_until, cooldown);
        for id in [first, second] {
            let actor = world.players.get_mut(&id).unwrap();
            (actor.x, actor.y) = (item.x, item.y);
        }
        world.tick += 1;
        world.advance_power_pickups();
        assert!(world.power_pickups.growth.is_empty());
        assert_eq!(
            world.players[&first].growth_until,
            world.tick + world.settings.timings.growth_duration_ticks()
        );
        assert_eq!(world.players[&second].growth_until, 0);

        world.tick = cooldown - 10;
        let source = world.players.get_mut(&first).unwrap();
        source.hp = 101;
        assert!(source.damage(1, Impact::Normal(Direction::West), world.tick));
        world.advance_power_pickups();
        assert!(world.power_pickups.growth.is_empty());
        world.tick = cooldown;
        let source = world.players.get_mut(&first).unwrap();
        source.hp = 101;
        assert!(source.damage(1, Impact::Normal(Direction::West), world.tick));
        world.advance_power_pickups();
        assert_eq!(world.power_pickups.growth.len(), 1);
    }

    #[test]
    fn fast_ground_path_and_airborne_players_can_pick_up_visible_items() {
        let mut actor = Actor::new_player(1, Role::Swordsman, 170., 120.);
        actor.path_start = [110., 120.];
        actor.elevation = 20.;
        assert!(actor.reaches_pickup(140., 120.));
        assert!(actor.reaches_pickup(140., 138.));
        assert!(!actor.reaches_pickup(140., 141.));
        actor.hp = 0;
        assert!(!actor.reaches_pickup(140., 120.));
    }
}
