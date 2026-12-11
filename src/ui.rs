//! Composants visuels : palette, boutons, jauge, cartes, barres d'autonomie, courbe.

use crate::battery::BatteryDetail;
use crate::calc::{self, Advice, Analysis, Grade, Projection, Snapshot, Usage};
use crate::history::{self, Measure};
use crate::texts as t;
use eframe::egui;
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Margin, Pos2, Rect,
    Response, RichText, Sense, Shadow, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use egui_plot::{HLine, Line, LineStyle, Plot, PlotPoints, Points};
use std::f32::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// Palette et typographie
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub track: Color32,
    pub accent: Color32,
    /// Dégradé des boutons principaux (début → fin).
    pub grad_a: Color32,
    pub grad_b: Color32,
    pub green: Color32,
    pub yellow: Color32,
    pub orange: Color32,
    pub red: Color32,
}

impl Palette {
    pub fn of(dark: bool) -> Palette {
        if dark {
            Palette {
                dark,
                bg: Color32::from_rgb(0x11, 0x13, 0x18),
                card: Color32::from_rgb(0x1B, 0x1E, 0x26),
                border: Color32::from_rgb(0x2A, 0x2E, 0x38),
                text: Color32::from_rgb(0xEC, 0xEE, 0xF2),
                muted: Color32::from_rgb(0x9A, 0xA1, 0xAE),
                track: Color32::from_rgb(0x2C, 0x31, 0x3C),
                accent: Color32::from_rgb(0x8B, 0x93, 0xFF),
                grad_a: Color32::from_rgb(0x63, 0x66, 0xF1),
                grad_b: Color32::from_rgb(0x8B, 0x5C, 0xF6),
                green: Color32::from_rgb(0x3D, 0xD6, 0x8C),
                yellow: Color32::from_rgb(0xF5, 0xC5, 0x42),
                orange: Color32::from_rgb(0xFF, 0x96, 0x4A),
                red: Color32::from_rgb(0xFF, 0x6B, 0x6B),
            }
        } else {
            Palette {
                dark,
                bg: Color32::from_rgb(0xF4, 0xF5, 0xF8),
                card: Color32::WHITE,
                border: Color32::from_rgb(0xE4, 0xE7, 0xEC),
                text: Color32::from_rgb(0x16, 0x1A, 0x22),
                muted: Color32::from_rgb(0x67, 0x6F, 0x7E),
                track: Color32::from_rgb(0xE9, 0xEC, 0xF1),
                accent: Color32::from_rgb(0x4F, 0x46, 0xE5),
                grad_a: Color32::from_rgb(0x4F, 0x46, 0xE5),
                grad_b: Color32::from_rgb(0x7C, 0x3A, 0xED),
                green: Color32::from_rgb(0x16, 0x9B, 0x62),
                yellow: Color32::from_rgb(0xC9, 0x8E, 0x00),
                orange: Color32::from_rgb(0xE5, 0x6A, 0x12),
                red: Color32::from_rgb(0xDC, 0x3B, 0x3B),
            }
        }
    }

    pub fn grade(&self, g: Grade) -> Color32 {
        match g {
            Grade::Excellent | Grade::Good => self.green,
            Grade::Fair => self.yellow,
            Grade::Weak => self.orange,
            Grade::Replace => self.red,
        }
    }

    pub fn grade_opt(&self, g: Option<Grade>) -> Color32 {
        g.map_or(self.muted, |g| self.grade(g))
    }

    /// Fond teinté discret d'une couleur.
    pub fn tint(&self, c: Color32) -> Color32 {
        let a = if self.dark { 46 } else { 28 };
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
    }
}

pub const BOLD: &str = "bold";

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// ---------------------------------------------------------------------------
// Briques de base
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
}

/// Bouton arrondi avec survol animé.
pub fn button(ui: &mut Ui, pal: &Palette, text: &str, size: Vec2, kind: Kind) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let pressed = resp.is_pointer_button_down_on();

    if ui.is_rect_visible(rect) {
        let radius = (size.y / 2.0).min(14.0);
        let painter = ui.painter();
        let rect = if pressed { rect.shrink(1.0) } else { rect };
        let text_color = match kind {
            Kind::Primary => {
                // Ombre colorée douce, puis dégradé indigo → violet.
                let glow = Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(
                        pal.grad_a.r(),
                        pal.grad_a.g(),
                        pal.grad_a.b(),
                        (50.0 + 40.0 * hover) as u8,
                    ),
                };
                painter.add(glow.as_shape(rect, CornerRadius::same(radius as u8)));
                let lift = 0.10 * hover;
                gradient_rect(
                    painter,
                    rect,
                    radius,
                    lerp_color(pal.grad_a, Color32::WHITE, lift),
                    lerp_color(pal.grad_b, Color32::WHITE, lift),
                );
                Color32::WHITE
            }
            Kind::Secondary => {
                painter.rect(
                    rect,
                    CornerRadius::same(radius as u8),
                    lerp_color(pal.card, pal.track, hover),
                    Stroke::new(1.0, pal.border),
                    StrokeKind::Inside,
                );
                pal.text
            }
        };
        if resp.has_focus() {
            painter.rect_stroke(
                rect.expand(2.0),
                CornerRadius::same(radius as u8 + 2),
                Stroke::new(2.0, pal.accent),
                StrokeKind::Outside,
            );
        }
        let font = bold(if size.y >= 48.0 { 16.0 } else { 14.0 });
        painter.text(rect.center(), Align2::CENTER_CENTER, text, font, text_color);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Rectangle arrondi rempli d'un dégradé horizontal `a` → `b`.
fn gradient_rect(painter: &egui::Painter, rect: Rect, radius: f32, a: Color32, b: Color32) {
    // Fond uni anticrénelé (bords nets), puis maillage en dégradé légèrement en retrait.
    let mid = lerp_color(a, b, 0.5);
    painter.rect_filled(rect, CornerRadius::same(radius as u8), mid);
    let inner = rect.shrink(0.75);
    let r = (radius - 0.75).max(0.0);
    let mut outline = Vec::new();
    let corners = [
        (pos2(inner.right() - r, inner.top() + r), -PI / 2.0),
        (pos2(inner.right() - r, inner.bottom() - r), 0.0),
        (pos2(inner.left() + r, inner.bottom() - r), PI / 2.0),
        (pos2(inner.left() + r, inner.top() + r), PI),
    ];
    for (c, start) in corners {
        for i in 0..=8 {
            let ang = start + (PI / 2.0) * i as f32 / 8.0;
            outline.push(c + r * vec2(ang.cos(), ang.sin()));
        }
    }
    let color_at = |p: Pos2| lerp_color(a, b, ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0));
    let mut mesh = egui::epaint::Mesh::default();
    mesh.colored_vertex(inner.center(), color_at(inner.center()));
    for p in &outline {
        mesh.colored_vertex(*p, color_at(*p));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    painter.add(Shape::mesh(mesh));
}

/// Bouton discret rouge, pour « Effacer l'historique ». `armed` : attend confirmation.
pub fn danger_button(ui: &mut Ui, pal: &Palette, text: &str, armed: bool) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(13.5), pal.red);
    let size = galley.size() + vec2(22.0, 14.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let base = if armed {
        pal.tint(pal.red)
    } else {
        Color32::TRANSPARENT
    };
    let fill = lerp_color(base, pal.tint(pal.red), hover);
    ui.painter().rect(
        rect,
        8,
        fill,
        Stroke::new(1.0, pal.red.gamma_multiply(if armed { 0.8 } else { 0.35 })),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, pal.red);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Bouton discret (texte seul), pour « Retour ».
pub fn link_button(ui: &mut Ui, pal: &Palette, text: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(14.0), pal.accent);
    let size = galley.size() + vec2(16.0, 12.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    let fill = lerp_color(Color32::TRANSPARENT, pal.tint(pal.accent), hover);
    ui.painter().rect_filled(rect, 8, fill);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, pal.accent);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn card_frame(pal: &Palette) -> Frame {
    Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(16)
        .inner_margin(Margin::same(18))
        .shadow(if pal.dark {
            Shadow::NONE
        } else {
            Shadow {
                offset: [0, 2],
                blur: 10,
                spread: 0,
                color: Color32::from_black_alpha(10),
            }
        })
}

pub fn card<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame(pal)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn section_title(ui: &mut Ui, pal: &Palette, text: &str) {
    ui.label(RichText::new(text).font(bold(15.0)).color(pal.text));
    ui.add_space(6.0);
}

fn muted(ui: &mut Ui, pal: &Palette, text: impl Into<String>, size: f32) -> Response {
    ui.label(
        RichText::new(text.into())
            .font(regular(size))
            .color(pal.muted),
    )
}

/// Pastille colorée « ● Bonne » : la couleur est toujours accompagnée d'un mot.
pub fn pill(ui: &mut Ui, pal: &Palette, text: &str, color: Color32) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), bold(13.0), color);
    let size = vec2(galley.size().x + 30.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 13, pal.tint(color));
    p.circle_filled(pos2(rect.left() + 13.0, rect.center().y), 4.0, color);
    p.galley(
        pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    resp
}

// ---------------------------------------------------------------------------
// Pictogramme batterie (accueil, cas particuliers)
// ---------------------------------------------------------------------------

pub fn battery_icon(
    ui: &mut Ui,
    pal: &Palette,
    size: Vec2,
    level: f32,
    color: Color32,
    slash: bool,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    let cap_w = size.x * 0.07;
    let body = Rect::from_min_max(rect.min, pos2(rect.max.x - cap_w - 2.0, rect.max.y));
    let stroke_w = (size.y * 0.07).max(2.5);
    let r = (size.y * 0.22) as u8;
    p.rect_stroke(
        body,
        r,
        Stroke::new(stroke_w, pal.muted.gamma_multiply(0.7)),
        StrokeKind::Inside,
    );
    let cap = Rect::from_center_size(
        pos2(body.max.x + cap_w / 2.0 + 2.0, body.center().y),
        vec2(cap_w, size.y * 0.36),
    );
    p.rect_filled(cap, 3, pal.muted.gamma_multiply(0.7));
    let inner = body.shrink(stroke_w + 4.0);
    if level > 0.0 {
        let fill = Rect::from_min_size(
            inner.min,
            vec2(inner.width() * level.clamp(0.0, 1.0), inner.height()),
        );
        p.rect_filled(fill, (r as f32 * 0.5) as u8, color);
    }
    if slash {
        p.line_segment(
            [
                pos2(body.left() + 6.0, body.bottom() + 4.0),
                pos2(body.right() - 6.0, body.top() - 4.0),
            ],
            Stroke::new(stroke_w, pal.muted),
        );
    }
}

// ---------------------------------------------------------------------------
// Zone 1 : verdict
// ---------------------------------------------------------------------------

fn arc_points(center: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let n = (((to - from).abs() / TAU) * 96.0).ceil().max(2.0) as usize;
    (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            center + radius * vec2(a.cos(), a.sin())
        })
        .collect()
}

/// Jauge circulaire de santé, remplie progressivement (`progress` de 0 à 1).
pub fn gauge(ui: &mut Ui, pal: &Palette, health: Option<f32>, color: Color32, progress: f32) {
    let size = 136.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let label = health.map_or_else(|| "—".to_owned(), |h| format!("{} %", h.round()));
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Meter,
            true,
            format!("{} {label}", t::HEALTH_LABEL),
        )
    });
    let p = ui.painter();
    let c = rect.center();
    let width = 13.0;
    let radius = size / 2.0 - width / 2.0 - 1.0;
    p.circle_stroke(c, radius, Stroke::new(width, pal.track));

    if let Some(h) = health {
        let frac = (h / 100.0).clamp(0.0, 1.0) * progress;
        if frac > 0.001 {
            let start = -PI / 2.0;
            let end = start + TAU * frac;
            let pts = arc_points(c, radius, start, end);
            p.circle_filled(pts[0], width / 2.0, color);
            p.circle_filled(*pts.last().unwrap(), width / 2.0, color);
            p.add(Shape::line(pts, Stroke::new(width, color)));
        }
        let shown = (h * progress).round();
        p.text(
            c - vec2(0.0, 6.0),
            Align2::CENTER_CENTER,
            format!("{shown} %"),
            bold(30.0),
            pal.text,
        );
        p.text(
            c + vec2(0.0, 22.0),
            Align2::CENTER_CENTER,
            t::HEALTH_LABEL,
            regular(13.0),
            pal.muted,
        );
    } else {
        p.text(c, Align2::CENTER_CENTER, "?", bold(34.0), pal.muted);
    }
}

pub fn verdict(ui: &mut Ui, pal: &Palette, a: &Analysis, progress: f32) {
    let color = pal.grade_opt(a.grade);
    card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            gauge(ui, pal, a.health, color, progress);
            ui.add_space(18.0);
            ui.vertical(|ui| {
                ui.add_space(14.0);
                match a.grade {
                    Some(g) => {
                        pill(ui, pal, g.label(), color);
                        ui.add_space(6.0);
                        ui.label(RichText::new(g.phrase()).font(bold(20.0)).color(pal.text));
                        if let Some(web) = a.runtime(Usage::Web) {
                            ui.add_space(2.0);
                            muted(
                                ui,
                                pal,
                                t::expect_web(&t::format_duration_approx(web.today_min)),
                                14.0,
                            );
                        }
                    }
                    None => {
                        ui.label(RichText::new(t::NO_DESIGN).font(bold(17.0)).color(pal.text));
                        ui.add_space(2.0);
                        muted(ui, pal, t::NO_DESIGN_SUB, 14.0);
                    }
                }
            });
        });
    });
}

// ---------------------------------------------------------------------------
// Zone 2 : chiffres clés
// ---------------------------------------------------------------------------

struct KeyCard {
    title: &'static str,
    value: String,
    sub: String,
    tooltip: Option<String>,
}

fn key_card(ui: &mut Ui, pal: &Palette, k: &KeyCard) {
    let resp = Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(14)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(78.0);
            // Mise en page non justifiée : évite l'étirement des lettres.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                muted(ui, pal, k.title, 12.5);
                let size = if k.value.chars().count() > 9 {
                    15.0
                } else {
                    21.0
                };
                ui.label(RichText::new(&k.value).font(bold(size)).color(pal.text));
                if !k.sub.is_empty() {
                    muted(ui, pal, &k.sub, 12.0);
                }
            });
        })
        .response;
    if let Some(tip) = &k.tooltip {
        resp.on_hover_text(tip);
    }
}

pub fn key_cards(ui: &mut Ui, pal: &Palette, snap: &Snapshot, a: &Analysis) {
    let design = snap.design_wh.filter(|_| a.health.is_some());
    let cards = [
        KeyCard {
            title: t::CARD_CAPACITY,
            value: format!("{} Wh", snap.full_wh.round()),
            sub: t::capacity_sub(design),
            tooltip: None,
        },
        match (snap.cycles, a.cycles_pct) {
            (Some(c), Some(pct)) => KeyCard {
                title: t::CARD_CYCLES,
                value: c.to_string(),
                sub: t::cycles_sub(pct),
                tooltip: Some(t::cycles_tooltip(c, pct, calc::REFERENCE_CYCLES)),
            },
            _ => KeyCard {
                title: t::CARD_CYCLES,
                value: t::NOT_PROVIDED.to_owned(),
                sub: String::new(),
                tooltip: None,
            },
        },
        KeyCard {
            title: t::CARD_RUNTIME,
            value: a.runtime(Usage::Web).map_or_else(
                || t::DET_UNKNOWN.to_owned(),
                |r| t::format_duration(r.today_min),
            ),
            sub: t::CARD_RUNTIME_SUB.to_owned(),
            tooltip: None,
        },
        KeyCard {
            title: t::CARD_NOW,
            value: format!("{} %", snap.soc_pct.round()),
            sub: snap.state.label().to_owned(),
            tooltip: None,
        },
    ];

    ui.spacing_mut().item_spacing.x = 10.0;
    if ui.available_width() >= 470.0 {
        ui.columns_const::<4, _>(|cols| {
            for (col, k) in cols.iter_mut().zip(&cards) {
                key_card(col, pal, k);
            }
        });
    } else {
        for pair in cards.chunks(2) {
            ui.columns_const::<2, _>(|cols| {
                for (col, k) in cols.iter_mut().zip(pair) {
                    key_card(col, pal, k);
                }
            });
        }
    }
    if a.cycles_pct.is_some() {
        ui.add_space(2.0);
        ui.label(
            RichText::new(format!(
                "{} : {} cycles, {}",
                t::CARD_CYCLES,
                calc::REFERENCE_CYCLES,
                t::REFERENCE_NOTE
            ))
            .font(regular(11.5))
            .color(pal.muted),
        );
    }
}

// ---------------------------------------------------------------------------
// Zone 3 : autonomie par usage
// ---------------------------------------------------------------------------

fn legend_dot(ui: &mut Ui, pal: &Palette, color: Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_center_size(r.center(), vec2(12.0, 6.0)),
        3,
        color,
    );
    muted(ui, pal, text, 12.5);
}

pub fn runtimes(ui: &mut Ui, pal: &Palette, a: &Analysis, progress: f32) {
    card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t::SECTION_RUNTIME)
                    .font(bold(15.0))
                    .color(pal.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                legend_dot(ui, pal, pal.accent, t::LEGEND_TODAY);
                ui.add_space(10.0);
                if a.runtimes.iter().any(|r| r.new_min.is_some()) {
                    legend_dot(ui, pal, pal.track, t::LEGEND_NEW);
                }
            });
        });
        ui.add_space(10.0);

        let max = a
            .runtimes
            .iter()
            .map(|r| r.new_min.unwrap_or(r.today_min))
            .max()
            .unwrap_or(1)
            .max(1) as f32;

        for r in &a.runtimes {
            let (rect, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let today = t::format_duration(r.today_min);
            let new = r.new_min.map(t::format_duration);
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Label,
                    true,
                    format!("{} : {today}", r.usage.label()),
                )
            });
            let p = ui.painter();
            let label_w = (rect.width() * 0.34).clamp(110.0, 165.0);
            let value_w = 104.0;
            p.text(
                pos2(rect.left(), rect.center().y),
                Align2::LEFT_CENTER,
                r.usage.label(),
                regular(14.0),
                pal.text,
            );

            // Valeurs à droite : « 5 h 50 / 7 h 10 »
            let mut x = rect.right();
            if let Some(n) = &new {
                let g = p.text(
                    pos2(x, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("/ {n}"),
                    regular(12.5),
                    pal.muted,
                );
                x = g.left() - 5.0;
            }
            p.text(
                pos2(x, rect.center().y),
                Align2::RIGHT_CENTER,
                &today,
                bold(14.0),
                pal.text,
            );

            // Barres : neuve (fond) et aujourd'hui (couleur).
            let bar_l = rect.left() + label_w;
            let bar_r = (rect.right() - value_w).max(bar_l + 20.0);
            let full_w = bar_r - bar_l;
            let h = 8.0;
            let y = rect.center().y - h / 2.0;
            let width_for = |m: u32| (m as f32 / max * full_w).max(h);
            let new_w = r.new_min.map_or(full_w, width_for);
            p.rect_filled(
                Rect::from_min_size(pos2(bar_l, y), vec2(new_w, h)),
                4,
                pal.track,
            );
            let today_w = width_for(r.today_min) * progress;
            p.rect_filled(
                Rect::from_min_size(pos2(bar_l, y), vec2(today_w.max(h), h)),
                4,
                pal.accent,
            );
        }

        if let Some(m) = a.current_rate_min {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 18.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, pal.accent);
                ui.label(
                    RichText::new(t::at_current_rate(&t::format_duration(m)))
                        .font(regular(13.5))
                        .color(pal.text),
                );
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Zone 4 : historique et projection
// ---------------------------------------------------------------------------

pub fn health_plot(ui: &mut Ui, pal: &Palette, measures: &[Measure], height: f32, id: &str) {
    let pts: Vec<[f64; 2]> = measures
        .iter()
        .filter_map(|m| {
            m.health
                .map(|h| [history::local(m.timestamp) as f64 / 86_400.0, f64::from(h)])
        })
        .collect();
    let (min_x, max_x) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
        (lo.min(p[0]), hi.max(p[0]))
    });
    let pad = ((max_x - min_x) * 0.05).max(1.0);
    let min_y = pts.iter().map(|p| p[1]).fold(100.0_f64, f64::min);

    let line_color = pal.accent;
    let red = pal.red.gamma_multiply(0.7);
    let green = pal.green.gamma_multiply(0.7);
    Plot::new(id)
        .height(height)
        .allow_zoom(false)
        .allow_drag(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_x(false)
        .show_y(false)
        .show_background(false)
        .show_grid(egui::Vec2b::new(false, true))
        .grid_color(pal.border)
        .include_y(100.0)
        .include_y((min_y - 5.0).min(55.0))
        .include_x(min_x - pad)
        .include_x(max_x + pad)
        .y_axis_min_width(28.0)
        .x_axis_formatter(|m, _| calc::format_date_short((m.value * 86_400.0) as i64))
        .y_axis_formatter(|m, _| format!("{}", m.value.round()))
        .show(ui, |plot| {
            plot.hline(
                HLine::new(t::THRESHOLD_80, 80.0)
                    .color(green)
                    .width(1.2)
                    .style(LineStyle::dashed_loose()),
            );
            plot.hline(
                HLine::new(t::THRESHOLD_60, 60.0)
                    .color(red)
                    .width(1.2)
                    .style(LineStyle::dashed_loose()),
            );
            plot.line(
                Line::new(t::HEALTH_LABEL, PlotPoints::from(pts.clone()))
                    .color(line_color)
                    .width(2.5)
                    .fill(0.0)
                    .fill_alpha(0.08),
            );
            plot.points(
                Points::new(t::HEALTH_LABEL, PlotPoints::from(pts))
                    .color(line_color)
                    .radius(3.5),
            );
        });
}

pub fn projection_lines(a: &Analysis) -> Vec<String> {
    match a.projection {
        Projection::NotEnoughData => vec![t::PROJECTION_WAIT.to_owned()],
        Projection::Stable => vec![t::PROJECTION_STABLE.to_owned()],
        Projection::Declining {
            months_to_80,
            months_to_60,
            ..
        } => {
            let mut v = Vec::new();
            if let Some(m) = months_to_80 {
                v.push(t::projection_80(m));
            }
            v.push(match months_to_60 {
                Some(m) => t::projection_replace(m),
                None => t::PROJECTION_BELOW_60.to_owned(),
            });
            v
        }
    }
}

pub fn history_section(ui: &mut Ui, pal: &Palette, a: &Analysis, measures: &[Measure]) {
    card(ui, pal, |ui| {
        section_title(ui, pal, t::SECTION_HISTORY);
        let with_health = measures.iter().filter(|m| m.health.is_some()).count();
        if with_health >= 2 {
            health_plot(ui, pal, measures, 150.0, "health_small");
            ui.add_space(6.0);
            for line in projection_lines(a) {
                ui.label(RichText::new(line).font(regular(14.0)).color(pal.text));
            }
        } else if a.health.is_some() {
            // Une seule phrase tant qu'il n'y a pas assez de mesures.
            muted(ui, pal, t::PROJECTION_WAIT, 14.0);
        } else {
            muted(ui, pal, t::HISTORY_WAIT, 14.0);
        }
    });
}

// ---------------------------------------------------------------------------
// Zone 5 : conseils
// ---------------------------------------------------------------------------

pub fn advice(ui: &mut Ui, pal: &Palette, list: &[Advice]) {
    card(ui, pal, |ui| {
        section_title(ui, pal, t::SECTION_ADVICE);
        for adv in list {
            let color = if adv.is_positive() {
                pal.green
            } else {
                pal.orange
            };
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::hover());
                ui.painter()
                    .circle_filled(pos2(r.center().x, r.top() + 10.0), 4.0, color);
                ui.add(
                    egui::Label::new(
                        RichText::new(adv.text())
                            .font(regular(14.0))
                            .color(pal.text),
                    )
                    .wrap(),
                );
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Zone 6 : détails techniques
// ---------------------------------------------------------------------------

pub fn details(ui: &mut Ui, pal: &Palette, list: &[BatteryDetail]) {
    card(ui, pal, |ui| {
        egui::CollapsingHeader::new(
            RichText::new(t::SECTION_DETAILS)
                .font(bold(15.0))
                .color(pal.text),
        )
        .id_salt("details")
        .default_open(false)
        .show(ui, |ui| {
            ui.add_space(4.0);
            for (i, d) in list.iter().enumerate() {
                if list.len() > 1 {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{} {}", t::DET_BATTERY, i + 1))
                            .font(bold(13.5))
                            .color(pal.text),
                    );
                }
                let opt =
                    |s: &Option<String>| s.clone().unwrap_or_else(|| t::DET_UNKNOWN.to_owned());
                let rows: Vec<(&str, String)> = vec![
                    (t::DET_VENDOR, opt(&d.vendor)),
                    (t::DET_MODEL, opt(&d.model)),
                    (t::DET_SERIAL, opt(&d.serial)),
                    (t::DET_TECH, d.technology.clone()),
                    (t::DET_DESIGN, format!("{:.2} Wh", d.design_wh)),
                    (t::DET_FULL, format!("{:.2} Wh", d.full_wh)),
                    (t::DET_ENERGY, format!("{:.2} Wh", d.energy_wh)),
                    (t::DET_SOC, format!("{:.1} %", d.soc_pct)),
                    (t::DET_RATE, format!("{:.2} W", d.rate_w)),
                    (t::DET_VOLTAGE, format!("{:.2} V", d.voltage_v)),
                    (
                        t::DET_TEMP,
                        d.temperature_c
                            .map_or_else(|| t::DET_UNKNOWN.to_owned(), |c| format!("{c:.1} °C")),
                    ),
                    (
                        t::DET_CYCLES,
                        d.cycles
                            .map_or_else(|| t::DET_UNKNOWN.to_owned(), |c| c.to_string()),
                    ),
                    (t::DET_STATE, d.state.clone()),
                ];
                egui::Grid::new(("details_grid", i))
                    .num_columns(2)
                    .spacing([18.0, 5.0])
                    .show(ui, |ui| {
                        for (k, v) in rows {
                            muted(ui, pal, k, 13.0);
                            ui.label(RichText::new(v).font(regular(13.5)).color(pal.text));
                            ui.end_row();
                        }
                    });
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Écran Historique : liste des mesures
// ---------------------------------------------------------------------------

pub fn history_list(ui: &mut Ui, pal: &Palette, measures: &[Measure]) {
    card(ui, pal, |ui| {
        for (i, m) in measures.iter().rev().enumerate() {
            if i > 0 {
                let y = ui.cursor().top();
                let r = ui.max_rect();
                ui.painter()
                    .hline(r.x_range(), y, Stroke::new(1.0, pal.border));
            }
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            let p = ui.painter();
            let cy = rect.center().y;
            let local = history::local(m.timestamp);
            let d = p.text(
                pos2(rect.left(), cy),
                Align2::LEFT_CENTER,
                calc::format_date(local),
                regular(14.0),
                pal.text,
            );
            p.text(
                pos2(d.right() + 6.0, cy),
                Align2::LEFT_CENTER,
                calc::format_time(local),
                regular(12.5),
                pal.muted,
            );

            let right = match m.cycles {
                Some(c) => format!("{} Wh · {c} cycles", m.full_wh.round()),
                None => format!("{} Wh", m.full_wh.round()),
            };
            p.text(
                pos2(rect.right(), cy),
                Align2::RIGHT_CENTER,
                right,
                regular(13.0),
                pal.muted,
            );

            if let Some(h) = m.health {
                let g = Grade::from_health(h);
                let color = pal.grade(g);
                let x = rect.left() + (rect.width() * 0.4).max(150.0);
                p.circle_filled(pos2(x, cy), 4.0, color);
                let pct = p.text(
                    pos2(x + 10.0, cy),
                    Align2::LEFT_CENTER,
                    format!("{} %", h.round()),
                    bold(14.0),
                    pal.text,
                );
                p.text(
                    pos2(pct.right() + 6.0, cy),
                    Align2::LEFT_CENTER,
                    g.label(),
                    regular(13.0),
                    color,
                );
            }
        }
    });
}
