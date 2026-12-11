//! Tous les textes affichés par l'application, regroupés pour une traduction future.

pub const APP_NAME: &str = "BatteryCheck";
pub const TAGLINE: &str = "La santé de votre batterie, expliquée simplement.";
pub const BTN_ANALYZE: &str = "Analyser ma batterie";
pub const ANALYZING: &str = "Analyse en cours…";
pub const ANALYZING_SUB: &str = "Lecture des données de la batterie";
pub const PRIVACY: &str = "Tout reste sur votre ordinateur";
pub const AUTHOR: &str = "Harouna";

pub fn footer() -> String {
    format!(
        "{PRIVACY} · Conçu par {AUTHOR} · v{}",
        env!("CARGO_PKG_VERSION")
    )
}

pub fn last_measure(date: &str, health: Option<f32>, grade: Option<&str>) -> String {
    match (health, grade) {
        (Some(h), Some(g)) => format!("Dernière mesure le {date} · {} % ({g})", h.round()),
        _ => format!("Dernière mesure le {date}"),
    }
}

// --- Actions ---
pub const BTN_COPY: &str = "Copier le résumé";
pub const BTN_COPIED: &str = "Résumé copié";
pub const BTN_RERUN: &str = "Relancer";
pub const BTN_HISTORY: &str = "Historique";
pub const BTN_BACK: &str = "‹  Retour";
pub const BTN_RETRY: &str = "Réessayer";

// --- Cas particuliers ---
pub const NO_BATTERY_TITLE: &str = "Aucune batterie détectée sur cet ordinateur";
pub const NO_BATTERY_SUB: &str = "Ordinateur fixe ou machine virtuelle : rien à analyser.";
pub const READ_ERROR_TITLE: &str = "Impossible de lire la batterie";
pub const READ_ERROR_SUB: &str = "Le système n'a pas répondu. Réessayez dans un instant.";
pub const NO_DESIGN: &str = "Donnée d'origine non fournie par le matériel";
pub const NO_DESIGN_SUB: &str = "La note de santé ne peut pas être calculée.";
pub const NOT_PROVIDED: &str = "Non communiqué";

// --- Notes et phrases du verdict ---
pub const GRADE_EXCELLENT: &str = "Excellente";
pub const GRADE_GOOD: &str = "Bonne";
pub const GRADE_FAIR: &str = "Correcte";
pub const GRADE_WEAK: &str = "Faible";
pub const GRADE_REPLACE: &str = "À remplacer";

pub const PHRASE_EXCELLENT: &str = "Votre batterie est comme neuve.";
pub const PHRASE_GOOD: &str = "Usure normale, rien à faire.";
pub const PHRASE_FAIR: &str = "L'autonomie baisse, à surveiller.";
pub const PHRASE_WEAK: &str = "Prévoyez un remplacement.";
pub const PHRASE_REPLACE: &str = "Remplacement recommandé.";

pub const HEALTH_LABEL: &str = "Santé";

pub fn expect_web(duration: &str) -> String {
    format!("Comptez environ {duration} en usage web.")
}

// --- Titres de zones ---
pub const SECTION_RUNTIME: &str = "Autonomie par usage";
pub const SECTION_HISTORY: &str = "Évolution de la santé";
pub const SECTION_ADVICE: &str = "Conseils";
pub const SECTION_DETAILS: &str = "Détails techniques";

// --- Cartes ---
pub const CARD_CAPACITY: &str = "Capacité";
pub const CARD_CYCLES: &str = "Cycles";
pub const CARD_RUNTIME: &str = "Autonomie";
pub const CARD_NOW: &str = "État actuel";
pub const CARD_RUNTIME_SUB: &str = "web, aujourd'hui";
pub const REFERENCE_NOTE: &str = "référence indicative";

pub fn capacity_sub(design: Option<f32>) -> String {
    match design {
        Some(d) => format!("sur {} Wh d'origine", d.round()),
        None => "origine inconnue".to_string(),
    }
}

pub fn cycles_sub(pct: u32) -> String {
    format!("{pct} % de la durée de vie")
}

pub fn cycles_tooltip(cycles: u32, pct: u32, reference: u32) -> String {
    format!(
        "{cycles} cycles, soit environ {pct} % de la durée de vie de référence ({reference} cycles, {REFERENCE_NOTE})."
    )
}

pub const STATE_CHARGING: &str = "En charge";
pub const STATE_DISCHARGING: &str = "Sur batterie";
pub const STATE_FULL: &str = "Pleine, sur secteur";
pub const STATE_PLUGGED: &str = "Sur secteur";

// --- Autonomie ---
pub const USAGE_OFFICE: &str = "Bureautique, lecture";
pub const USAGE_WEB: &str = "Web et vidéo";
pub const USAGE_MULTI: &str = "Multitâche, visio";
pub const USAGE_GAME: &str = "Jeu, montage";
pub const LEGEND_NEW: &str = "Batterie neuve";
pub const LEGEND_TODAY: &str = "Aujourd'hui";

pub fn at_current_rate(duration: &str) -> String {
    format!("Au rythme actuel : encore {duration}")
}

pub fn format_duration(minutes: u32) -> String {
    let h = minutes / 60;
    let m = minutes % 60;
    if h == 0 {
        format!("{m} min")
    } else {
        format!("{h} h {m:02}")
    }
}

/// Durée approximative pour la phrase du verdict (arrondie à la demi-heure).
pub fn format_duration_approx(minutes: u32) -> String {
    let half_hours = ((minutes as f32) / 30.0).round() as u32;
    let h = half_hours / 2;
    match (h, half_hours % 2) {
        (0, _) => format!("{} min", minutes.max(5)),
        (h, 0) => format!("{h} h"),
        (h, _) => format!("{h} h 30"),
    }
}

// --- Historique et projection ---
pub const PROJECTION_STABLE: &str = "Santé stable : aucune usure mesurable.";
pub const PROJECTION_WAIT: &str = "Projection disponible après quelques semaines de mesures.";
pub const HISTORY_WAIT: &str = "La courbe apparaîtra dès la deuxième analyse.";
pub const HISTORY_TITLE: &str = "Historique";
pub const HISTORY_RETENTION: &str = "Une mesure est gardée par jour, pendant 2 ans au plus.";
pub const BTN_CLEAR: &str = "Effacer l'historique";
pub const BTN_CLEAR_CONFIRM: &str = "Cliquez à nouveau pour confirmer";
pub const HISTORY_EMPTY: &str = "Aucune mesure enregistrée pour l'instant.";
pub const THRESHOLD_80: &str = "80 %";
pub const THRESHOLD_60: &str = "60 %";

pub fn history_count(n: usize) -> String {
    if n <= 1 {
        format!("{n} mesure")
    } else {
        format!("{n} mesures")
    }
}

pub fn projection_replace(months: f32) -> String {
    format!(
        "Remplacement conseillé dans environ {}.",
        months_label(months)
    )
}

pub fn projection_80(months: f32) -> String {
    format!("Passage sous 80 % dans environ {}.", months_label(months))
}

pub const PROJECTION_BELOW_60: &str = "Remplacement conseillé dès maintenant.";

fn months_label(months: f32) -> String {
    let m = months.round().max(1.0) as u32;
    if m == 1 {
        "1 mois".to_string()
    } else if m >= 24 {
        format!("{} ans", m / 12)
    } else {
        format!("{m} mois")
    }
}

// --- Conseils ---
pub const ADVICE_PRICE: &str = "Comparez le prix d'une batterie neuve pour votre modèle.";
pub const ADVICE_FAST_WEAR: &str =
    "Votre batterie s'use vite : évitez la chaleur et les décharges complètes.";
pub const ADVICE_CHARGE_LIMIT: &str =
    "Activez la limite de charge à 80 % dans l'outil du fabricant.";
pub const ADVICE_HEAT: &str = "Posez le PC sur une surface dure et dégagée.";
pub const ADVICE_CYCLES: &str = "Batterie en fin de vie théorique, surveillez la santé.";
pub const ADVICE_ALL_GOOD: &str = "Tout va bien, aucune action nécessaire.";

// --- Détails techniques ---
pub const DET_BATTERY: &str = "Batterie";
pub const DET_VENDOR: &str = "Fabricant";
pub const DET_MODEL: &str = "Modèle";
pub const DET_SERIAL: &str = "N° de série";
pub const DET_TECH: &str = "Chimie";
pub const DET_DESIGN: &str = "Capacité d'origine";
pub const DET_FULL: &str = "Capacité pleine charge";
pub const DET_ENERGY: &str = "Énergie restante";
pub const DET_SOC: &str = "Charge";
pub const DET_RATE: &str = "Consommation instantanée";
pub const DET_VOLTAGE: &str = "Tension";
pub const DET_TEMP: &str = "Température";
pub const DET_CYCLES: &str = "Cycles";
pub const DET_STATE: &str = "État";
pub const DET_UNKNOWN: &str = "—";

pub const TECH_LI_ION: &str = "Lithium-ion";
pub const TECH_LI_PO: &str = "Lithium-polymère";
pub const TECH_LEAD: &str = "Plomb-acide";
pub const TECH_NIMH: &str = "Nickel-hydrure métallique";
pub const TECH_NICD: &str = "Nickel-cadmium";
pub const TECH_NIZN: &str = "Nickel-zinc";
pub const TECH_LIFE: &str = "Lithium-fer-phosphate";
pub const TECH_UNKNOWN: &str = "Non communiquée";

pub const RAW_STATE_EMPTY: &str = "Vide";
pub const RAW_STATE_PAUSED: &str = "Charge en pause";
pub const RAW_STATE_UNKNOWN: &str = "Inconnu";

// --- Résumé copié ---
pub fn summary_header(date: &str) -> String {
    format!("{APP_NAME} — analyse du {date}")
}

pub fn summary_health(health: Option<f32>, grade: Option<&str>) -> String {
    match (health, grade) {
        (Some(h), Some(g)) => format!("Santé : {} % ({g})", h.round()),
        _ => format!("Santé : non disponible ({})", NO_DESIGN.to_lowercase()),
    }
}

pub fn summary_capacity(full: f32, design: Option<f32>, cycles: Option<u32>) -> String {
    let cap = match design {
        Some(d) => format!("Capacité : {} / {} Wh", full.round(), d.round()),
        None => format!("Capacité : {} Wh", full.round()),
    };
    match cycles {
        Some(c) => format!("{cap} · {c} cycles"),
        None => cap,
    }
}

pub fn summary_runtime(office: &str, web: &str) -> String {
    format!("Autonomie estimée : {office} en bureautique, {web} en web")
}

pub fn summary_advice(advice: &str) -> String {
    // « Conseil : activez la limite… » : première lettre en minuscule.
    let mut chars = advice.chars();
    let body = match chars.next() {
        Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    };
    format!("Conseil : {body}")
}
