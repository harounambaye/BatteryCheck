//! Historique local des mesures : un fichier JSON dans le dossier de l'utilisateur.

use crate::calc::{HistoryPoint, Snapshot};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Durée de conservation des mesures : 2 ans (assez pour suivre l'usure).
const RETENTION_SECS: i64 = 2 * 365 * 86_400;
/// Garde-fou : nombre maximal de mesures (le fichier reste bien sous 1 Mo).
const MAX_ENTRIES: usize = 800;
const FILE_NAME: &str = "history.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Measure {
    /// Horodatage Unix, en secondes.
    pub timestamp: i64,
    pub health: Option<f32>,
    pub full_wh: f32,
    pub design_wh: Option<f32>,
    pub soc_pct: f32,
    pub plugged: bool,
    #[serde(default)]
    pub cycles: Option<u32>,
}

impl Measure {
    pub fn from_snapshot(snap: &Snapshot, health: Option<f32>, timestamp: i64) -> Self {
        Measure {
            timestamp,
            health: health.map(|h| (h * 10.0).round() / 10.0),
            full_wh: (snap.full_wh * 100.0).round() / 100.0,
            design_wh: snap.design_wh.map(|d| (d * 100.0).round() / 100.0),
            soc_pct: snap.soc_pct.round(),
            plugged: snap.state.is_plugged(),
            cycles: snap.cycles,
        }
    }

    pub fn point(&self) -> HistoryPoint {
        HistoryPoint {
            day: self.timestamp as f64 / 86_400.0,
            health: self.health,
            soc_pct: self.soc_pct,
            plugged: self.plugged,
        }
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct History {
    #[serde(default = "version")]
    pub version: u32,
    pub measures: Vec<Measure>,
}

fn version() -> u32 {
    1
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Décalage du fuseau horaire local par rapport à UTC, en secondes.
#[cfg(windows)]
fn local_offset_secs() -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz = TIME_ZONE_INFORMATION::default();
    // SAFETY : `tz` est une structure valide, possédée, que l'API remplit.
    let id = unsafe { GetTimeZoneInformation(&mut tz) };
    let extra = match id {
        1 => tz.StandardBias,
        2 => tz.DaylightBias,
        _ => 0,
    };
    -i64::from(tz.Bias + extra) * 60
}

#[cfg(unix)]
fn local_offset_secs() -> i64 {
    let t = now() as libc::time_t;
    // SAFETY : `tm` est initialisée à zéro puis remplie par localtime_r (réentrante).
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            0
        } else {
            tm.tm_gmtoff as i64
        }
    }
}

#[cfg(not(any(windows, unix)))]
fn local_offset_secs() -> i64 {
    0
}

/// Convertit un horodatage UTC en heure locale (secondes), pour l'affichage.
pub fn local(timestamp: i64) -> i64 {
    use std::sync::OnceLock;
    static OFFSET: OnceLock<i64> = OnceLock::new();
    timestamp + *OFFSET.get_or_init(local_offset_secs)
}

/// Emplacement du fichier d'historique.
pub fn path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "BatteryCheck").map(|d| d.data_dir().join(FILE_NAME))
}

impl History {
    /// Lit l'historique. Un fichier illisible est renommé en `.bak` et un historique vide est créé.
    pub fn load() -> History {
        let Some(path) = path() else {
            return History::default();
        };
        let Ok(bytes) = fs::read(&path) else {
            return History::default();
        };
        match serde_json::from_slice::<History>(&bytes) {
            Ok(mut h) => {
                h.measures.sort_by_key(|m| m.timestamp);
                h.compact();
                h
            }
            Err(_) => {
                let _ = fs::rename(&path, path.with_extension("json.bak"));
                History::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = path().ok_or("dossier utilisateur introuvable")?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        // Écriture atomique : fichier temporaire puis renommage.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    /// Ajoute une mesure. Une seule mesure est gardée par jour (la plus récente) :
    /// relancer plusieurs fois l'analyse ne remplit pas l'historique.
    /// Les mesures de plus de 2 ans sont supprimées.
    pub fn push(&mut self, m: Measure) {
        self.version = version();
        let day = |ts: i64| local(ts).div_euclid(86_400);
        if self
            .measures
            .last()
            .is_some_and(|last| day(last.timestamp) == day(m.timestamp))
        {
            self.measures.pop();
        }
        let oldest = m.timestamp - RETENTION_SECS;
        self.measures.retain(|old| old.timestamp >= oldest);
        self.measures.push(m);
        if self.measures.len() > MAX_ENTRIES {
            let excess = self.measures.len() - MAX_ENTRIES;
            self.measures.drain(..excess);
        }
    }

    /// Ne garde que la dernière mesure de chaque jour (nettoie les anciens fichiers).
    fn compact(&mut self) {
        let day = |ts: i64| local(ts).div_euclid(86_400);
        let mut kept: Vec<Measure> = Vec::with_capacity(self.measures.len());
        for m in self.measures.drain(..) {
            if kept.last().is_some_and(|l| day(l.timestamp) == day(m.timestamp)) {
                kept.pop();
            }
            kept.push(m);
        }
        self.measures = kept;
    }

    pub fn clear(&mut self) {
        self.measures.clear();
    }

    pub fn last(&self) -> Option<&Measure> {
        self.measures.last()
    }

    pub fn points(&self) -> Vec<HistoryPoint> {
        self.measures.iter().map(Measure::point).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(ts: i64, health: f32) -> Measure {
        Measure {
            timestamp: ts,
            health: Some(health),
            full_wh: 40.0,
            design_wh: Some(50.0),
            soc_pct: 50.0,
            plugged: false,
            cycles: None,
        }
    }

    #[test]
    fn une_mesure_par_jour() {
        let mut h = History::default();
        let noon = 1_796_990_400; // 11/12/2026 vers midi
        h.push(m(noon, 80.0));
        h.push(m(noon + 600, 81.0));
        h.push(m(noon + 1200, 82.0));
        assert_eq!(h.measures.len(), 1);
        assert_eq!(h.measures[0].health, Some(82.0));
        h.push(m(noon + 86_400, 82.0));
        assert_eq!(h.measures.len(), 2);
    }

    #[test]
    fn compactage_des_anciens_fichiers() {
        let noon = 1_796_990_400;
        let mut h = History {
            version: 1,
            measures: vec![m(noon, 80.0), m(noon + 60, 81.0), m(noon + 86_400, 79.0)],
        };
        h.compact();
        assert_eq!(h.measures.len(), 2);
        assert_eq!(h.measures[0].health, Some(81.0));
    }

    #[test]
    fn mesures_anciennes_supprimees() {
        let mut h = History::default();
        let now = 1_796_990_400;
        h.push(m(now - 3 * 365 * 86_400, 95.0));
        h.push(m(now - 365 * 86_400, 90.0));
        h.push(m(now, 85.0));
        assert_eq!(h.measures.len(), 2);
        assert_eq!(h.measures[0].health, Some(90.0));
    }
}
