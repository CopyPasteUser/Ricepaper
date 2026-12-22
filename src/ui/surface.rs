//! Phantom (noir-comic) surface: own frame, ink menu band, slanted tabs, the
//! text on one cut paper card, ink find bar and status strip.
use super::{RicepaperApp, tr};
use crate::{
    i18n::Lang,
    phantom::{self, INK, PAPER, RED, Tone},
    skin,
};
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Key, Margin, Rect, RichText, Sense, Shape, Stroke, Style,
    UiBuilder, WidgetInfo, WidgetType, pos2, style::StyleModifier, text::LayoutJob,
    text::TextFormat, vec2,
};

const TAB_H: f32 = 34.0;

fn band(x: i8, y: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(INK)
        .inner_margin(Margin::symmetric(x, y))
}

/// White-on-ink widgets, whatever the content mode is.
fn on_ink(style: &mut Style) {
    let v = &mut style.visuals;
    let w = &mut v.widgets;
    for state in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.open,
        &mut w.active,
    ] {
        state.fg_stroke.color = PAPER;
    }
    w.inactive.bg_fill = INK;
    w.inactive.bg_stroke = Stroke::new(1.5_f32, PAPER);
}

/// Menu titles are bare text; the crimson plate is painted behind them.
fn menu_title_style() -> StyleModifier {
    StyleModifier::from(|style: &mut Style| {
        egui::containers::menu::menu_style(style);
        on_ink(style);
        style.spacing.button_padding = vec2(14.0, 4.0);
        style.spacing.item_spacing.x = 4.0;
        let w = &mut style.visuals.widgets;
        for v in [&mut w.inactive, &mut w.hovered, &mut w.open, &mut w.active] {
            v.weak_bg_fill = Color32::TRANSPARENT;
            v.bg_stroke = Stroke::NONE;
        }
    })
}

/// Slanted `×` / `+` marks, painted so they match in every font.
fn mark(painter: &egui::Painter, c: egui::Pos2, color: Color32, plus: bool) {
    let stroke = Stroke::new(2.0_f32, color);
    let (a, b) = if plus {
        (vec2(6.0, 0.0), vec2(0.0, 6.0))
    } else {
        (vec2(4.0, 4.0), vec2(4.0, -4.0))
    };
    painter.line_segment([c - a, c + a], stroke);
    painter.line_segment([c - b, c + b], stroke);
}

/// White single-line field for the ink band.
fn field(ui: &mut egui::Ui, text: &mut String, name: &str, width: f32) -> egui::Response {
    let response = ui
        .scope(|ui| {
            let v = ui.visuals_mut();
            v.extreme_bg_color = PAPER;
            v.override_text_color = Some(INK);
            v.selection.stroke = Stroke::new(2.0_f32, RED);
            v.widgets.hovered.bg_stroke = Stroke::new(2.0_f32, RED);
            ui.add_sized(
                vec2(width, 28.0),
                egui::TextEdit::singleline(text).margin(Margin::symmetric(8, 5)),
            )
        })
        .inner;
    response.widget_info(|| WidgetInfo::labeled(WidgetType::TextEdit, true, name));
    response
}

fn band_label(ui: &mut egui::Ui, label: &str) {
    let font = phantom::font(ui.ctx(), 14.0);
    ui.label(RichText::new(label.to_uppercase()).font(font).color(PAPER));
}

impl RicepaperApp {
    pub(super) fn show_phantom(&mut self, ctx: &egui::Context) {
        let p = self.palette();
        let dirty = if self.doc().is_dirty() { "*" } else { "" };
        let detail = format!("{dirty}{}", self.tab_title(self.doc()));
        phantom::caption(ctx, "RicePaper", &detail, self.lang == Lang::De);
        egui::TopBottomPanel::top("phantom-menu")
            .exact_height(38.0)
            .frame(band(14, 5))
            .show_separator_line(false)
            .show(ctx, |ui| self.phantom_menu_bar(ui));
        if self.find.open {
            egui::TopBottomPanel::top("phantom-find")
                .frame(band(14, 6))
                .show_separator_line(false)
                .show(ctx, |ui| {
                    on_ink(ui.style_mut());
                    self.phantom_find_bar(ctx, ui);
                });
        }
        if self.settings.status_bar {
            egui::TopBottomPanel::bottom("phantom-status")
                .exact_height(30.0)
                .frame(band(16, 0))
                .show_separator_line(false)
                .show(ctx, |ui| self.phantom_status(ui));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let full = ui.max_rect();
                phantom::backdrop(ui.painter(), full, p.dark);
                let mut area =
                    Rect::from_min_max(full.min + vec2(14.0, 10.0), full.max - vec2(12.0, 8.0));
                if self.docs.len() > 1 {
                    let strip = Rect::from_min_size(area.min, vec2(area.width(), TAB_H));
                    self.phantom_tabs(ui, strip);
                    area.min.y = strip.bottom() + 4.0;
                }
                let line = if p.dark { PAPER } else { INK };
                phantom::card(ui.painter(), area, p.edit_bg, line);
                // Clear of the cut corners and of the 5 px shadow.
                let inner =
                    Rect::from_min_max(area.min + vec2(20.0, 14.0), area.max - vec2(14.0, 14.0));
                ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| self.editor(ui));
            });
    }

    /// The Notepad menus, titled in the poster font.
    fn phantom_menu_bar(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let config = egui::containers::menu::MenuConfig::new()
            .style(skin::menu_popup_style(self.skin, self.dark));
        egui::MenuBar::new()
            .style(menu_title_style())
            .config(config)
            .ui(ui, |ui| {
                for (title, menu) in Self::WINDOWS_MENUS {
                    let name = tr(l, title);
                    let font = phantom::font(ui.ctx(), 15.0);
                    let plate = ui.painter().add(Shape::Noop);
                    let response = ui
                        .menu_button(RichText::new(name.to_uppercase()).font(font), |ui| {
                            menu(self, ui)
                        })
                        .response;
                    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
                    let open = egui::Popup::is_id_open(
                        ui.ctx(),
                        egui::Popup::default_response_id(&response),
                    );
                    if open || response.hovered() || response.has_focus() {
                        ui.painter().set(
                            plate,
                            Shape::convex_polygon(
                                phantom::slant(response.rect, 6.0),
                                RED,
                                Stroke::NONE,
                            ),
                        );
                    }
                }
            });
    }

    /// Slanted tab plates: the active one crimson, the others white.
    fn phantom_tabs(&mut self, ui: &mut egui::Ui, bar: Rect) {
        let l = self.lang;
        let plus_w = 40.0;
        let gap = 6.0;
        let n = self.docs.len() as f32;
        let tab_w = ((bar.width() - plus_w - gap * n) / n).min(220.0);
        let painter = ui.painter_at(bar);
        let mut select = None;
        let mut close = None;
        let mut x = bar.left();
        for (index, doc) in self.docs.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(x, bar.top()), vec2(tab_w, TAB_H - 2.0));
            x += tab_w + gap;
            let response = ui.interact(rect, ui.id().with(("tab", doc.id)), Sense::click());
            let close_rect = Rect::from_center_size(
                pos2(rect.right() - 22.0, rect.center().y - 1.0),
                vec2(18.0, 18.0),
            );
            let close_resp = ui.interact(
                close_rect,
                ui.id().with(("tab-close", doc.id)),
                Sense::click(),
            );
            let tone = if index == self.active {
                Tone::Main
            } else {
                Tone::Light
            };
            let (body, ink) = phantom::plate(&painter, rect, &response, tone, true);
            let dirty = if doc.is_dirty() { "*" } else { "" };
            let title = format!("{dirty}{}", self.tab_title(doc));
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &title));
            phantom::text(
                &painter,
                pos2(body.left() + 16.0, body.center().y),
                Align2::LEFT_CENTER,
                &title,
                FontId::proportional(13.0),
                ink,
                close_rect.left() - body.left() - 20.0,
            );
            let hot = close_resp.hovered() || close_resp.has_focus();
            if hot {
                painter.rect_filled(close_rect, 0.0, INK);
            }
            mark(
                &painter,
                close_rect.center(),
                if hot { PAPER } else { ink },
                false,
            );
            close_resp
                .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(l, "Close tab")));
            if close_resp.clicked() || response.middle_clicked() {
                close = Some(index);
            } else if response.clicked() {
                select = Some(index);
            }
            close_resp.on_hover_text(tr(l, "Close tab"));
            response.on_hover_text(
                doc.path
                    .as_deref()
                    .map_or_else(String::new, |p| p.display().to_string()),
            );
        }
        let plus = Rect::from_min_size(pos2(x, bar.top()), vec2(plus_w - 4.0, TAB_H - 2.0));
        let response = ui.interact(plus, ui.id().with("tab-new"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, tr(l, "New")));
        let (body, ink) = phantom::plate(&painter, plus, &response, Tone::Dark, true);
        mark(&painter, body.center(), ink, true);
        if response.on_hover_text(tr(l, "New")).clicked() {
            self.new_tab();
        }
        if let Some(index) = select {
            self.active = index;
            self.focus_editor = true;
        }
        if let Some(index) = close {
            self.request_close_tab(index);
        }
    }

    fn phantom_find_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let l = self.lang;
        let mut run = None;
        let button = |ui: &mut egui::Ui, label: &str| {
            let label = tr(l, label);
            phantom::button(ui, label, label, Tone::Light, true).clicked()
        };
        let width = (ui.available_width() - 490.0).clamp(110.0, 240.0);
        ui.horizontal_top(|ui| {
            egui::Grid::new("phantom-find-grid")
                .spacing(vec2(8.0, 6.0))
                .min_col_width(0.0)
                .show(ui, |ui| {
                    band_label(ui, tr(l, "Find"));
                    let response = field(ui, &mut self.find.query, tr(l, "Find"), width);
                    if self.find.focus {
                        response.request_focus();
                        self.find.focus = false;
                    }
                    if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        run = Some("next");
                        response.request_focus();
                    }
                    ui.horizontal(|ui| {
                        if button(ui, "Previous") {
                            run = Some("prev");
                        }
                        if button(ui, "Next") {
                            run = Some("next");
                        }
                        ui.checkbox(&mut self.find.match_case, tr(l, "Match case"));
                    });
                    ui.end_row();
                    if self.find.replace {
                        band_label(ui, tr(l, "Replace with"));
                        field(ui, &mut self.find.replacement, tr(l, "Replace with"), width);
                        ui.horizontal(|ui| {
                            if button(ui, "Replace") {
                                run = Some("replace");
                            }
                            if button(ui, "Replace all") {
                                run = Some("all");
                            }
                        });
                        ui.end_row();
                    }
                });
            ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                let close = tr(l, "Close");
                let (rect, response) = ui.allocate_exact_size(vec2(36.0, 28.0), Sense::click());
                response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, close));
                let (body, ink) = phantom::plate(ui.painter(), rect, &response, Tone::Dark, true);
                mark(ui.painter(), body.center(), ink, false);
                if response.on_hover_text(close).clicked() {
                    self.find.open = false;
                    self.focus_editor = true;
                }
            });
        });
        // Its own line, so that a long message never pushes the buttons out.
        if !self.find.status.is_empty() {
            ui.colored_label(phantom::RED_HOT, &self.find.status);
        }
        self.run_find(ctx, run);
    }

    /// Ink strip: position, zoom, line ending and encoding split by `//`.
    fn phantom_status(&self, ui: &mut egui::Ui) {
        let l = self.lang;
        let doc = self.doc();
        let cells = [
            format!(
                "{} {}, {} {}",
                tr(l, "Ln"),
                self.stats.line,
                tr(l, "Col"),
                self.stats.col
            ),
            format!("{}%", self.settings.zoom),
            doc.line_ending.label().to_owned(),
            doc.encoding.label().to_owned(),
        ];
        let format = |color| TextFormat::simple(FontId::proportional(12.5), color);
        let mut job = LayoutJob::default();
        for (index, cell) in cells.iter().enumerate() {
            if index > 0 {
                job.append("   //   ", 0.0, format(phantom::RED_HOT));
            }
            job.append(cell, 0.0, format(PAPER));
        }
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.add(egui::Label::new(job).truncate());
        });
    }
}
