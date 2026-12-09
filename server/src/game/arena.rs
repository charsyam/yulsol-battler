use super::scenario::{self, ScenarioId};
use super::{
    Actor, BODY, Direction, MAP_HEIGHT, MAP_WIDTH, MAX_PLAYERS, Rect, WALK_X, WALK_Y, distance_sq,
};
use rand::Rng;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

pub(super) const SPAWN: (f32, f32) = (216., 211.);
pub(super) const ENEMY_SPAWNS: [(f32, f32); 6] = [
    (319., 164.),
    (114., 119.),
    (270., 79.),
    (61., 253.),
    (436., 185.),
    (155., 71.),
];
pub(super) const REINFORCEMENT_SPAWNS: [(f32, f32); 4] =
    [(66., 188.), (207., 76.), (366., 102.), (365., 247.)];
pub(super) const PRACTICE_TARGETS: [(f32, f32); 2] = [(274., 211.), (146., 202.)];
pub(super) const RECOVERY_SPOT: (f32, f32) = (216., 180.);
pub(super) const STORM_SPOTS: [(f32, f32); 8] = [
    (147., 96.),
    (281., 178.),
    (173., 218.),
    (284., 74.),
    (58., 139.),
    (365., 196.),
    (426., 225.),
    (224., 250.),
];
const CELL: f32 = 16.;
const CLEARANCE: f32 = 16.;
const WILDS_CELL: u16 = 48;

pub(super) fn spawn_position(slot: usize) -> (f32, f32) {
    (
        SPAWN.0 + (slot % 4) as f32 * 18.,
        SPAWN.1 + (slot / 4) as f32 * 19.,
    )
}

fn reserved_points() -> Vec<(f32, f32)> {
    (0..MAX_PLAYERS)
        .map(spawn_position)
        .chain(ENEMY_SPAWNS)
        .chain(REINFORCEMENT_SPAWNS)
        .chain(PRACTICE_TARGETS)
        .chain([RECOVERY_SPOT])
        .chain(STORM_SPOTS)
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Art {
    Planter,
    Fountain,
    Crates,
    Wall,
    Gate,
    Grove,
    Scree,
    Oak,
    Boulders,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Obstacle {
    #[serde(flatten)]
    pub(super) rect: Rect,
    art: Art,
    #[serde(skip_serializing_if = "Option::is_none")]
    gate: Option<u8>,
    pub(super) elevation: f32,
    pub(super) standable: bool,
}

impl Obstacle {
    fn new(art: Art, x: f32, y: f32) -> Self {
        let (width, height) = match art {
            Art::Planter => (36., 24.),
            Art::Fountain => (56., 23.),
            Art::Crates => (36., 22.),
            Art::Oak => (28., 22.),
            Art::Boulders => (44., 26.),
            Art::Wall | Art::Gate | Art::Grove | Art::Scree => {
                unreachable!("scenery spans have explicit dimensions")
            }
        };
        Self {
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            art,
            gate: None,
            elevation: match art {
                Art::Planter => 10.,
                Art::Crates => 12.,
                Art::Fountain => 14.,
                _ => 64.,
            },
            standable: matches!(art, Art::Planter | Art::Crates | Art::Fountain),
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum TerrainTheme {
    Garden,
    Quarry,
    Ruins,
    Marsh,
    Glacier,
    Eclipse,
}

#[derive(Clone, Serialize)]
struct Terrain {
    theme: TerrainTheme,
    floor: Vec<Rect>,
    #[serde(rename = "wildsCell", skip_serializing_if = "Option::is_none")]
    wilds_cell: Option<u16>,
}

impl Terrain {
    fn from_seed(seed: u32) -> Self {
        let offset = (seed >> 3) % 43;
        let offset = offset as f32 - 21.;
        let (theme, slabs): (_, &[_]) = match seed % 3 {
            0 => (TerrainTheme::Garden, &[(126. + offset, 53., 228., 204.)]),
            1 => (
                TerrainTheme::Quarry,
                &[
                    (66. + offset, 120., 346., 53.),
                    (64. + offset, 65., 121., 151.),
                    (295. + offset, 98., 118., 154.),
                ],
            ),
            _ => (
                TerrainTheme::Ruins,
                &[
                    (209. + offset, 59., 64., 202.),
                    (63., 115. + offset, 352., 83.),
                ],
            ),
        };
        // The two asymmetric plans also come in mirrored versions.
        let mirror = seed & 4 != 0;
        Self {
            wilds_cell: None,
            theme,
            floor: slabs
                .iter()
                .map(|&(x, y, width, height)| Rect {
                    x: if mirror {
                        f32::from(MAP_WIDTH) - x - width
                    } else {
                        x
                    },
                    y,
                    width,
                    height,
                })
                .collect(),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct ArenaLayout {
    seed: u32,
    width: u16,
    height: u16,
    #[serde(flatten)]
    terrain: Terrain,
    pub(super) obstacles: Vec<Obstacle>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) hazards: Vec<super::hazards::Hazard>,
    #[serde(skip)]
    open_gates: u8,
}

impl ArenaLayout {
    pub fn random() -> Self {
        Self::generate(&mut rand::rng())
    }

    fn generate(rng: &mut impl Rng) -> Self {
        let anchors = reserved_points();
        let seed = rng.random();
        let terrain = Terrain::from_seed(seed);
        for _ in 0..6 {
            let mut layout = Self {
                seed,
                width: MAP_WIDTH,
                height: MAP_HEIGHT,
                terrain: terrain.clone(),
                obstacles: Vec::with_capacity(4),
                hazards: Vec::new(),
                open_gates: 0,
            };
            for art in [Art::Fountain, Art::Planter, Art::Crates, Art::Planter] {
                let candidate = (0..80)
                    .map(|_| {
                        Obstacle::new(
                            art,
                            f32::from(rng.random_range(56..MAP_WIDTH - 88)),
                            f32::from(rng.random_range(79..MAP_HEIGHT - 73)),
                        )
                    })
                    .find(|prop| {
                        // Keep a route around every prop and room to move at each spawn or pickup.
                        let buffered = grow(prop.rect, CLEARANCE);
                        buffered.x + buffered.width <= *WALK_X.end() - 12.
                            && buffered.y + buffered.height <= *WALK_Y.end() - 10.
                            && anchors
                                .iter()
                                .all(|&(x, y)| !buffered.overlaps(BODY.at(x, y)))
                            && layout
                                .obstacles
                                .iter()
                                .all(|old| !buffered.overlaps(grow(old.rect, CLEARANCE)))
                    });
                if let Some(prop) = candidate {
                    layout.obstacles.push(prop);
                }
            }
            if layout.obstacles.len() == 4 && Grid::new(&layout).connected(&layout, &anchors) {
                return layout;
            }
        }
        Self {
            seed,
            terrain,
            ..Self::training()
        }
    }

    pub(super) fn training() -> Self {
        Self {
            seed: 0,
            width: MAP_WIDTH,
            height: MAP_HEIGHT,
            terrain: Terrain::from_seed(0),
            hazards: Vec::new(),
            obstacles: vec![
                Obstacle::new(Art::Planter, 319., 90.),
                Obstacle::new(Art::Fountain, 188., 113.),
                Obstacle::new(Art::Crates, 81., 162.),
            ],
            open_gates: 0,
        }
    }

    pub(super) fn scenario(id: ScenarioId) -> Self {
        fn corridor(floor: &mut Vec<Rect>, from: (f32, f32), to: (f32, f32)) {
            floor.push(Rect {
                x: from.0 - 36.,
                y: from.1.min(to.1) - 36.,
                width: 72.,
                height: (from.1 - to.1).abs() + 72.,
            });
            floor.push(Rect {
                x: from.0.min(to.0) - 36.,
                y: to.1 - 36.,
                width: (from.0 - to.0).abs() + 72.,
                height: 72.,
            });
        }

        let mut floor = Vec::new();
        let mut obstacles = Vec::new();
        let stages = id.stages();
        for (index, stage) in stages.iter().enumerate() {
            let (x, y) = stage.center;
            let (spawn_x, spawn_y) = stage.checkpoint;
            floor.push(Rect {
                x: x - 174.,
                y: y - 166.,
                width: 348.,
                height: 332.,
            });
            floor.push(Rect {
                x: spawn_x - 22.,
                y: spawn_y - 46.,
                width: 98.,
                height: 84.,
            });
            corridor(&mut floor, stage.checkpoint, stage.center);
            let scenery = if scenario_grove(id, index) {
                Art::Oak
            } else {
                Art::Boulders
            };
            for (art, dx, dy) in [(scenery, -145., 46.), (Art::Boulders, -43., -135.)] {
                obstacles.push(Obstacle::new(art, x + dx, y + dy));
            }
            if let Some((wall_x, centers)) = stage.exit {
                let mut top = 40.;
                for center in centers {
                    let passage = center - 60.;
                    obstacles.push(Obstacle {
                        rect: Rect {
                            x: wall_x,
                            y: top,
                            width: 36.,
                            height: passage - top,
                        },
                        art: Art::Wall,
                        gate: None,
                        elevation: 64.,
                        standable: false,
                    });
                    obstacles.push(Obstacle {
                        rect: Rect {
                            x: wall_x,
                            y: passage,
                            width: 36.,
                            height: 120.,
                        },
                        art: Art::Gate,
                        gate: Some((index + 1) as u8),
                        elevation: 64.,
                        standable: false,
                    });
                    top = passage + 120.;
                    let approach = (wall_x - 85., center);
                    corridor(&mut floor, stage.center, approach);
                    floor.push(Rect {
                        x: approach.0,
                        y: center - 43.,
                        width: 212.,
                        height: 86.,
                    });
                    corridor(
                        &mut floor,
                        (wall_x + 78., center),
                        stages[index + 1].checkpoint,
                    );
                }
                obstacles.push(Obstacle {
                    rect: Rect {
                        x: wall_x,
                        y: top,
                        width: 36.,
                        height: f32::from(scenario::HEIGHT) - top,
                    },
                    art: Art::Wall,
                    gate: None,
                    elevation: 64.,
                    standable: false,
                });
            }
        }
        if id == ScenarioId::Fortress {
            // Keep the escort route and both seal circles free of generated scenery.
            floor.push(Rect {
                x: 300.,
                y: 810.,
                width: 1180.,
                height: 300.,
            });
            floor.push(Rect {
                x: 2110.,
                y: 760.,
                width: 420.,
                height: 400.,
            });
        }
        add_wilds(id, &floor, &mut obstacles);

        let (seed, theme) = match id {
            ScenarioId::Ruins => (51931, TerrainTheme::Ruins),
            ScenarioId::Marsh => (63457, TerrainTheme::Marsh),
            ScenarioId::Glacier => (78319, TerrainTheme::Glacier),
            ScenarioId::Eclipse => (91373, TerrainTheme::Eclipse),
            ScenarioId::Fortress => (104729, TerrainTheme::Ruins),
        };

        Self {
            seed,
            width: scenario::WIDTH,
            height: scenario::HEIGHT,
            terrain: Terrain {
                theme,
                floor,
                wilds_cell: Some(WILDS_CELL),
            },
            obstacles,
            hazards: super::hazards::for_scenario(id),
            open_gates: 0,
        }
    }

    pub(super) fn walk_bounds(
        &self,
    ) -> (std::ops::RangeInclusive<f32>, std::ops::RangeInclusive<f32>) {
        (
            *WALK_X.start()..=*WALK_X.end() + f32::from(self.width - MAP_WIDTH),
            *WALK_Y.start()..=*WALK_Y.end() + f32::from(self.height - MAP_HEIGHT),
        )
    }

    pub(super) fn active_obstacles(&self) -> impl Iterator<Item = &Obstacle> {
        self.obstacles
            .iter()
            .filter(|wall| wall.gate.is_none_or(|gate| gate > self.open_gates))
    }

    pub(super) fn walkable(&self, x: f32, y: f32) -> bool {
        self.walkable_at(x, y, 0.)
    }

    pub(super) fn walkable_at(&self, x: f32, y: f32, elevation: f32) -> bool {
        let (walk_x, walk_y) = self.walk_bounds();
        walk_x.contains(&x)
            && walk_y.contains(&y)
            && self.active_obstacles().all(|wall| {
                wall.elevation <= elevation + 0.01 || !wall.rect.overlaps(BODY.at(x, y))
            })
    }

    pub(super) fn support_height(&self, x: f32, y: f32, ceiling: f32) -> f32 {
        if ceiling <= 0. {
            return 0.;
        }
        self.active_obstacles()
            .filter(|prop| {
                prop.standable
                    && prop.elevation <= ceiling + 0.01
                    && prop.rect.overlaps(BODY.at(x, y))
            })
            .map(|prop| prop.elevation)
            .fold(0., f32::max)
    }

    pub(super) fn clear_path(&self, from: (f32, f32), to: (f32, f32)) -> bool {
        let (walk_x, walk_y) = self.walk_bounds();
        walk_x.contains(&to.0)
            && walk_y.contains(&to.1)
            && self
                .active_obstacles()
                .all(|wall| !cuts_wall(from, to, wall.rect))
    }

    pub(super) fn clear_attack_path(&self, from: (f32, f32), to: (f32, f32), height: f32) -> bool {
        let (walk_x, walk_y) = self.walk_bounds();
        walk_x.contains(&to.0)
            && walk_y.contains(&to.1)
            && self
                .active_obstacles()
                .all(|wall| wall.elevation <= height + 0.01 || !cuts_wall(from, to, wall.rect))
    }
}

fn scenario_grove(id: ScenarioId, region: usize) -> bool {
    match id {
        ScenarioId::Ruins => matches!(region, 0 | 1 | 5),
        ScenarioId::Marsh => region != 3,
        ScenarioId::Glacier => false,
        ScenarioId::Eclipse => region == 0,
        ScenarioId::Fortress => false,
    }
}

fn add_wilds(id: ScenarioId, floor: &[Rect], obstacles: &mut Vec<Obstacle>) {
    let reserved: Vec<_> = floor.iter().copied().map(|rect| grow(rect, 12.)).collect();
    let cols = scenario::WIDTH / WILDS_CELL;
    let rows = scenario::HEIGHT / WILDS_CELL;
    let size = f32::from(WILDS_CELL);
    let stages = id.stages();
    let art: Vec<_> = (0..cols)
        .map(|col| {
            let x = (f32::from(col) + 0.5) * size;
            let region = stages
                .iter()
                .take_while(|stage| stage.exit.is_some_and(|(gate, _)| gate < x))
                .count();
            if scenario_grove(id, region) {
                Art::Grove
            } else {
                Art::Scree
            }
        })
        .collect();
    let mut previous = BTreeMap::<(u16, u16), usize>::new();
    for row in 0..rows {
        let y = f32::from(row) * size;
        let blocked = |col: u16| {
            let cell = Rect {
                x: f32::from(col) * size,
                y,
                width: size,
                height: size,
            };
            !reserved.iter().any(|path| path.overlaps(cell))
        };
        let mut spans = BTreeMap::new();
        let mut col = 0;
        while col < cols {
            if !blocked(col) {
                col += 1;
                continue;
            }
            let start = col;
            let kind = art[usize::from(col)];
            col += 1;
            while col < cols && art[usize::from(col)] == kind && blocked(col) {
                col += 1;
            }
            let span = (start, col);
            let index = if let Some(&index) = previous.get(&span) {
                obstacles[index].rect.height += size;
                index
            } else {
                let index = obstacles.len();
                obstacles.push(Obstacle {
                    rect: Rect {
                        x: f32::from(start) * size,
                        y,
                        width: f32::from(col - start) * size,
                        height: size,
                    },
                    art: kind,
                    gate: None,
                    elevation: 64.,
                    standable: false,
                });
                index
            };
            spans.insert(span, index);
        }
        previous = spans;
    }
}

fn grow(rect: Rect, margin: f32) -> Rect {
    Rect {
        x: rect.x - margin,
        y: rect.y - margin,
        width: rect.width + margin * 2.,
        height: rect.height + margin * 2.,
    }
}

fn cuts_wall(from: (f32, f32), to: (f32, f32), wall: Rect) -> bool {
    let mut low = 0_f32;
    let mut high = 1_f32;
    for (start, end, min, max) in [
        (
            from.0,
            to.0,
            wall.x - BODY.x - BODY.width,
            wall.x + wall.width - BODY.x,
        ),
        (
            from.1,
            to.1,
            wall.y - BODY.y - BODY.height,
            wall.y + wall.height - BODY.y,
        ),
    ] {
        if start == end {
            if start <= min || start >= max {
                return false;
            }
        } else {
            let a = (min - start) / (end - start);
            let b = (max - start) / (end - start);
            low = low.max(a.min(b));
            high = high.min(a.max(b));
            if low >= high {
                return false;
            }
        }
    }
    low < high
}

struct Node {
    point: (f32, f32),
    walkable: bool,
    neighbors: Vec<usize>,
}

struct Grid {
    cols: usize,
    rows: usize,
    cell: f32,
    nodes: Vec<Node>,
}

impl Grid {
    fn new(layout: &ArenaLayout) -> Self {
        let (walk_x, walk_y) = layout.walk_bounds();
        let cell = if layout.width == scenario::WIDTH {
            32.
        } else {
            CELL
        };
        let cols = ((*walk_x.end() - *walk_x.start()) / cell) as usize + 1;
        let rows = ((*walk_y.end() - *walk_y.start()) / cell) as usize + 1;
        let mut nodes: Vec<_> = (0..cols * rows)
            .map(|index| {
                let point = (
                    *WALK_X.start() + (index % cols) as f32 * cell,
                    *WALK_Y.start() + (index / cols) as f32 * cell,
                );
                Node {
                    point,
                    walkable: layout.walkable(point.0, point.1),
                    neighbors: Vec::new(),
                }
            })
            .collect();
        for index in 0..nodes.len() {
            if !nodes[index].walkable {
                continue;
            }
            let x = index % cols;
            let y = index / cols;
            let neighbors = [
                x.checked_sub(1).map(|x| y * cols + x),
                (x + 1 < cols).then_some(index + 1),
                y.checked_sub(1).map(|y| y * cols + x),
                (y + 1 < rows).then_some(index + cols),
            ];
            nodes[index].neighbors = neighbors
                .into_iter()
                .flatten()
                .filter(|&next| {
                    nodes[next].walkable && layout.clear_path(nodes[index].point, nodes[next].point)
                })
                .collect();
        }
        Self {
            cols,
            rows,
            cell,
            nodes,
        }
    }

    fn nearest(&self, layout: &ArenaLayout, point: (f32, f32)) -> Option<usize> {
        let col = (((point.0 - *WALK_X.start()) / self.cell).round() as usize).min(self.cols - 1);
        let row = (((point.1 - *WALK_Y.start()) / self.cell).round() as usize).min(self.rows - 1);
        let nearby = (row.saturating_sub(1)..=(row + 1).min(self.rows - 1)).flat_map(|y| {
            (col.saturating_sub(1)..=(col + 1).min(self.cols - 1)).map(move |x| y * self.cols + x)
        });
        self.nearest_among(layout, point, nearby)
            .or_else(|| self.nearest_among(layout, point, 0..self.nodes.len()))
    }

    fn nearest_among(
        &self,
        layout: &ArenaLayout,
        point: (f32, f32),
        indices: impl Iterator<Item = usize>,
    ) -> Option<usize> {
        let mut best = None;
        let mut distance = f32::INFINITY;
        for index in indices {
            let node = &self.nodes[index];
            let score = distance_sq(point.0, point.1, node.point.0, node.point.1);
            if node.walkable && score < distance && layout.clear_path(point, node.point) {
                best = Some(index);
                distance = score;
            }
        }
        best
    }

    fn routes_to(&self, goal: usize) -> Vec<Option<usize>> {
        let mut routes = vec![None; self.nodes.len()];
        routes[goal] = Some(goal);
        let mut queue = vec![goal];
        let mut cursor = 0;
        while let Some(&node) = queue.get(cursor) {
            cursor += 1;
            for &neighbor in &self.nodes[node].neighbors {
                if routes[neighbor].is_none() {
                    routes[neighbor] = Some(node);
                    queue.push(neighbor);
                }
            }
        }
        routes
    }

    fn connected(&self, layout: &ArenaLayout, anchors: &[(f32, f32)]) -> bool {
        let Some(start) = self.nearest(layout, SPAWN) else {
            return false;
        };
        let routes = self.routes_to(start);
        self.nodes
            .iter()
            .zip(&routes)
            .all(|(node, route)| !node.walkable || route.is_some())
            && anchors.iter().all(|&point| {
                layout.walkable(point.0, point.1) && self.nearest(layout, point).is_some()
            })
    }
}

// Scenario geometry is authored once. Rooms at the same checkpoint share its navigation grid.
static SCENARIO_GRIDS: [[OnceLock<Arc<Grid>>; scenario::STAGES.len()]; 5] =
    [const { [const { OnceLock::new() }; scenario::STAGES.len()] }; 5];

fn route_grid(layout: &ArenaLayout) -> Arc<Grid> {
    if layout.width == scenario::WIDTH {
        let id = if layout.seed == 104729 {
            ScenarioId::Fortress
        } else {
            match layout.terrain.theme {
                TerrainTheme::Marsh => ScenarioId::Marsh,
                TerrainTheme::Glacier => ScenarioId::Glacier,
                TerrainTheme::Eclipse => ScenarioId::Eclipse,
                _ => ScenarioId::Ruins,
            }
        };
        return Arc::clone(
            SCENARIO_GRIDS[id as usize][usize::from(layout.open_gates)]
                .get_or_init(|| Arc::new(Grid::new(layout))),
        );
    }
    Arc::new(Grid::new(layout))
}

pub(super) struct Arena {
    pub layout: ArenaLayout,
    grid: Arc<Grid>,
    routes: BTreeMap<u32, Route>,
    guide: Option<Route>,
}

struct Route {
    goal: usize,
    next: Vec<Option<usize>>,
}

fn visible_waypoint(
    layout: &ArenaLayout,
    grid: &Grid,
    from: (f32, f32),
    start: usize,
    route: &Route,
) -> (f32, f32) {
    let mut node = start;
    while let Some(next) = route.next[node] {
        if next == node || !layout.clear_path(from, grid.nodes[next].point) {
            break;
        }
        node = next;
    }
    grid.nodes[node].point
}

impl Arena {
    pub fn new(layout: ArenaLayout) -> Self {
        let grid = route_grid(&layout);
        Self {
            layout,
            grid,
            routes: BTreeMap::new(),
            guide: None,
        }
    }

    pub fn leave(&mut self, id: u32) {
        self.routes.remove(&id);
    }

    pub fn open_gates(&mut self, stage: u8) {
        self.layout.open_gates = stage;
        self.grid = route_grid(&self.layout);
        self.routes.clear();
        self.guide = None;
    }

    pub fn guide_toward(&mut self, from: (f32, f32), to: (f32, f32)) -> Option<[f32; 2]> {
        if self.layout.clear_path(from, to) {
            return Some([to.0.round(), to.1.round()]);
        }
        let start = self.grid.nearest(&self.layout, from)?;
        let goal = self.grid.nearest(&self.layout, to)?;
        if self.guide.as_ref().is_none_or(|route| route.goal != goal) {
            self.guide = Some(Route {
                goal,
                next: self.grid.routes_to(goal),
            });
        }
        let route = self.guide.as_ref()?;
        route.next[start]?;
        let (x, y) = visible_waypoint(&self.layout, &self.grid, from, start, route);
        Some([x.round(), y.round()])
    }

    pub fn heading(&mut self, actor: &Actor, target: &Actor, direct: Direction) -> Direction {
        let from = (actor.x, actor.y);
        let to = (target.x, target.y);
        let mut waypoint = to;
        if !self.layout.clear_path(from, to)
            && let (Some(start), Some(goal)) = (
                self.grid.nearest(&self.layout, from),
                self.grid.nearest(&self.layout, to),
            )
        {
            // Nearby enemies share the route field for the same player position.
            let route = self.routes.entry(target.id).or_insert_with(|| Route {
                goal,
                next: self.grid.routes_to(goal),
            });
            if route.goal != goal {
                *route = Route {
                    goal,
                    next: self.grid.routes_to(goal),
                };
            }
            waypoint = visible_waypoint(&self.layout, &self.grid, from, start, route);
        }
        let preferred = Direction::toward(waypoint.0 - from.0, waypoint.1 - from.1);
        let step = |direction: Direction| {
            let (dx, dy) = direction.vector();
            (from.0 + dx * 6., from.1 + dy * 6.)
        };
        if self.layout.clear_path(from, step(preferred)) {
            return preferred;
        }
        Direction::ALL
            .into_iter()
            .filter(|&dir| self.layout.clear_path(from, step(dir)))
            .min_by(|&first, &second| {
                let distance = |dir| {
                    let (x, y) = step(dir);
                    distance_sq(x, y, waypoint.0, waypoint.1)
                };
                distance(first).total_cmp(&distance(second))
            })
            .unwrap_or(direct)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Role;
    use rand::{SeedableRng, rngs::StdRng};
    use std::collections::BTreeSet;

    #[test]
    fn generated_arenas_have_clear_spawns_and_connected_paths() {
        let anchors = reserved_points();
        let mut layouts = BTreeSet::new();
        let mut floor_plans = BTreeSet::new();
        for seed in 0..128 {
            let layout = ArenaLayout::generate(&mut StdRng::seed_from_u64(seed));
            assert!(
                Grid::new(&layout).connected(&layout, &anchors),
                "layout seed {seed}"
            );
            layouts.insert(
                layout
                    .obstacles
                    .iter()
                    .map(|obstacle| (obstacle.rect.x as u16, obstacle.rect.y as u16))
                    .collect::<Vec<_>>(),
            );
            floor_plans.insert(serde_json::to_string(&layout.terrain).unwrap());
            assert!(layout.terrain.floor.iter().all(|slab| {
                slab.x >= *WALK_X.start()
                    && slab.y >= *WALK_Y.start()
                    && slab.x + slab.width <= *WALK_X.end()
                    && slab.y + slab.height <= *WALK_Y.end()
            }));
        }
        assert!(layouts.len() > 120);
        assert!(floor_plans.len() > 65);
    }

    #[test]
    fn scenario_wilds_block_shortcuts_and_leave_both_routes_open() {
        for scenario in [
            ScenarioId::Ruins,
            ScenarioId::Marsh,
            ScenarioId::Glacier,
            ScenarioId::Eclipse,
            ScenarioId::Fortress,
        ] {
            let stages = scenario.stages();
            let mut arena = Arena::new(ArenaLayout::scenario(scenario));
            let area: f32 = arena
                .layout
                .obstacles
                .iter()
                .filter(|prop| matches!(prop.art, Art::Grove | Art::Scree))
                .map(|prop| prop.rect.width * prop.rect.height)
                .sum();
            let total = f32::from(scenario::WIDTH) * f32::from(scenario::HEIGHT);
            assert!((0.60..0.90).contains(&(area / total)));
            let checkpoint = stages[0].checkpoint;
            let mut player = Actor::new_player(1, Role::Swordsman, checkpoint.0, checkpoint.1);
            player.translate(&arena.layout, 0., -200.);
            assert!(player.y > checkpoint.1 - 100.);
            assert!(arena.layout.walkable(player.x, player.y));

            let follow = |arena: &mut Arena, start, end| {
                let mut position = start;
                for _ in 0..32 {
                    if position == end {
                        return;
                    }
                    let [x, y] = arena
                        .guide_toward(position, end)
                        .unwrap_or_else(|| panic!("missing route {position:?} to {end:?}"));
                    assert!(arena.layout.clear_path(position, (x, y)));
                    assert_ne!(position, (x, y));
                    position = (x, y);
                }
                panic!("route did not reach {end:?} from {start:?}");
            };
            for (index, stage) in stages.iter().enumerate() {
                let (x, y) = stage.checkpoint;
                assert!(arena.layout.walkable(x + 18., y - 32.));
                for slot in 0..MAX_PLAYERS {
                    let (x, y) = (x + (slot % 4) as f32 * 18., y + (slot / 4) as f32 * 19.);
                    assert!(arena.layout.walkable(x, y));
                    follow(&mut arena, (x, y), stage.center);
                }
                for (dx, dy) in scenario::MONSTER_OFFSETS
                    .into_iter()
                    .take(stage.monsters.len())
                {
                    follow(
                        &mut arena,
                        stage.center,
                        (stage.center.0 + dx, stage.center.1 + dy),
                    );
                }
                if let Some((gate, openings)) = stage.exit {
                    assert!(
                        openings
                            .iter()
                            .all(|&y| !arena.layout.clear_path((gate - 24., y), (gate + 78., y)))
                    );
                    arena.open_gates((index + 1) as u8);
                    for y in openings {
                        follow(&mut arena, stage.center, (gate - 24., y));
                        assert!(arena.layout.clear_path((gate - 24., y), (gate + 78., y)));
                        follow(&mut arena, (gate + 78., y), stages[index + 1].center);
                    }
                }
            }
        }
    }

    #[test]
    fn enemy_goes_around_an_obstacle_to_reach_its_target() {
        let mut arena = Arena::new(ArenaLayout::training());
        let mut enemy = Actor::new(1, Role::Monk, 216., 95., 20);
        let target = Actor::new_player(2, Role::Swordsman, 216., 156.);
        assert!(
            !arena
                .layout
                .clear_path((enemy.x, enemy.y), (target.x, target.y))
        );
        for _ in 0..150 {
            let direct = Direction::toward(target.x - enemy.x, target.y - enemy.y);
            let (dx, dy) = arena.heading(&enemy, &target, direct).vector();
            enemy.translate(&arena.layout, dx * 1.6, dy * 1.6);
            if distance_sq(enemy.x, enemy.y, target.x, target.y) < 16. {
                return;
            }
        }
        panic!("enemy remained at ({}, {})", enemy.x, enemy.y);
    }
}
