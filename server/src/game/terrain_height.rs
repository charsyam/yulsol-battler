use super::*;

// Keep the existing 455ms/24px jump, then continue its downward velocity
// when dropping from a raised surface onto lower ground.
fn jump_height(origin: f32, elapsed: f32) -> f32 {
    if elapsed <= JUMP_MS {
        origin + (std::f32::consts::PI * elapsed / JUMP_MS).sin() * 24.
    } else {
        let seconds = (elapsed - JUMP_MS) / 1000.;
        origin - 24. * std::f32::consts::PI / JUMP_MS * 1000. * seconds - 450. * seconds * seconds
    }
}

impl Actor {
    pub(super) fn advance_terrain_height(&mut self, layout: &ArenaLayout) {
        if let Some(elapsed) = self.jump_ms {
            let elapsed = elapsed + STEP;
            let next = jump_height(self.jump_origin, elapsed);
            let floor = layout.support_height(self.x, self.y, self.elevation.max(next));
            if elapsed >= JUMP_MS / 2. && next <= floor + 0.01 {
                self.jump_ms = None;
                self.ground_elevation = floor;
                self.jump_origin = floor;
                self.elevation = floor;
                if self.motion == Motion::Jump {
                    self.start(Motion::Idle, self.direction);
                }
            } else {
                self.jump_ms = Some(elapsed);
                self.elevation = next;
            }
        }
    }

    pub(super) fn settle_terrain_height(&mut self, layout: &ArenaLayout) {
        let floor = layout.support_height(self.x, self.y, self.elevation);
        if self.jump_ms.is_none() {
            if floor + 0.01 < self.ground_elevation {
                self.jump_origin = self.elevation;
                self.jump_ms = Some(JUMP_MS);
                self.ground_elevation = floor;
            } else {
                self.ground_elevation = floor;
                self.elevation = floor;
            }
        } else if self.jump_ms.is_some_and(|elapsed| elapsed >= JUMP_MS / 2.)
            && self.elevation <= floor + 0.01
        {
            self.jump_ms = None;
            self.ground_elevation = floor;
            self.elevation = floor;
            self.jump_origin = floor;
            if self.motion == Motion::Jump {
                self.start(Motion::Idle, self.direction);
            }
        }
    }
}
