//! The sample scan's datasets, loaded once for the tests of both screens.

use std::sync::{Arc, OnceLock};

use scoutreporter_core::desktop::bridge::{DEFAULT_DESKTOP_SETTINGS, ScanOutcome};

use crate::datasets::{self, Datasets, LoadRequest, PlayersData};
use crate::paths::AppPaths;
use crate::scan::load_sample;

pub fn sample() -> Arc<Datasets> {
    static DATA: OnceLock<Arc<Datasets>> = OnceLock::new();
    DATA.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::at(dir.path());
        let ScanOutcome::Ok { snapshot, .. } = load_sample(&paths, &DEFAULT_DESKTOP_SETTINGS) else { panic!("sample scan") };
        let req = LoadRequest { id: snapshot.id, label: "Sample scan".into(), sample: true, generation: 1, ..Default::default() };
        Arc::new(datasets::load(&paths.scans(), &req).unwrap())
    })
    .clone()
}

pub fn sample_players() -> Arc<PlayersData> {
    sample().players.clone()
}
