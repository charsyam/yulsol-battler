use super::{Actor, Encounter};
use serde::Serialize;

const THRESHOLD: u16 = 100;
const DURATION_TICKS: u64 = 5 * 30;
pub const MULTIPLIER: u16 = 2;

#[derive(Clone, Copy, Default, Serialize)]
pub(super) struct Surge {
    xp: u16,
    pub(super) until: u64,
}

impl Surge {
    fn earn(&mut self, experience: u16) {
        if self.until == 0 {
            self.xp = self.xp.saturating_add(experience).min(THRESHOLD);
        }
    }

    fn activate(&mut self, tick: u64) -> bool {
        if self.until != 0 || self.xp < THRESHOLD {
            return false;
        }
        self.xp = 0;
        self.until = tick + DURATION_TICKS;
        true
    }
}

impl Actor {
    pub(super) fn surge_active(&self) -> bool {
        self.surge.is_some_and(|surge| surge.until > 0)
    }

    pub(super) fn attack_scale(&self) -> f32 {
        if self.surge_active() {
            f32::from(MULTIPLIER)
        } else {
            1.
        }
    }

    pub(super) fn grant_experience(&mut self, experience: u16) {
        if self.hp > 0
            && let Some(surge) = &mut self.surge
        {
            surge.earn(experience);
        }
    }

    pub(super) fn activate_surge(&mut self, tick: u64) {
        if let Some(surge) = &mut self.surge
            && surge.activate(tick)
        {
            self.impulse = (0., 0.);
            self.refresh_player_profile();
        }
    }

    pub(super) fn expire_surge(&mut self, tick: u64) {
        if let Some(surge) = &mut self.surge
            && surge.until != 0
            && tick >= surge.until
        {
            surge.until = 0;
            self.refresh_player_profile();
        }
    }
}

pub(super) fn experience(encounter: Option<Encounter>) -> u16 {
    match encounter {
        Some(unit) if unit.is_boss() => 40,
        Some(unit) if unit.is_elite() => 20,
        _ => 5,
    }
}
