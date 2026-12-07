use serde::Serialize;

const COMBO_TICKS: u64 = 4 * 30;

#[derive(Clone, Copy, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BestRecord {
    pub score: u64,
    pub longest_chain: u32,
}

impl BestRecord {
    pub fn merge(&mut self, other: Self) {
        self.score = self.score.max(other.score);
        self.longest_chain = self.longest_chain.max(other.longest_chain);
    }
}

#[derive(Default, Serialize)]
pub(super) struct CombatScore {
    #[serde(flatten)]
    pub(super) record: BestRecord,
    chain: u32,
    #[serde(skip)]
    last_kill: u64,
}

impl CombatScore {
    pub(super) fn advance(&mut self, tick: u64, kills: u32) {
        if tick.saturating_sub(self.last_kill) > COMBO_TICKS {
            self.chain = 0;
        }
        if kills == 0 {
            return;
        }
        self.last_kill = tick;
        for _ in 0..kills {
            self.chain = self.chain.saturating_add(1);
            self.record.score = self
                .record
                .score
                .saturating_add(100 * u64::from(self.chain.min(3)));
        }
        self.record.longest_chain = self.record.longest_chain.max(self.chain);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_kills_chain_once_each_and_window_expiry_keeps_the_record() {
        let mut score = CombatScore::default();
        score.advance(1, 2);
        score.advance(COMBO_TICKS + 1, 1);
        assert_eq!((score.record.score, score.record.longest_chain), (600, 3));
        score.advance(COMBO_TICKS * 2 + 2, 0);
        assert_eq!(score.chain, 0);
        score.advance(COMBO_TICKS * 2 + 3, 1);
        assert_eq!((score.record.score, score.record.longest_chain), (700, 3));
    }
}
