use super::{Actor, Encounter};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RoomMode {
    #[default]
    Survival,
    Scenario,
    Pvp,
}

#[derive(Clone, Copy, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum ScenarioId {
    #[default]
    Ruins = 0,
    Marsh = 1,
    Glacier = 2,
    Eclipse = 3,
    Fortress = 4,
}

impl ScenarioId {
    pub fn from_database(id: u8) -> Self {
        match id {
            1 => Self::Marsh,
            2 => Self::Glacier,
            3 => Self::Eclipse,
            4 => Self::Fortress,
            _ => Self::Ruins,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Ruins => "잠든 유적",
            Self::Marsh => "안개의 수렁",
            Self::Glacier => "서리의 성채",
            Self::Eclipse => "황혼의 성소",
            Self::Fortress => "성채 탈환",
        }
    }

    pub(super) fn stages(self) -> &'static [Stage] {
        match self {
            Self::Ruins => &STAGES,
            Self::Marsh => &MARSH_STAGES,
            Self::Glacier => &GLACIER_STAGES,
            Self::Eclipse => &ECLIPSE_STAGES,
            Self::Fortress => &FORTRESS_STAGES,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Phase {
    #[default]
    Explore,
    Fight,
    Complete,
    Retry,
}

pub(super) const WIDTH: u16 = 4800;
pub(super) const HEIGHT: u16 = 1920;

#[derive(Serialize)]
pub(super) struct Scenario {
    pub(super) id: ScenarioId,
    title: &'static str,
    pub(super) stage: u8,
    total: u8,
    pub(super) phase: Phase,
    objective: (f32, f32),
    name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) mission: Option<super::fortress::Fortress>,
}

pub(super) struct Stage {
    name: &'static str,
    pub(super) checkpoint: (f32, f32),
    pub(super) center: (f32, f32),
    pub(super) exit: Option<(f32, [f32; 2])>,
    pub(super) monsters: &'static [Encounter],
}

use Encounter::{
    BogLantern, Briarling, FenStalker, GlacierWarden, IceMantis, IronBulwark, MireColossus,
    RimeWolf, RuinGuardian, ShardWisp, SporeWeaver, StoneHound, TunnelMaw,
};

pub(super) const STAGES: [Stage; 7] = [
    Stage {
        name: "가시숲",
        checkpoint: (114., 480.),
        center: (344., 505.),
        exit: Some((600., [480., 920.])),
        monsters: &[Briarling, Briarling, StoneHound, Briarling],
    },
    Stage {
        name: "포자 습지",
        checkpoint: (656., 480.),
        center: (915., 1030.),
        exit: Some((1260., [960., 1380.])),
        monsters: &[SporeWeaver, Briarling, Briarling, SporeWeaver, StoneHound],
    },
    Stage {
        name: "빈굴 협곡",
        checkpoint: (1318., 1380.),
        center: (1550., 1365.),
        exit: Some((1920., [880., 1320.])),
        monsters: &[TunnelMaw, StoneHound, Briarling, TunnelMaw, StoneHound],
    },
    Stage {
        name: "수정 회랑",
        checkpoint: (1976., 880.),
        center: (2210., 850.),
        exit: Some((2540., [420., 880.])),
        monsters: &[ShardWisp, SporeWeaver, ShardWisp, TunnelMaw, Briarling],
    },
    Stage {
        name: "철벽 광장",
        checkpoint: (2596., 420.),
        center: (2850., 510.),
        exit: Some((3160., [540., 1030.])),
        monsters: &[IronBulwark, ShardWisp, IronBulwark, StoneHound, Briarling],
    },
    Stage {
        name: "봉인 계단",
        checkpoint: (3216., 1030.),
        center: (3505., 1160.),
        exit: Some((3880., [1180., 1520.])),
        monsters: &[
            IronBulwark,
            TunnelMaw,
            SporeWeaver,
            ShardWisp,
            StoneHound,
            TunnelMaw,
        ],
    },
    Stage {
        name: "유적 심장부",
        checkpoint: (3938., 1180.),
        center: (4420., 1340.),
        exit: None,
        monsters: &[
            IronBulwark,
            RuinGuardian,
            ShardWisp,
            SporeWeaver,
            StoneHound,
        ],
    },
];

const MARSH_STAGES: [Stage; 5] = [
    Stage {
        name: "갈대 나루",
        checkpoint: (118., 1420.),
        center: (395., 1380.),
        exit: Some((820., [1040., 1470.])),
        monsters: &[FenStalker, Briarling, FenStalker],
    },
    Stage {
        name: "물안개 둔덕",
        checkpoint: (888., 1040.),
        center: (1210., 975.),
        exit: Some((1640., [610., 1170.])),
        monsters: &[BogLantern, FenStalker, BogLantern, SporeWeaver],
    },
    Stage {
        name: "뒤엉킨 뿌리길",
        checkpoint: (1708., 610.),
        center: (2030., 530.),
        exit: Some((2460., [410., 880.])),
        monsters: &[TunnelMaw, FenStalker, BogLantern, FenStalker],
    },
    Stage {
        name: "가라앉은 제단",
        checkpoint: (2528., 880.),
        center: (3020., 1130.),
        exit: Some((3560., [1010., 1460.])),
        monsters: &[BogLantern, IronBulwark, FenStalker, BogLantern, SporeWeaver],
    },
    Stage {
        name: "수렁의 심장",
        checkpoint: (3628., 1460.),
        center: (4400., 1460.),
        exit: None,
        monsters: &[FenStalker, MireColossus, BogLantern, FenStalker],
    },
];

const GLACIER_STAGES: [Stage; 5] = [
    Stage {
        name: "설원 초소",
        checkpoint: (118., 310.),
        center: (375., 355.),
        exit: Some((760., [390., 790.])),
        monsters: &[RimeWolf, RimeWolf, ShardWisp],
    },
    Stage {
        name: "얼음 낭떠러지",
        checkpoint: (828., 790.),
        center: (1180., 990.),
        exit: Some((1640., [1050., 1500.])),
        monsters: &[IceMantis, RimeWolf, IceMantis, RimeWolf],
    },
    Stage {
        name: "푸른 균열",
        checkpoint: (1708., 1500.),
        center: (2110., 1460.),
        exit: Some((2600., [1020., 1450.])),
        monsters: &[ShardWisp, IceMantis, IceMantis, RimeWolf],
    },
    Stage {
        name: "서리 성문",
        checkpoint: (2668., 1020.),
        center: (3060., 780.),
        exit: Some((3620., [520., 1000.])),
        monsters: &[IceMantis, IronBulwark, ShardWisp, RimeWolf, IceMantis],
    },
    Stage {
        name: "빙결 왕좌",
        checkpoint: (3688., 520.),
        center: (4390., 510.),
        exit: None,
        monsters: &[RimeWolf, GlacierWarden, IceMantis, ShardWisp],
    },
];

const ECLIPSE_STAGES: [Stage; 5] = [
    Stage {
        name: "꺼진 등불길",
        checkpoint: (118., 890.),
        center: (410., 860.),
        exit: Some((820., [620., 1110.])),
        monsters: &[Briarling, BogLantern, FenStalker, Briarling],
    },
    Stage {
        name: "갈라진 예배당",
        checkpoint: (888., 620.),
        center: (1230., 590.),
        exit: Some((1640., [470., 1020.])),
        monsters: &[IronBulwark, SporeWeaver, BogLantern, FenStalker],
    },
    Stage {
        name: "거울 회랑",
        checkpoint: (1708., 470.),
        center: (2040., 980.),
        exit: Some((2460., [810., 1390.])),
        monsters: &[ShardWisp, IceMantis, ShardWisp, TunnelMaw, RimeWolf],
    },
    Stage {
        name: "봉인의 제단",
        checkpoint: (2528., 1390.),
        center: (2980., 1320.),
        exit: Some((3560., [880., 1390.])),
        monsters: &[
            IronBulwark,
            ShardWisp,
            IceMantis,
            SporeWeaver,
            IronBulwark,
            BogLantern,
        ],
    },
    Stage {
        name: "황혼의 성소",
        checkpoint: (3628., 880.),
        center: (4390., 850.),
        exit: None,
        monsters: &[IronBulwark, RuinGuardian, ShardWisp, BogLantern, IceMantis],
    },
];

pub(super) const FORTRESS_STAGES: [Stage; 3] = [
    Stage {
        name: "성문 돌파",
        checkpoint: (114., 960.),
        center: (430., 960.),
        exit: Some((1500., [960., 1220.])),
        monsters: &[Briarling, StoneHound, Briarling],
    },
    Stage {
        name: "봉인 해제",
        checkpoint: (1568., 960.),
        center: (2320., 960.),
        exit: Some((3180., [960., 1220.])),
        monsters: &[IronBulwark, Briarling, ShardWisp, Briarling],
    },
    Stage {
        name: "성채 지휘관",
        checkpoint: (3248., 960.),
        center: (4250., 960.),
        exit: None,
        monsters: &[Briarling, RuinGuardian, Briarling, StoneHound],
    },
];

pub(super) const MONSTER_OFFSETS: [(f32, f32); 6] = [
    (-93., -94.),
    (108., -48.),
    (-95., 110.),
    (99., 101.),
    (148., 25.),
    (40., -142.),
];

pub(super) enum Transition {
    Fight((f32, f32), &'static [Encounter]),
    Passage(u8),
    Complete,
    Reinforce((f32, f32)),
}

impl Scenario {
    pub(super) fn new(id: ScenarioId) -> Self {
        let stages = id.stages();
        Self {
            id,
            title: id.title(),
            stage: 0,
            total: stages.len() as u8,
            phase: Phase::Explore,
            objective: stages[0].center,
            name: stages[0].name,
            mission: (id == ScenarioId::Fortress).then(super::fortress::Fortress::default),
        }
    }

    pub(super) fn checkpoint(&self) -> (f32, f32) {
        self.id.stages()[usize::from(self.stage)].checkpoint
    }

    pub(super) fn objective(&self) -> (f32, f32) {
        self.objective
    }

    pub(super) fn explore_target(&self) -> Option<(f32, f32)> {
        (self.phase == Phase::Explore
            || (self.phase == Phase::Fight && self.id == ScenarioId::Fortress && self.stage < 2))
            .then_some(self.objective)
    }

    pub(super) fn advance<'a>(
        &mut self,
        mut players: impl Iterator<Item = &'a Actor>,
        enemies: impl Iterator<Item = &'a Actor>,
    ) -> Option<Transition> {
        let stages = self.id.stages();
        let stage = &stages[usize::from(self.stage)];
        if self.phase == Phase::Retry {
            return None;
        }
        match self.phase {
            Phase::Explore
                if players.any(|actor| {
                    !actor.npc
                        && actor.hp > 0
                        && (actor.x - stage.center.0).abs() <= 152.
                        && (actor.y - stage.center.1).abs() <= 132.
                }) =>
            {
                self.phase = Phase::Fight;
                if let Some(mission) = &mut self.mission {
                    mission.start(self.stage);
                }
                Some(Transition::Fight(stage.center, stage.monsters))
            }
            Phase::Fight => {
                let enemies: Vec<_> = enemies.collect();
                let ready = if let Some(mission) = &mut self.mission {
                    let progress = mission.advance(self.stage, players.collect(), &enemies);
                    if let Some(target) = mission.destination(self.stage) {
                        self.objective = target;
                    }
                    match progress {
                        super::fortress::Progress::Waiting => return None,
                        super::fortress::Progress::Reinforce(at) => {
                            return Some(Transition::Reinforce(at));
                        }
                        super::fortress::Progress::Failed => {
                            self.phase = Phase::Retry;
                            return None;
                        }
                        super::fortress::Progress::Passed => true,
                    }
                } else {
                    enemies.iter().all(|actor| actor.hp == 0)
                };
                if !ready {
                    return None;
                }
                if usize::from(self.stage) + 1 == stages.len() {
                    self.phase = Phase::Complete;
                    Some(Transition::Complete)
                } else {
                    self.stage += 1;
                    self.phase = Phase::Explore;
                    let next = &stages[usize::from(self.stage)];
                    self.objective = next.center;
                    self.name = next.name;
                    if let Some(mission) = &mut self.mission {
                        mission.start(self.stage);
                    }
                    Some(Transition::Passage(self.stage))
                }
            }
            _ => None,
        }
    }
}
