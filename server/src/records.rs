use crate::{App, auth, game::BestRecord};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tokio::time::{self, MissedTickBehavior};

#[derive(Default)]
pub struct PendingRecords(Mutex<HashMap<u64, BestRecord>>);

impl PendingRecords {
    pub fn add(&self, account_id: u64, record: BestRecord) {
        self.0
            .lock()
            .unwrap()
            .entry(account_id)
            .or_default()
            .merge(record);
    }
}

pub async fn best(app: &App, account_id: u64) -> Result<BestRecord, auth::Error> {
    let mut record = BestRecord::default();
    {
        let rooms = app.rooms.lock().await;
        for battle in rooms.values().filter_map(|room| room.battle.as_ref()) {
            if let Some(active) = battle.record_for(account_id) {
                record.merge(active);
            }
        }
        // Departures queue under the room lock, so a result is always visible here or in MySQL.
        if let Some(pending) = app.pending_records.0.lock().unwrap().get(&account_id) {
            record.merge(*pending);
        }
    }
    record.merge(app.auth.best_record(account_id).await?);
    Ok(record)
}

pub async fn save_pending(app: App) {
    let mut interval = time::interval(Duration::from_secs(1));
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        let records: Vec<_> = app
            .pending_records
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(&id, &record)| (id, record))
            .collect();
        for (id, record) in records {
            if app.auth.save_record(id, record).await.is_ok() {
                let mut pending = app.pending_records.0.lock().unwrap();
                if pending.get(&id) == Some(&record) {
                    pending.remove(&id);
                }
            }
        }
    }
}
