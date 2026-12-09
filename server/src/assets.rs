use crate::game::{
    AIR_OPENER_FRAMES, COMBO_FOLLOW_FRAMES, COMBO_FOLLOW_SPEED, Direction, LASER_CANNON_FRAMES,
    Motion, RISING_SLASH_FRAMES, RISING_SLASH_TIME_SCALE, ROLL_FRAMES, Role,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, error::Error, fs, path::Path};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn at(self, x: f32, y: f32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    canvas: Canvas,
    box_presets: Vec<Boxes>,
    classes: HashMap<Role, Character>,
}

#[derive(Deserialize)]
struct Canvas {
    width: u32,
    height: u32,
    origin: [f32; 2],
}

#[derive(Clone, Deserialize)]
struct Boxes {
    hurtbox: Option<Rect>,
    hitbox: Option<Rect>,
}

#[derive(Deserialize)]
struct Character {
    directions: HashMap<Direction, Facing>,
}

#[derive(Deserialize)]
struct Facing {
    actions: HashMap<Motion, SourceClip>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceClip {
    sheet: String,
    fx_sheet: Option<String>,
    frames: Vec<SourceFrame>,
}

#[derive(Deserialize)]
struct SourceFrame {
    ms: f32,
    boxes: usize,
}

#[derive(Clone)]
pub struct Mask {
    rows: [u64; 64],
    pub bounds: Rect,
}

impl Mask {
    fn combo(vertical: bool, rising: bool, pose: usize) -> Self {
        let p = pose as f32;
        let ([ax, ay], [bx, by], [cx, cy]) = if rising {
            (
                [16., 58. - p * 2.],
                [54., 48. - p * 4.],
                [35., 10. - p * 2.],
            )
        } else if vertical {
            ([39. + p * 2., 5.], [41., 29.], [24. - p * 3., 59.])
        } else {
            ([7., 51. - p], [37. + p * 4., 57.], [52. - p * 3., 8.])
        };
        let curve: Vec<_> = (0..=24)
            .map(|i| {
                let t = i as f32 / 24.;
                let a = (1. - t) * (1. - t);
                let b = 2. * (1. - t) * t;
                (a * ax + b * bx + t * t * cx, a * ay + b * by + t * t * cy)
            })
            .collect();
        let mut rows = [0; 64];
        let (mut left, mut top, mut right, mut bottom) = (64, 64, 0, 0);
        for (row, bits) in rows.iter_mut().enumerate() {
            for col in 0..64 {
                let (x, y) = (col as f32 + 0.5, row as f32 + 0.5);
                let stroke = curve.windows(2).any(|points| {
                    let [(ax, ay), (bx, by)] = points else {
                        unreachable!()
                    };
                    let (dx, dy) = (bx - ax, by - ay);
                    let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
                    (x - ax - dx * t).powi(2) + (y - ay - dy * t).powi(2) <= 6.5 * 6.5
                });
                let spark = if rising {
                    ((30. + p)..(33. + p)).contains(&x)
                        && ((19. - p * 3.)..(24. - p * 3.)).contains(&y)
                        || ((43. - p)..(45. - p)).contains(&x)
                            && ((31. - p * 5.)..(35. - p * 5.)).contains(&y)
                } else {
                    ((12. + p * 4.)..(16. + p * 4.)).contains(&x) && (45. ..48.).contains(&y)
                        || ((43. - p * 2.)..(46. - p * 2.)).contains(&x) && (17. ..21.).contains(&y)
                };
                if stroke || spark {
                    *bits |= 1 << col;
                    left = left.min(col);
                    top = top.min(row);
                    right = right.max(col + 1);
                    bottom = bottom.max(row + 1);
                }
            }
        }
        Self {
            rows,
            bounds: Rect {
                x: left as f32,
                y: top as f32,
                width: (right - left) as f32,
                height: (bottom - top) as f32,
            },
        }
    }

    fn sheet(path: &Path, canvas: &Canvas, count: usize) -> Result<Vec<Self>, Box<dyn Error>> {
        let image = image::open(path)?.into_rgba8();
        if image.width() != canvas.width * count as u32 || image.height() != canvas.height {
            return Err(format!("Unexpected sprite strip dimensions in {}", path.display()).into());
        }
        Ok((0..count)
            .map(|pose| {
                let mut rows = [0; 64];
                let (mut l, mut t, mut r, mut b) = (64, 64, 0, 0);
                for y in 0..canvas.height {
                    for x in 0..canvas.width {
                        let alpha = image.get_pixel(pose as u32 * canvas.width + x, y).0[3];
                        if alpha != 0 {
                            l = l.min(x);
                            t = t.min(y);
                            r = r.max(x + 1);
                            b = b.max(y + 1);
                        }
                        if alpha >= 80 {
                            rows[y as usize] |= 1 << x;
                        }
                    }
                }
                Self {
                    rows,
                    bounds: Rect {
                        x: l as f32,
                        y: t as f32,
                        width: r.saturating_sub(l) as f32,
                        height: b.saturating_sub(t) as f32,
                    },
                }
            })
            .collect())
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        if !(0.0..64.0).contains(&x) || !(0.0..64.0).contains(&y) {
            return false;
        }
        self.rows[y as usize] & (1 << x as usize) != 0
    }

    fn solid(&self) -> bool {
        self.rows.iter().any(|row| *row != 0)
    }
}

pub struct Frame {
    end_ms: f32,
    pub hurtbox: Option<Rect>,
    pub hitbox: Option<Rect>,
    pub sprite: Mask,
    effect: Option<Mask>,
}

pub struct Clip {
    pub duration: f32,
    pub frames: Vec<Frame>,
    peak: Option<usize>,
}

impl Clip {
    fn retimed(source: &Self, runs: &[u16], keep_hitboxes: bool) -> Self {
        let mut duration = 0.;
        let frames = source
            .frames
            .iter()
            .zip(runs)
            .map(|(image, &ms)| {
                duration += f32::from(ms) * 1.15;
                Frame {
                    end_ms: duration,
                    hurtbox: image.hurtbox,
                    hitbox: image.hitbox.filter(|_| keep_hitboxes),
                    sprite: image.sprite.clone(),
                    effect: image.effect.clone().filter(|_| keep_hitboxes),
                }
            })
            .collect();
        Self {
            duration,
            frames,
            peak: source.peak.filter(|_| keep_hitboxes),
        }
    }

    fn combo(
        source: &Self,
        base: &Self,
        direction: Direction,
        vertical: bool,
        base_motion: Motion,
        motion: Motion,
    ) -> Self {
        let (poses, spread, reach) = if motion == Motion::Ultimate {
            ([2, 4, 5, 7], 1.05, 1.33)
        } else if vertical {
            ([1, 3, 5, 6], 0.78, 1.42)
        } else {
            ([2, 4, 6, 7], 1.05, 1.33)
        };
        let (spread, reach) = if base_motion == Motion::AirAttack {
            (1., 1.)
        } else {
            (spread, reach)
        };
        let runs = match (motion, base_motion) {
            (Motion::Ultimate, _) => {
                RISING_SLASH_FRAMES.map(|ms| f32::from(ms) * 1.15 * RISING_SLASH_TIME_SCALE)
            }
            (Motion::Launch, _) => [94_f32, 77., 97., 116.].map(|ms| ms * 1.15),
            (_, Motion::Attack) => {
                let runs = match base.frames.as_slice() {
                    [first, second, third, fourth] => [
                        first.end_ms,
                        second.end_ms - first.end_ms,
                        third.end_ms - second.end_ms,
                        fourth.end_ms - third.end_ms,
                    ],
                    _ => [base.duration / 4.; 4],
                };
                runs.map(|ms| ms / COMBO_FOLLOW_SPEED)
            }
            _ => COMBO_FOLLOW_FRAMES.map(|ms| f32::from(ms) * 1.15),
        };
        let peak = base
            .frames
            .iter()
            .filter_map(|frame| frame.hitbox)
            .reduce(|a, b| {
                if b.width * b.height > a.width * a.height {
                    b
                } else {
                    a
                }
            })
            .expect("combo base has authored hitboxes");
        let horizontal = matches!(direction, Direction::East | Direction::West);
        let width = (peak.width * if horizontal { reach } else { spread }).round();
        let height = (peak.height * if horizontal { spread } else { reach }).round();
        let x = match direction {
            Direction::West => peak.x + peak.width - width,
            Direction::East => peak.x,
            _ => peak.x + (peak.width - width) / 2.,
        };
        let y = if horizontal {
            peak.y + (peak.height - height) / 2.
        } else if direction == Direction::North {
            peak.y + peak.height - height
        } else {
            peak.y
        };
        let area = Rect {
            x: (x + 0.5_f32).floor(),
            y: (y + 0.5_f32).floor(),
            width,
            height,
        };
        let mut duration = 0.;
        let frames = poses
            .into_iter()
            .zip(runs)
            .enumerate()
            .map(|(pose, (index, ms))| {
                duration += ms;
                let image = &source.frames[index];
                let active = matches!(pose, 1 | 2);
                Frame {
                    end_ms: duration,
                    hurtbox: image.hurtbox,
                    hitbox: active.then_some(area),
                    sprite: image.sprite.clone(),
                    effect: active.then(|| Mask::combo(vertical, motion == Motion::Ultimate, pose)),
                }
            })
            .collect();
        Self {
            duration,
            frames,
            peak: Some(1),
        }
    }

    pub fn pose(&self, time: f32, looping: bool) -> usize {
        let time = if looping { time % self.duration } else { time };
        self.frames
            .partition_point(|frame| frame.end_ms <= time)
            .min(self.frames.len() - 1)
    }

    pub fn mask(&self, pose: usize) -> Option<&Mask> {
        self.frames[pose]
            .effect
            .as_ref()
            .filter(|mask| mask.solid())
            .or_else(|| self.peak.and_then(|peak| self.frames[peak].effect.as_ref()))
    }

    pub fn attack_peak(&self) -> Option<(Rect, &Mask)> {
        let frame = &self.frames[self.peak?];
        Some((frame.hitbox?, frame.effect.as_ref()?))
    }
}

pub struct Assets {
    clips: HashMap<(Role, Direction, Motion), Clip>,
    pub origin: [f32; 2],
}

impl Assets {
    pub fn load(root: &Path) -> Result<Self, Box<dyn Error>> {
        let root = root.join("assets/refined");
        let manifest: Manifest =
            serde_json::from_slice(&fs::read(root.join("play-manifest.json"))?)?;
        if manifest.canvas.width != 64 || manifest.canvas.height != 64 {
            return Err("Expected 64 × 64 sprite frames".into());
        }
        let mut clips = HashMap::new();
        for (role, character) in manifest.classes {
            for (direction, facing) in character.directions {
                for (motion, source) in facing.actions {
                    let count = source.frames.len();
                    let sprites = Mask::sheet(&root.join(source.sheet), &manifest.canvas, count)?;
                    let mut effects = source
                        .fx_sheet
                        .as_ref()
                        .map(|path| Mask::sheet(&root.join(path), &manifest.canvas, count))
                        .transpose()?
                        .into_iter()
                        .flatten();
                    let mut duration = 0.0;
                    let frames: Vec<_> = source
                        .frames
                        .into_iter()
                        .zip(sprites)
                        .map(|(frame, sprite)| {
                            duration += frame.ms * 1.15;
                            let boxes = &manifest.box_presets[frame.boxes];
                            Frame {
                                end_ms: duration,
                                hurtbox: boxes.hurtbox,
                                hitbox: boxes.hitbox,
                                sprite,
                                effect: effects.next(),
                            }
                        })
                        .collect();
                    let peak = frames
                        .iter()
                        .enumerate()
                        .filter_map(|(pose, frame)| {
                            let area = frame.hitbox?;
                            frame.effect.as_ref().filter(|mask| mask.solid())?;
                            Some((pose, (area.width * area.height) as u32))
                        })
                        .max_by_key(|&(_, area)| area)
                        .map(|(pose, _)| pose);
                    clips.insert(
                        (role, direction, motion),
                        Clip {
                            duration,
                            frames,
                            peak,
                        },
                    );
                }
                let motion = role.super_move();
                if let Some(spec) = motion.ground_super() {
                    let source = &clips[&(role, direction, Motion::Ultimate)];
                    let mut duration = 0.;
                    let frames = spec
                        .frames
                        .iter()
                        .enumerate()
                        .map(|(pose, &(index, ms))| {
                            duration += f32::from(ms) * 1.15;
                            let image = &source.frames[index];
                            let hitbox = (spec.strike..spec.fade).contains(&pose).then_some(Rect {
                                x: -spec.rx,
                                y: -spec.ry,
                                width: 2. * spec.rx,
                                height: 2. * spec.ry,
                            });
                            Frame {
                                end_ms: duration,
                                hurtbox: image.hurtbox,
                                hitbox,
                                sprite: image.sprite.clone(),
                                effect: None,
                            }
                        })
                        .collect();
                    clips.insert(
                        (role, direction, motion),
                        Clip {
                            duration,
                            frames,
                            peak: None,
                        },
                    );
                }
                let source = clips
                    .get(&(role, direction, Motion::AirAttack))
                    .unwrap_or(&clips[&(role, direction, Motion::Attack)]);
                let air = Clip::retimed(source, &AIR_OPENER_FRAMES, true);
                clips.insert((role, direction, Motion::AirAttack), air);
                for (motion, base, vertical) in [
                    (Motion::AttackVertical, Motion::Attack, true),
                    (Motion::AttackLift, Motion::Attack, false),
                    (Motion::Launch, Motion::Attack, false),
                    (Motion::DashVertical, Motion::DashAttack, true),
                    (Motion::DashLift, Motion::DashAttack, false),
                    (Motion::AirVertical, Motion::AirAttack, true),
                    (Motion::AirFinish, Motion::AirAttack, false),
                ] {
                    if let Some(base_clip) = clips.get(&(role, direction, base)) {
                        let source = &clips[&(role, direction, Motion::Ultimate)];
                        let clip =
                            Clip::combo(source, base_clip, direction, vertical, base, motion);
                        clips.insert((role, direction, motion), clip);
                    }
                }
                let roll = Clip::retimed(
                    &clips[&(role, direction, Motion::Dash)],
                    &ROLL_FRAMES,
                    false,
                );
                clips.insert((role, direction, Motion::Roll), roll);
                for motion in Motion::ENCOUNTER_MOTIONS {
                    let warning = motion.warning().expect("encounter clip has timings");
                    let clip = Clip::retimed(
                        &clips[&(role, direction, Motion::Ultimate)],
                        &warning.frames,
                        false,
                    );
                    clips.insert((role, direction, motion), clip);
                }
                if matches!(role, Role::Mage | Role::Archer) {
                    let source = &clips[&(role, direction, Motion::Ultimate)];
                    let mut cannon = Clip::retimed(source, &LASER_CANNON_FRAMES, false);
                    for (pose, frame) in cannon.frames.iter_mut().enumerate() {
                        frame.hitbox = (4..7).contains(&pose).then_some(Rect {
                            x: 0.,
                            y: 0.,
                            width: 1.,
                            height: 1.,
                        });
                    }
                    clips.insert((role, direction, Motion::Ultimate), cannon);
                }
                if matches!(role, Role::Saint | Role::Assassin) {
                    let source = &clips[&(role, direction, Motion::Ultimate)];
                    let protection = Clip::retimed(source, &[50, 50, 50, 50], false);
                    clips.insert((role, direction, Motion::Ultimate), protection);
                }
                if role == Role::Guardian {
                    let source = &clips[&(role, direction, Motion::Ultimate)];
                    let mut charge =
                        Clip::retimed(source, &[40, 45, 50, 55, 65, 70, 75, 90], false);
                    for (pose, frame) in charge.frames.iter_mut().enumerate() {
                        frame.hitbox = (1..6).contains(&pose).then_some(Rect {
                            x: -1.,
                            y: -1.,
                            width: 2.,
                            height: 2.,
                        });
                        frame.effect = None;
                    }
                    clips.insert((role, direction, Motion::Ultimate), charge);
                }
                if matches!(role, Role::Swordsman | Role::Monk) {
                    let source = &clips[&(role, direction, Motion::Ultimate)];
                    let rising = Clip::combo(
                        source,
                        source,
                        direction,
                        false,
                        Motion::Ultimate,
                        Motion::Ultimate,
                    );
                    clips.insert((role, direction, Motion::Ultimate), rising);
                }
            }
        }
        Ok(Self {
            clips,
            origin: manifest.canvas.origin,
        })
    }

    pub fn clip(&self, role: Role, direction: Direction, motion: Motion) -> &Clip {
        &self.clips[&(role, direction.source(), motion)]
    }
}
