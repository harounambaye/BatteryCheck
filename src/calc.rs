//! Règles de calcul : santé, verdict, autonomies, projection, conseils, résumé.
//!
//! Ce module ne dépend ni de l'interface ni du système : il se teste seul.

use crate::texts;

/// Consommations moyennes retenues par usage (en watts), pour un portable courant.
pub const USAGE_WATTS: [(Usage, f32); 4] = [
    (Usage::Office, 7.0),
    (Usage::Web, 10.0),
    (Usage::Multitask, 20.0),
    (Usage::Gaming, 40.0),
];

/// Durée de vie de référence d'une batterie, en cycles (indicatif).
pub const REFERENCE_CYCLES: u32 = 500;
/// Nombre minimal de mesures pour une projection.
pub const PROJECTION_MIN_POINTS: usize = 3;
/// Étendue minimale de l'historique pour une projection (jours).
pub const PROJECTION_MIN_DAYS: f64 = 30.0;
const DAYS_PER_MONTH: f64 = 30.44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerState {
    Charging,
    Discharging,
    Full,
    Unknown,
}

impl PowerState {
    /// Vrai si l'ordinateur est branché sur secteur.
    pub fn is_plugged(self) -> bool {
        !matches!(self, PowerState::Discharging)
    }

    pub fn label(self) -> &'static str {
        match self {
            PowerState::Charging => texts::STATE_CHARGING,
            PowerState::Discharging => texts::STATE_DISCHARGING,
            PowerState::Full => texts::STATE_FULL,
            PowerState::Unknown => texts::STATE_PLUGGED,
        }
    }
}

/// Valeurs lues sur la batterie (déjà additionnées s'il y en a plusieurs).
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub energy_wh: f32,
    pub full_wh: f32,
    pub design_wh: Option<f32>,
    pub soc_pct: f32,
    pub rate_w: f32,
    pub state: PowerState,
    pub cycles: Option<u32>,
    pub temperature_c: Option<f32>,
}

/// Une mesure passée, réduite à ce qui sert aux calculs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryPoint {
    /// Date de la mesure, en jours (origine quelconque).
    pub day: f64,
    pub health: Option<f32>,
    pub soc_pct: f32,
    pub plugged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Excellent,
    Good,
    Fair,
    Weak,
    Replace,
}

impl Grade {
    pub fn from_health(health: f32) -> Grade {
        let h = health.round();
        if h >= 90.0 {
            Grade::Excellent
        } else if h >= 80.0 {
            Grade::Good
        } else if h >= 70.0 {
            Grade::Fair
        } else if h >= 60.0 {
            Grade::Weak
        } else {
            Grade::Replace
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Grade::Excellent => texts::GRADE_EXCELLENT,
            Grade::Good => texts::GRADE_GOOD,
            Grade::Fair => texts::GRADE_FAIR,
            Grade::Weak => texts::GRADE_WEAK,
            Grade::Replace => texts::GRADE_REPLACE,
        }
    }

    pub fn phrase(self) -> &'static str {
        match self {
            Grade::Excellent => texts::PHRASE_EXCELLENT,
            Grade::Good => texts::PHRASE_GOOD,
            Grade::Fair => texts::PHRASE_FAIR,
            Grade::Weak => texts::PHRASE_WEAK,
            Grade::Replace => texts::PHRASE_REPLACE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usage {
    Office,
    Web,
    Multitask,
    Gaming,
}

impl Usage {
    pub fn label(self) -> &'static str {
        match self {
            Usage::Office => texts::USAGE_OFFICE,
            Usage::Web => texts::USAGE_WEB,
            Usage::Multitask => texts::USAGE_MULTI,
            Usage::Gaming => texts::USAGE_GAME,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UsageRuntime {
    pub usage: Usage,
    pub watts: f32,
    /// Autonomie batterie neuve (minutes), absente sans capacité d'origine.
    pub new_min: Option<u32>,
    /// Autonomie aujourd'hui (minutes).
    pub today_min: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    /// Moins de 3 mesures ou moins de 30 jours d'historique.
    NotEnoughData,
    /// Perte nulle ou négative.
    Stable,
    Declining {
        loss_per_month: f32,
        /// Mois avant 80 % (absent si déjà en dessous).
        months_to_80: Option<f32>,
        /// Mois avant 60 % (absent si déjà en dessous).
        months_to_60: Option<f32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advice {
    ComparePrice,
    FastWear,
    ChargeLimit,
    Heat,
    EndOfLife,
    AllGood,
}

impl Advice {
    pub fn text(self) -> &'static str {
        match self {
            Advice::ComparePrice => texts::ADVICE_PRICE,
            Advice::FastWear => texts::ADVICE_FAST_WEAR,
            Advice::ChargeLimit => texts::ADVICE_CHARGE_LIMIT,
            Advice::Heat => texts::ADVICE_HEAT,
            Advice::EndOfLife => texts::ADVICE_CYCLES,
            Advice::AllGood => texts::ADVICE_ALL_GOOD,
        }
    }

    pub fn is_positive(self) -> bool {
        self == Advice::AllGood
    }
}

/// Résultat complet d'une analyse.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    pub health: Option<f32>,
    pub grade: Option<Grade>,
    pub runtimes: Vec<UsageRuntime>,
    pub current_rate_min: Option<u32>,
    pub cycles_pct: Option<u32>,
    pub projection: Projection,
    pub advice: Vec<Advice>,
}

impl Analysis {
    pub fn runtime(&self, usage: Usage) -> Option<&UsageRuntime> {
        self.runtimes.iter().find(|r| r.usage == usage)
    }
}

// ---------------------------------------------------------------------------
// Calculs élémentaires
// ---------------------------------------------------------------------------

/// Santé en %, plafonnée à 100. `None` si la capacité d'origine est inconnue.
pub fn health(full_wh: f32, design_wh: Option<f32>) -> Option<f32> {
    let design = design_wh.filter(|d| d.is_finite() && *d > 0.0)?;
    if !full_wh.is_finite() || full_wh < 0.0 {
        return None;
    }
    Some((full_wh / design * 100.0).min(100.0))
}

/// Autonomie en minutes, arrondie à 5 minutes.
pub fn runtime_minutes(capacity_wh: f32, watts: f32) -> Option<u32> {
    if !(capacity_wh.is_finite() && watts.is_finite()) || capacity_wh <= 0.0 || watts <= 0.0 {
        return None;
    }
    let minutes = f64::from(capacity_wh) / f64::from(watts) * 60.0;
    Some(((minutes / 5.0).round() * 5.0) as u32)
}

/// Part de la durée de vie de référence consommée, en %.
pub fn cycles_percent(cycles: u32) -> u32 {
    ((cycles as f64) / (REFERENCE_CYCLES as f64) * 100.0).round() as u32
}

/// Régression linéaire de la santé dans le temps.
pub fn projection(points: &[HistoryPoint]) -> Projection {
    let pts: Vec<(f64, f64)> = points
        .iter()
        .filter_map(|p| p.health.map(|h| (p.day, f64::from(h))))
        .collect();
    if pts.len() < PROJECTION_MIN_POINTS {
        return Projection::NotEnoughData;
    }
    let (min_d, max_d) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), (d, _)| {
        (lo.min(*d), hi.max(*d))
    });
    if max_d - min_d < PROJECTION_MIN_DAYS {
        return Projection::NotEnoughData;
    }

    let n = pts.len() as f64;
    let mean_x = pts.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_y = pts.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (x, y) in &pts {
        num += (x - mean_x) * (y - mean_y);
        den += (x - mean_x).powi(2);
    }
    if den <= f64::EPSILON {
        return Projection::NotEnoughData;
    }
    let loss_per_month = -(num / den) * DAYS_PER_MONTH;
    if loss_per_month <= 1e-6 {
        return Projection::Stable;
    }

    // Santé actuelle = mesure la plus récente.
    let current = pts
        .iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|p| p.1)
        .unwrap_or(mean_y);
    let months_to = |threshold: f64| {
        (current > threshold).then(|| ((current - threshold) / loss_per_month) as f32)
    };
    Projection::Declining {
        loss_per_month: loss_per_month as f32,
        months_to_80: months_to(80.0),
        months_to_60: months_to(60.0),
    }
}

/// Conseils, dans l'ordre du cahier des charges, 3 au plus.
///
/// `history` contient toutes les mesures, la mesure courante comprise, de la plus ancienne à la plus récente.
pub fn advice(
    snap: &Snapshot,
    health: Option<f32>,
    projection: &Projection,
    history: &[HistoryPoint],
) -> Vec<Advice> {
    let mut out = Vec::new();

    if health.is_some_and(|h| h.round() < 70.0) {
        out.push(Advice::ComparePrice);
    }
    if let Projection::Declining { loss_per_month, .. } = projection
        && *loss_per_month > 1.0
    {
        out.push(Advice::FastWear);
    }
    if history.len() >= 3
        && history[history.len() - 3..]
            .iter()
            .all(|p| p.plugged && p.soc_pct >= 95.0)
    {
        out.push(Advice::ChargeLimit);
    }
    if snap.temperature_c.is_some_and(|t| t > 40.0) {
        out.push(Advice::Heat);
    }
    if snap
        .cycles
        .is_some_and(|c| f64::from(c) > f64::from(REFERENCE_CYCLES) * 0.8)
    {
        out.push(Advice::EndOfLife);
    }

    out.truncate(3);
    if out.is_empty() {
        out.push(Advice::AllGood);
    }
    out
}

/// Analyse complète d'une mesure, avec l'historique (mesure courante incluse).
pub fn analyze(snap: &Snapshot, history: &[HistoryPoint]) -> Analysis {
    let health = health(snap.full_wh, snap.design_wh);
    let grade = health.map(Grade::from_health);

    let runtimes = USAGE_WATTS
        .iter()
        .map(|&(usage, watts)| UsageRuntime {
            usage,
            watts,
            new_min: snap
                .design_wh
                .filter(|_| health.is_some())
                .and_then(|d| runtime_minutes(d, watts)),
            today_min: runtime_minutes(snap.full_wh, watts).unwrap_or(0),
        })
        .collect();

    let current_rate_min = if snap.state == PowerState::Discharging {
        runtime_minutes(snap.energy_wh, snap.rate_w)
    } else {
        None
    };

    let projection = projection(history);
    let advice = advice(snap, health, &projection, history);

    Analysis {
        health,
        grade,
        runtimes,
        current_rate_min,
        cycles_pct: snap.cycles.map(cycles_percent),
        projection,
        advice,
    }
}

/// Résumé de 5 lignes à copier dans le presse-papiers.
pub fn summary(date: &str, snap: &Snapshot, a: &Analysis) -> String {
    let fmt = |u: Usage| {
        a.runtime(u)
            .map(|r| texts::format_duration(r.today_min))
            .unwrap_or_default()
    };
    let design = snap.design_wh.filter(|_| a.health.is_some());
    [
        texts::summary_header(date),
        texts::summary_health(a.health, a.grade.map(Grade::label)),
        texts::summary_capacity(snap.full_wh, design, snap.cycles),
        texts::summary_runtime(&fmt(Usage::Office), &fmt(Usage::Web)),
        texts::summary_advice(a.advice.first().copied().unwrap_or(Advice::AllGood).text()),
    ]
    .join("\n")
}

// ---------------------------------------------------------------------------
// Dates (sans dépendance externe)
// ---------------------------------------------------------------------------

/// Convertit un horodatage Unix (secondes) en (année, mois, jour), calendrier civil.
pub fn civil_date(unix_secs: i64) -> (i64, u32, u32) {
    let days = unix_secs.div_euclid(86_400);
    // Algorithme de Howard Hinnant (days_from_civil inversé).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// Date au format JJ/MM/AAAA.
pub fn format_date(unix_secs: i64) -> String {
    let (y, m, d) = civil_date(unix_secs);
    format!("{d:02}/{m:02}/{y}")
}

/// Heure au format HH:MM.
pub fn format_time(unix_secs: i64) -> String {
    let s = unix_secs.rem_euclid(86_400);
    format!("{:02}:{:02}", s / 3600, (s % 3600) / 60)
}

/// Date courte au format JJ/MM.
pub fn format_date_short(unix_secs: i64) -> String {
    let (_, m, d) = civil_date(unix_secs);
    format!("{d:02}/{m:02}")
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(full: f32, design: Option<f32>) -> Snapshot {
        Snapshot {
            energy_wh: full * 0.5,
            full_wh: full,
            design_wh: design,
            soc_pct: 50.0,
            rate_w: 10.0,
            state: PowerState::Discharging,
            cycles: None,
            temperature_c: None,
        }
    }

    fn point(day: f64, health: f32) -> HistoryPoint {
        HistoryPoint {
            day,
            health: Some(health),
            soc_pct: 50.0,
            plugged: false,
        }
    }

    #[test]
    fn sante_exemple_du_cahier() {
        assert_eq!(health(41.0, Some(50.0)).unwrap().round(), 82.0);
    }

    #[test]
    fn sante_plafonnee_a_100() {
        assert_eq!(health(52.0, Some(50.0)), Some(100.0));
        assert_eq!(Grade::from_health(100.0), Grade::Excellent);
    }

    #[test]
    fn sante_sans_capacite_origine() {
        assert_eq!(health(41.0, None), None);
        assert_eq!(health(41.0, Some(0.0)), None);
    }

    #[test]
    fn verdict_par_tranche() {
        assert_eq!(Grade::from_health(95.0), Grade::Excellent);
        assert_eq!(Grade::from_health(90.0), Grade::Excellent);
        assert_eq!(Grade::from_health(89.0), Grade::Good);
        assert_eq!(Grade::from_health(80.0), Grade::Good);
        assert_eq!(Grade::from_health(79.0), Grade::Fair);
        assert_eq!(Grade::from_health(70.0), Grade::Fair);
        assert_eq!(Grade::from_health(69.0), Grade::Weak);
        assert_eq!(Grade::from_health(60.0), Grade::Weak);
        assert_eq!(Grade::from_health(59.0), Grade::Replace);
        // La note suit le pourcentage affiché (arrondi).
        assert_eq!(Grade::from_health(89.6), Grade::Excellent);
    }

    #[test]
    fn autonomies_du_tableau() {
        // Usage, neuve (50 Wh), aujourd'hui (41 Wh), en minutes.
        let expected = [
            (7.0, 430, 350),  // 7 h 10 / 5 h 50
            (10.0, 300, 245), // 5 h 00 / 4 h 05
            (20.0, 150, 125), // 2 h 30 / 2 h 05
            (40.0, 75, 60),   // 1 h 15 / 1 h 00
        ];
        for (watts, new, today) in expected {
            assert_eq!(runtime_minutes(50.0, watts), Some(new), "neuve à {watts} W");
            assert_eq!(
                runtime_minutes(41.0, watts),
                Some(today),
                "aujourd'hui à {watts} W"
            );
        }
    }

    #[test]
    fn format_des_durees() {
        assert_eq!(texts::format_duration(430), "7 h 10");
        assert_eq!(texts::format_duration(300), "5 h 00");
        assert_eq!(texts::format_duration(245), "4 h 05");
        assert_eq!(texts::format_duration(45), "45 min");
        assert_eq!(texts::format_duration_approx(245), "4 h");
        assert_eq!(texts::format_duration_approx(270), "4 h 30");
    }

    #[test]
    fn autonomie_au_rythme_actuel() {
        let mut s = snap(41.0, Some(50.0));
        s.energy_wh = 20.0;
        s.rate_w = 8.0;
        assert_eq!(analyze(&s, &[]).current_rate_min, Some(150));
        // Consommation nulle : ligne masquée.
        s.rate_w = 0.0;
        assert_eq!(analyze(&s, &[]).current_rate_min, None);
        // Branché : ligne masquée.
        s.rate_w = 8.0;
        s.state = PowerState::Charging;
        assert_eq!(analyze(&s, &[]).current_rate_min, None);
    }

    #[test]
    fn sans_capacite_origine_pas_d_autonomie_neuve() {
        let a = analyze(&snap(41.0, None), &[]);
        assert_eq!(a.health, None);
        assert_eq!(a.grade, None);
        assert!(
            a.runtimes
                .iter()
                .all(|r| r.new_min.is_none() && r.today_min > 0)
        );
    }

    #[test]
    fn cycles_reference() {
        assert_eq!(cycles_percent(312), 62);
        assert_eq!(cycles_percent(500), 100);
    }

    #[test]
    fn projection_donnees_insuffisantes() {
        assert_eq!(
            projection(&[point(0.0, 90.0), point(60.0, 88.0)]),
            Projection::NotEnoughData
        );
        assert_eq!(
            projection(&[point(0.0, 90.0), point(10.0, 89.0), point(20.0, 88.0)]),
            Projection::NotEnoughData
        );
    }

    #[test]
    fn projection_stable() {
        let pts = [point(0.0, 85.0), point(30.0, 85.0), point(60.0, 86.0)];
        assert_eq!(projection(&pts), Projection::Stable);
    }

    #[test]
    fn projection_lineaire() {
        // Perte de 2 points par mois, santé actuelle 82 %.
        let m = DAYS_PER_MONTH;
        let pts = [point(0.0, 86.0), point(m, 84.0), point(2.0 * m, 82.0)];
        match projection(&pts) {
            Projection::Declining {
                loss_per_month,
                months_to_80,
                months_to_60,
            } => {
                assert!((loss_per_month - 2.0).abs() < 1e-3);
                assert!((months_to_80.unwrap() - 1.0).abs() < 1e-3);
                assert!((months_to_60.unwrap() - 11.0).abs() < 1e-3);
            }
            other => panic!("projection inattendue : {other:?}"),
        }
    }

    #[test]
    fn projection_sous_le_seuil() {
        let m = DAYS_PER_MONTH;
        let pts = [point(0.0, 78.0), point(m, 76.0), point(2.0 * m, 74.0)];
        match projection(&pts) {
            Projection::Declining {
                months_to_80,
                months_to_60,
                ..
            } => {
                assert_eq!(months_to_80, None);
                assert!(months_to_60.is_some());
            }
            other => panic!("projection inattendue : {other:?}"),
        }
    }

    #[test]
    fn conseil_tout_va_bien() {
        let s = snap(48.0, Some(50.0));
        let a = analyze(&s, &[]);
        assert_eq!(a.advice, vec![Advice::AllGood]);
    }

    #[test]
    fn conseils_dans_l_ordre_et_limites_a_trois() {
        let mut s = snap(30.0, Some(50.0)); // 60 % → ComparePrice
        s.temperature_c = Some(45.0);
        s.cycles = Some(450);
        s.soc_pct = 100.0;
        s.state = PowerState::Full;
        let m = DAYS_PER_MONTH;
        let hist: Vec<HistoryPoint> = [70.0, 66.0, 60.0]
            .iter()
            .enumerate()
            .map(|(i, h)| HistoryPoint {
                day: i as f64 * m,
                health: Some(*h),
                soc_pct: 100.0,
                plugged: true,
            })
            .collect();
        let a = analyze(&s, &hist);
        assert_eq!(
            a.advice,
            vec![Advice::ComparePrice, Advice::FastWear, Advice::ChargeLimit]
        );
    }

    #[test]
    fn conseils_ignores_sans_donnee() {
        let s = snap(48.0, Some(50.0)); // pas de cycles, pas de température
        let a = analyze(&s, &[]);
        assert!(!a.advice.contains(&Advice::Heat));
        assert!(!a.advice.contains(&Advice::EndOfLife));
    }

    #[test]
    fn conseil_limite_de_charge() {
        let s = snap(48.0, Some(50.0));
        let plugged = |day| HistoryPoint {
            day,
            health: Some(96.0),
            soc_pct: 98.0,
            plugged: true,
        };
        let hist = [plugged(0.0), plugged(1.0), plugged(2.0)];
        assert_eq!(analyze(&s, &hist).advice, vec![Advice::ChargeLimit]);
        let hist = [plugged(0.0), plugged(1.0)];
        assert_eq!(analyze(&s, &hist).advice, vec![Advice::AllGood]);
    }

    #[test]
    fn resume_exemple_du_cahier() {
        let mut s = snap(41.0, Some(50.0));
        s.cycles = Some(312);
        s.state = PowerState::Full;
        s.soc_pct = 100.0;
        let plugged = |day| HistoryPoint {
            day,
            health: Some(82.0),
            soc_pct: 100.0,
            plugged: true,
        };
        let a = analyze(&s, &[plugged(0.0), plugged(1.0), plugged(2.0)]);
        let text = summary("11/12/2026", &s, &a);
        assert_eq!(
            text,
            "BatteryCheck — analyse du 11/12/2026\n\
             Santé : 82 % (Bonne)\n\
             Capacité : 41 / 50 Wh · 312 cycles\n\
             Autonomie estimée : 5 h 50 en bureautique, 4 h 05 en web\n\
             Conseil : activez la limite de charge à 80 % dans l'outil du fabricant."
        );
        assert_eq!(text.lines().count(), 5);
    }

    #[test]
    fn dates() {
        assert_eq!(format_date(0), "01/01/1970");
        assert_eq!(format_date(1_796_947_200), "11/12/2026");
        assert_eq!(format_date(951_782_400), "29/02/2000");
        assert_eq!(format_date_short(1_796_947_200), "11/12");
        assert_eq!(format_time(1_796_947_200 + 18 * 3600 + 7 * 60), "18:07");
    }
}
