//! BatteryCheck : l'état de santé de la batterie en un clic.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod battery;
mod calc;
mod history;
mod icon;
mod texts;
mod ui;

use eframe::egui;

use battery::{ReadError, Reading};
use calc::{Analysis, Grade};
use egui::{FontData, FontDefinitions, FontFamily, Margin, RichText, vec2};
use history::{History, Measure};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use texts as t;
use ui::{Kind, Palette};

/// Durée minimale d'affichage du chargement, pour une transition lisible.
const MIN_LOADING_SECS: f64 = 0.7;
/// Au-delà, la lecture est considérée comme en échec.
const LOADING_TIMEOUT_SECS: f64 = 8.0;
/// Largeur maximale du contenu quand la fenêtre est agrandie.
const MAX_CONTENT_WIDTH: f32 = 680.0;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(t::APP_NAME)
            .with_app_id("batterycheck")
            .with_inner_size([560.0, 760.0])
            .with_min_inner_size([400.0, 520.0])
            .with_icon(Arc::new(egui::IconData {
                rgba: icon::render(256),
                width: 256,
                height: 256,
            })),
        ..Default::default()
    };
    eframe::run_native(
        t::APP_NAME,
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            setup_style(&cc.egui_ctx);
            Ok(Box::new(App::new(&cc.egui_ctx)))
        }),
    )
}

// ---------------------------------------------------------------------------
// État de l'application
// ---------------------------------------------------------------------------

struct ResultData {
    reading: Reading,
    analysis: Analysis,
    date: String,
    summary: String,
    shown_at: f64,
}

enum Screen {
    Welcome,
    Loading {
        started: f64,
        rx: Receiver<Result<Reading, ReadError>>,
        done: Option<Result<Reading, ReadError>>,
    },
    Result,
    History,
    NoBattery,
    Error,
}

enum Action {
    Analyze,
    Copy,
    OpenHistory,
    Back,
    /// Premier clic sur « Effacer l'historique » : demande confirmation.
    ArmClear,
    ClearHistory,
}

struct App {
    screen: Screen,
    history: History,
    result: Option<ResultData>,
    copied_at: Option<f64>,
    clear_armed_at: Option<f64>,
    fitted: bool,
    logo: egui::TextureHandle,
}

impl App {
    /// Au premier affichage, réduit la fenêtre si elle dépasse l'écran (petits portables).
    fn fit_to_screen(&mut self, ctx: &egui::Context) {
        if self.fitted {
            return;
        }
        let (monitor, inner) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().inner_rect));
        let (Some(monitor), Some(inner)) = (monitor, inner) else {
            return;
        };
        self.fitted = true;
        let max_h = (monitor.y - 90.0).max(480.0);
        if inner.height() > max_h {
            let size = vec2(inner.width(), max_h);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                ((monitor.x - size.x) / 2.0).max(0.0),
                20.0,
            )));
        }
    }

    fn new(ctx: &egui::Context) -> Self {
        let logo = ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied([256, 256], &icon::render(256)),
            egui::TextureOptions::LINEAR,
        );
        App {
            screen: Screen::Welcome,
            history: History::load(),
            result: None,
            copied_at: None,
            clear_armed_at: None,
            fitted: false,
            logo,
        }
    }

    fn start_analysis(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(battery::read());
            ctx2.request_repaint();
        });
        self.copied_at = None;
        self.screen = Screen::Loading {
            started: now(ctx),
            rx,
            done: None,
        };
    }

    fn finish(&mut self, ctx: &egui::Context, outcome: Result<Reading, ReadError>) {
        match outcome {
            Ok(reading) => {
                let ts = history::now();
                let snap = &reading.snapshot;
                let health = calc::health(snap.full_wh, snap.design_wh);
                // Enregistrement automatique dès l'analyse.
                self.history.push(Measure::from_snapshot(snap, health, ts));
                let _ = self.history.save();
                let analysis = calc::analyze(snap, &self.history.points());
                let date = calc::format_date(history::local(ts));
                let summary = calc::summary(&date, snap, &analysis);
                self.result = Some(ResultData {
                    reading,
                    analysis,
                    date,
                    summary,
                    shown_at: now(ctx),
                });
                self.screen = Screen::Result;
            }
            Err(ReadError::NoBattery) => self.screen = Screen::NoBattery,
            Err(ReadError::Failed(e)) => {
                eprintln!("BatteryCheck : lecture impossible ({e})");
                self.screen = Screen::Error;
            }
        }
    }

    fn poll_loading(&mut self, ctx: &egui::Context) {
        let Screen::Loading { started, rx, done } = &mut self.screen else {
            return;
        };
        if done.is_none() {
            match rx.try_recv() {
                Ok(r) => *done = Some(r),
                Err(TryRecvError::Disconnected) => {
                    *done = Some(Err(ReadError::Failed("lecture interrompue".into())))
                }
                Err(TryRecvError::Empty) => {
                    if now(ctx) - *started > LOADING_TIMEOUT_SECS {
                        *done = Some(Err(ReadError::Failed("délai dépassé".into())));
                    }
                }
            }
        }
        let elapsed = now(ctx) - *started;
        if done.is_some() && elapsed >= MIN_LOADING_SECS {
            if let Some(outcome) = done.take() {
                self.finish(ctx, outcome);
            }
        } else {
            ctx.request_repaint_after_secs(0.05);
        }
    }

    fn handle(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Analyze => self.start_analysis(ctx),
            Action::Copy => {
                if let Some(r) = &self.result {
                    ctx.copy_text(r.summary.clone());
                    self.copied_at = Some(now(ctx));
                }
            }
            Action::OpenHistory => {
                self.clear_armed_at = None;
                self.screen = Screen::History;
            }
            Action::ArmClear => self.clear_armed_at = Some(now(ctx)),
            Action::ClearHistory => {
                self.clear_armed_at = None;
                self.history.clear();
                let _ = self.history.save();
            }
            Action::Back => {
                self.screen = if self.result.is_some() {
                    Screen::Result
                } else {
                    Screen::Welcome
                };
            }
        }
    }
}

fn now(ctx: &egui::Context) -> f64 {
    ctx.input(|i| i.time)
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.fit_to_screen(ctx);
        self.poll_loading(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let pal = Palette::of(ui.visuals().dark_mode);
        let ctx = ui.ctx().clone();
        let mut action = None;

        // Raccourci clavier : Entrée lance l'analyse depuis l'accueil.
        if matches!(
            self.screen,
            Screen::Welcome | Screen::Error | Screen::NoBattery
        ) && ctx.input(|i| i.key_pressed(egui::Key::Enter))
        {
            action = Some(Action::Analyze);
        }

        match &self.screen {
            Screen::Welcome => self.welcome(ui, &pal, &mut action),
            Screen::Loading { .. } => loading(ui, &pal),
            Screen::Result => self.result_screen(ui, &pal, &mut action),
            Screen::History => self.history_screen(ui, &pal, &mut action),
            Screen::NoBattery => message(
                ui,
                &pal,
                t::NO_BATTERY_TITLE,
                t::NO_BATTERY_SUB,
                t::BTN_RERUN,
                &mut action,
            ),
            Screen::Error => message(
                ui,
                &pal,
                t::READ_ERROR_TITLE,
                t::READ_ERROR_SUB,
                t::BTN_RETRY,
                &mut action,
            ),
        }

        if let Some(a) = action {
            self.handle(&ctx, a);
        }
    }
}

// ---------------------------------------------------------------------------
// Écrans
// ---------------------------------------------------------------------------

fn background(pal: &Palette) -> egui::Frame {
    egui::Frame::new().fill(pal.bg)
}

/// Contenu centré verticalement et horizontalement.
fn centered(
    ui: &mut egui::Ui,
    pal: &Palette,
    content_height: f32,
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::CentralPanel::no_frame()
        .frame(background(pal))
        .show(ui, |ui| {
            let top = ((ui.available_height() - content_height) / 2.0).max(24.0);
            ui.add_space(top * 0.92);
            ui.vertical_centered(|ui| {
                ui.set_max_width(420.0_f32.min(ui.available_width() - 48.0));
                add(ui);
            });
        });
}

impl App {
    fn welcome(&self, ui: &mut egui::Ui, pal: &Palette, action: &mut Option<Action>) {
        let last = self.history.last();
        centered(ui, pal, 360.0, |ui| {
            ui.add(egui::Image::new((self.logo.id(), vec2(84.0, 84.0))));
            ui.add_space(18.0);
            ui.label(
                RichText::new(t::APP_NAME)
                    .font(ui::bold(30.0))
                    .color(pal.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(t::TAGLINE)
                    .font(ui::regular(15.5))
                    .color(pal.muted),
            );
            ui.add_space(30.0);
            let btn = ui::button(ui, pal, t::BTN_ANALYZE, vec2(260.0, 52.0), Kind::Primary);
            if btn.clicked() {
                *action = Some(Action::Analyze);
            }
            ui.add_space(16.0);
            if let Some(m) = last {
                let grade = m.health.map(|h| Grade::from_health(h).label());
                ui.label(
                    RichText::new(t::last_measure(
                        &calc::format_date(history::local(m.timestamp)),
                        m.health,
                        grade,
                    ))
                    .font(ui::regular(13.5))
                    .color(pal.muted),
                );
                ui.add_space(2.0);
                if ui::link_button(ui, pal, t::BTN_HISTORY).clicked() {
                    *action = Some(Action::OpenHistory);
                }
            }
        });
        footer(ui, pal);
    }

    fn result_screen(&self, ui: &mut egui::Ui, pal: &Palette, action: &mut Option<Action>) {
        let Some(r) = &self.result else { return };
        let ctx = ui.ctx().clone();
        let elapsed = (now(&ctx) - r.shown_at) as f32;
        let progress = ui::ease_out(elapsed / 0.9);
        let fade = ui::ease_out(elapsed / 0.3);
        if progress < 1.0 {
            ctx.request_repaint();
        }

        // Barre d'actions fixe en bas.
        egui::Panel::bottom("actions")
            .frame(background(pal).inner_margin(Margin::symmetric(20, 14)))
            .show_separator_line(false)
            .show(ui, |ui| {
                let copied = self.copied_at.is_some_and(|t0| now(&ctx) - t0 < 2.0);
                if copied {
                    ctx.request_repaint_after_secs(0.25);
                }
                let gap = 10.0;
                let w = (ui.available_width().min(MAX_CONTENT_WIDTH) - 2.0 * gap) / 3.0;
                let side = ((ui.available_width() - (3.0 * w + 2.0 * gap)) / 2.0).max(0.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.add_space(side - gap.min(side));
                    let copy_label = if copied { t::BTN_COPIED } else { t::BTN_COPY };
                    if ui::button(ui, pal, copy_label, vec2(w, 44.0), Kind::Primary).clicked() {
                        *action = Some(Action::Copy);
                    }
                    if ui::button(ui, pal, t::BTN_RERUN, vec2(w, 44.0), Kind::Secondary).clicked() {
                        *action = Some(Action::Analyze);
                    }
                    if ui::button(ui, pal, t::BTN_HISTORY, vec2(w, 44.0), Kind::Secondary).clicked()
                    {
                        *action = Some(Action::OpenHistory);
                    }
                });
            });

        egui::CentralPanel::no_frame()
            .frame(background(pal))
            .show(ui, |ui| {
                ui.multiply_opacity(fade);
                scroll_content(ui, "result_scroll", |ui| {
                    header(ui, pal, &format!("Analyse du {}", r.date));
                    ui::verdict(ui, pal, &r.analysis, progress);
                    ui.add_space(14.0);
                    ui::key_cards(ui, pal, &r.reading.snapshot, &r.analysis);
                    ui.add_space(14.0);
                    ui::runtimes(ui, pal, &r.analysis, progress);
                    ui.add_space(14.0);
                    ui::history_section(ui, pal, &r.analysis, &self.history.measures);
                    ui.add_space(14.0);
                    ui::advice(ui, pal, &r.analysis.advice);
                    ui.add_space(14.0);
                    ui::details(ui, pal, &r.reading.details);
                    ui.add_space(8.0);
                });
            });
    }

    fn history_screen(&self, ui: &mut egui::Ui, pal: &Palette, action: &mut Option<Action>) {
        egui::CentralPanel::no_frame()
            .frame(background(pal))
            .show(ui, |ui| {
                scroll_content(ui, "history_scroll", |ui| {
                    ui.horizontal(|ui| {
                        if ui::link_button(ui, pal, t::BTN_BACK).clicked() {
                            *action = Some(Action::Back);
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(t::HISTORY_TITLE)
                                .font(ui::bold(24.0))
                                .color(pal.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(t::history_count(self.history.measures.len()))
                                    .font(ui::regular(13.5))
                                    .color(pal.muted),
                            );
                        });
                    });
                    ui.add_space(12.0);

                    let measures = &self.history.measures;
                    if measures.is_empty() {
                        ui::card(ui, pal, |ui| {
                            ui.label(
                                RichText::new(t::HISTORY_EMPTY)
                                    .font(ui::regular(14.0))
                                    .color(pal.muted),
                            );
                        });
                        return;
                    }
                    ui::card(ui, pal, |ui| {
                        ui::section_title(ui, pal, t::SECTION_HISTORY);
                        if measures.iter().filter(|m| m.health.is_some()).count() >= 2 {
                            ui::health_plot(ui, pal, measures, 200.0, "health_big");
                        } else {
                            ui.label(
                                RichText::new(t::HISTORY_WAIT)
                                    .font(ui::regular(13.5))
                                    .color(pal.muted),
                            );
                        }
                        if let Some(r) = &self.result
                            && r.analysis.health.is_some()
                        {
                            ui.add_space(6.0);
                            for line in ui::projection_lines(&r.analysis) {
                                ui.label(
                                    RichText::new(line).font(ui::regular(14.0)).color(pal.text),
                                );
                            }
                        }
                    });
                    ui.add_space(14.0);
                    ui::history_list(ui, pal, measures);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(t::HISTORY_RETENTION)
                            .font(ui::regular(12.5))
                            .color(pal.muted),
                    );
                    ui.add_space(4.0);
                    let armed = self
                        .clear_armed_at
                        .is_some_and(|t0| now(ui.ctx()) - t0 < 4.0);
                    if armed {
                        ui.ctx().request_repaint_after_secs(0.5);
                        if ui::danger_button(ui, pal, t::BTN_CLEAR_CONFIRM, true).clicked() {
                            *action = Some(Action::ClearHistory);
                        }
                    } else if ui::danger_button(ui, pal, t::BTN_CLEAR, false).clicked() {
                        *action = Some(Action::ArmClear);
                    }
                });
            });
    }
}

/// Zone défilante, centrée, avec une largeur maximale confortable.
fn scroll_content(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let side = ((ui.available_width() - MAX_CONTENT_WIDTH) / 2.0).max(20.0) as i8;
            egui::Frame::new()
                .inner_margin(Margin {
                    left: side,
                    right: side,
                    top: 18,
                    bottom: 12,
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    add(ui);
                });
        });
}

fn header(ui: &mut egui::Ui, pal: &Palette, right: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(t::APP_NAME)
                .font(ui::bold(17.0))
                .color(pal.text),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(right)
                    .font(ui::regular(13.0))
                    .color(pal.muted),
            );
        });
    });
    ui.add_space(10.0);
}

fn footer(ui: &mut egui::Ui, pal: &Palette) {
    let rect = ui.max_rect();
    ui.painter().text(
        egui::pos2(rect.center().x, rect.bottom() - 22.0),
        egui::Align2::CENTER_CENTER,
        t::footer(),
        ui::regular(12.0),
        pal.muted.gamma_multiply(0.8),
    );
}

fn loading(ui: &mut egui::Ui, pal: &Palette) {
    centered(ui, pal, 140.0, |ui| {
        ui.add(egui::Spinner::new().size(44.0).color(pal.accent));
        ui.add_space(22.0);
        ui.label(
            RichText::new(t::ANALYZING)
                .font(ui::bold(19.0))
                .color(pal.text),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new(t::ANALYZING_SUB)
                .font(ui::regular(14.0))
                .color(pal.muted),
        );
    });
}

fn message(
    ui: &mut egui::Ui,
    pal: &Palette,
    title: &str,
    sub: &str,
    button: &str,
    action: &mut Option<Action>,
) {
    centered(ui, pal, 260.0, |ui| {
        ui::battery_icon(ui, pal, vec2(80.0, 42.0), 0.0, pal.muted, true);
        ui.add_space(24.0);
        ui.label(RichText::new(title).font(ui::bold(20.0)).color(pal.text));
        ui.add_space(4.0);
        ui.label(RichText::new(sub).font(ui::regular(14.5)).color(pal.muted));
        ui.add_space(26.0);
        if ui::button(ui, pal, button, vec2(200.0, 46.0), Kind::Primary).clicked() {
            *action = Some(Action::Analyze);
        }
    });
}

// ---------------------------------------------------------------------------
// Thème, polices, icône
// ---------------------------------------------------------------------------

fn setup_style(ctx: &egui::Context) {
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let pal = Palette::of(theme == egui::Theme::Dark);
        ctx.style_mut_of(theme, |style| {
            use egui::{FontId, TextStyle};
            style.text_styles = [
                (TextStyle::Small, FontId::proportional(12.0)),
                (TextStyle::Body, FontId::proportional(14.0)),
                (TextStyle::Button, FontId::proportional(14.0)),
                (
                    TextStyle::Heading,
                    FontId::new(22.0, FontFamily::Name(ui::BOLD.into())),
                ),
                (TextStyle::Monospace, FontId::monospace(13.0)),
            ]
            .into();
            style.spacing.item_spacing = vec2(8.0, 6.0);
            style.spacing.button_padding = vec2(12.0, 6.0);
            style.spacing.scroll.bar_width = 6.0;
            style.spacing.scroll.floating = true;
            let v = &mut style.visuals;
            v.panel_fill = pal.bg;
            v.window_fill = pal.card;
            v.extreme_bg_color = pal.card;
            v.faint_bg_color = pal.track;
            v.selection.bg_fill = pal.accent.gamma_multiply(0.35);
            v.selection.stroke = egui::Stroke::new(1.0, pal.accent);
            v.hyperlink_color = pal.accent;
            v.window_corner_radius = 12.into();
            v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, pal.border);
            v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, pal.text);
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
            ] {
                w.corner_radius = 8.into();
            }
            v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, pal.muted);
            v.widgets.hovered.fg_stroke = egui::Stroke::new(1.5, pal.text);
            v.widgets.active.fg_stroke = egui::Stroke::new(1.5, pal.text);
        });
    }
    // Le thème suit celui du système (comportement par défaut, rendu explicite).
    ctx.set_theme(egui::ThemePreference::System);
}

/// Polices système (Segoe UI sous Windows, etc.), avec repli sur les polices intégrées.
fn setup_fonts(ctx: &egui::Context) {
    const REGULAR: &[&str] = &[
        "C:/Windows/Fonts/segoeui.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    ];
    const BOLD: &[&str] = &[
        "C:/Windows/Fonts/seguisb.ttf",
        "C:/Windows/Fonts/segoeuib.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-SemiBold.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/noto/NotoSans-SemiBold.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
    ];
    let first = |paths: &[&str]| paths.iter().find_map(|p| std::fs::read(p).ok());

    let mut fonts = FontDefinitions::default();
    let defaults = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut regular = defaults.clone();
    if let Some(bytes) = first(REGULAR) {
        fonts
            .font_data
            .insert("sys-regular".into(), Arc::new(FontData::from_owned(bytes)));
        regular.insert(0, "sys-regular".into());
    }
    let mut bold = regular.clone();
    if let Some(bytes) = first(BOLD) {
        fonts
            .font_data
            .insert("sys-bold".into(), Arc::new(FontData::from_owned(bytes)));
        bold.insert(0, "sys-bold".into());
    }
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts
        .families
        .insert(FontFamily::Name(ui::BOLD.into()), bold);
    ctx.set_fonts(fonts);
}
