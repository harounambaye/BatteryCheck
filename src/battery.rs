//! Lecture des batteries via `starship-battery`, et addition quand il y en a plusieurs.

use crate::calc::{PowerState, Snapshot};
use crate::texts as t;
use starship_battery::units::{
    electric_potential::volt, energy::watt_hour, power::watt, ratio::percent,
    thermodynamic_temperature::degree_celsius,
};
use starship_battery::{Manager, State, Technology};

/// Détail d'une batterie, pour la zone « Détails techniques ».
#[derive(Debug, Clone)]
pub struct BatteryDetail {
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub technology: String,
    pub design_wh: f32,
    pub full_wh: f32,
    pub energy_wh: f32,
    pub soc_pct: f32,
    pub rate_w: f32,
    pub voltage_v: f32,
    pub temperature_c: Option<f32>,
    pub cycles: Option<u32>,
    pub state: String,
}

#[derive(Debug, Clone)]
pub struct Reading {
    pub snapshot: Snapshot,
    pub details: Vec<BatteryDetail>,
}

#[derive(Debug, Clone)]
pub enum ReadError {
    /// Aucune batterie : PC fixe, machine virtuelle.
    NoBattery,
    /// Le système n'a pas pu fournir les données.
    Failed(String),
}

fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn clean(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn technology_label(tech: Technology) -> &'static str {
    match tech {
        Technology::LithiumIon => t::TECH_LI_ION,
        Technology::LithiumPolymer => t::TECH_LI_PO,
        Technology::LeadAcid => t::TECH_LEAD,
        Technology::NickelMetalHydride => t::TECH_NIMH,
        Technology::NickelCadmium => t::TECH_NICD,
        Technology::NickelZinc => t::TECH_NIZN,
        Technology::LithiumIronPhosphate => t::TECH_LIFE,
        _ => t::TECH_UNKNOWN,
    }
}

fn state_label(s: State) -> &'static str {
    match s {
        State::Charging => t::STATE_CHARGING,
        State::Discharging => t::STATE_DISCHARGING,
        State::Full => t::STATE_FULL,
        State::Empty => t::RAW_STATE_EMPTY,
        State::Paused => t::RAW_STATE_PAUSED,
        State::Unknown => t::RAW_STATE_UNKNOWN,
    }
}

fn map_state(s: State) -> PowerState {
    match s {
        State::Charging => PowerState::Charging,
        State::Discharging | State::Empty => PowerState::Discharging,
        State::Full | State::Paused => PowerState::Full,
        State::Unknown => PowerState::Unknown,
    }
}

/// Lit toutes les batteries et additionne capacités et énergies.
pub fn read() -> Result<Reading, ReadError> {
    let manager = Manager::new().map_err(|e| ReadError::Failed(e.to_string()))?;
    let batteries = manager
        .batteries()
        .map_err(|e| ReadError::Failed(e.to_string()))?;

    let mut details = Vec::new();
    let mut states = Vec::new();
    let mut first_error = None;
    for item in batteries {
        match item {
            Ok(b) => {
                states.push(map_state(b.state()));
                details.push(BatteryDetail {
                    vendor: clean(b.vendor()),
                    model: clean(b.model()),
                    serial: clean(b.serial_number()),
                    technology: technology_label(b.technology()).to_owned(),
                    design_wh: finite(b.energy_full_design().get::<watt_hour>()),
                    full_wh: finite(b.energy_full().get::<watt_hour>()),
                    energy_wh: finite(b.energy().get::<watt_hour>()),
                    soc_pct: finite(b.state_of_charge().get::<percent>()),
                    rate_w: finite(b.energy_rate().get::<watt>()).abs(),
                    voltage_v: finite(b.voltage().get::<volt>()),
                    temperature_c: b
                        .temperature()
                        .map(|t| t.get::<degree_celsius>())
                        .filter(|t| t.is_finite()),
                    cycles: b.cycle_count().filter(|c| *c > 0),
                    state: state_label(b.state()).to_owned(),
                });
            }
            Err(e) => {
                first_error.get_or_insert(e.to_string());
            }
        }
    }

    if details.is_empty() {
        return Err(match first_error {
            Some(e) => ReadError::Failed(e),
            None => ReadError::NoBattery,
        });
    }

    let full_wh: f32 = details.iter().map(|d| d.full_wh).sum();
    let energy_wh: f32 = details.iter().map(|d| d.energy_wh).sum();
    let design_sum: f32 = details.iter().map(|d| d.design_wh).sum();
    let rate_w: f32 = details.iter().map(|d| d.rate_w).sum();

    // Capacité d'origine absente si une seule batterie ne la fournit pas.
    let design_wh =
        (details.iter().all(|d| d.design_wh > 0.0) && design_sum > 0.0).then_some(design_sum);

    let soc_pct = if full_wh > 0.0 {
        (energy_wh / full_wh * 100.0).clamp(0.0, 100.0)
    } else {
        details.iter().map(|d| d.soc_pct).sum::<f32>() / details.len() as f32
    };

    let state = if states.contains(&PowerState::Charging) {
        PowerState::Charging
    } else if states.contains(&PowerState::Discharging) {
        PowerState::Discharging
    } else if states.iter().all(|s| *s == PowerState::Full) {
        PowerState::Full
    } else {
        PowerState::Unknown
    };

    let cycles = details.iter().filter_map(|d| d.cycles).max();
    let temperature_c = details
        .iter()
        .filter_map(|d| d.temperature_c)
        .max_by(f32::total_cmp);

    Ok(Reading {
        snapshot: Snapshot {
            energy_wh,
            full_wh,
            design_wh,
            soc_pct,
            rate_w,
            state,
            cycles,
            temperature_c,
        },
        details,
    })
}
