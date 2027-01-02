//! Screen 4: full-screen board viewer with pinch-zoom, pan, double-tap to fit,
//! scope switcher, how-to-read line, export and provenance sheet.

use super::scope_variants;
use crate::style::*;
use crate::{App, Screen};
use egui::{Align, Color32, Layout, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};

/// Height available to the board canvas for a window of the given height.
fn canvas_h_hint(window_h: f32) -> f32 {
    (window_h - 128.0 - 8.0).max(100.0)
}

impl App {
    /// The viewer: the board fills the window; the inspector is a docked panel the Info icon opens.
    pub fn board_viewer(&mut self, ui: &mut Ui, m: usize, board: &str) {
        if self.class == crate::layout::Class::Compact || m >= self.lib.entries.len() || !self.viewer.show_inspector {
            return self.board_viewer_inner(ui, m, board);
        }
        let full = ui.max_rect();
        let (insp_w, gap) = (360.0f32.min(full.width() * 0.4), 24.0);
        let left = Rect::from_min_max(full.min, egui::pos2(full.right() - insp_w - gap, full.bottom()));
        let mut lui = ui.new_child(egui::UiBuilder::new().max_rect(left));
        self.board_viewer_inner(&mut lui, m, board);
        // inspector: how to read the board and where its numbers come from
        let how = self.lib.entries[m].s.boards.iter().find(|b| b.id == board).map(|b| b.how.clone()).unwrap_or_default();
        let panel = Rect::from_min_max(egui::pos2(full.right() - insp_w, full.top() + 8.0), egui::pos2(full.right(), full.bottom() - 8.0));
        ui.painter().rect_filled(panel, CARD_RADIUS as f32, BG_SURFACE);
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(panel.shrink(18.0)));
        pui.label(RichText::new("Inspector").font(head(22.0)).color(TEXT_PRIMARY));
        let srcs = self.lib.entries[m].s.boards.iter().find(|b| b.id == board).map(|b| b.sources.join(" + ")).unwrap_or_default();
        if !srcs.is_empty() {
            pui.label(RichText::new(format!("Data: {srcs}")).font(body(12.0)).color(accent()));
        }
        pui.add_space(6.0);
        ScrollArea::vertical().id_salt("inspector").show(&mut pui, |ui| {
            ui.set_width(panel.width() - 40.0);
            let p = self.lib.entries[m].dir.join("boards").join(format!("{board}.manifest.json"));
            let v: serde_json::Value = std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            Self::manifest_body(ui, board, &v, &how, true);
        });
    }

    fn board_viewer_inner(&mut self, ui: &mut Ui, m: usize, board: &str) {
        if m >= self.lib.entries.len() {
            self.go_home();
            return;
        }
        let e = self.lib.entries[m].clone();
        let Some(meta) = e.s.boards.iter().find(|b| b.id == board) else {
            self.back();
            return;
        };
        let full = ui.max_rect();
        // the board as this window shows it: landscape on a computer, a tall column on a phone
        let path = self.scene_path(m, board);
        let sc = self.scenes.get(&path);
        let aspect = sc.as_ref().map(|s| s.h / s.w).unwrap_or((meta.height / meta.width) as f32);
        let docked = self.class != crate::layout::Class::Compact;
        // Fit / Fill only when it changes the view meaningfully: a whole-fit board that fills the width already
        let fill_zoom = (canvas_h_hint(ui.max_rect().height()) / (ui.max_rect().width() * aspect)).clamp(1.0, 3.0);
        let show_fill = aspect < 1.1 && (fill_zoom > 1.15 || self.viewer.zoom > 1.01);
        let chrome = if scope_variants(&e, board).len() > 1 { 128.0 } else { 70.0 };
        // ---- chrome top
        let mut top = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(full.min, Vec2::new(full.width(), chrome))));
        egui::Frame::new().inner_margin(egui::Margin::symmetric(10, 2)).show(&mut top, |ui| {
            ui.horizontal(|ui| {
                if back_button(ui, TEXT_PRIMARY).clicked() {
                    self.back();
                }
                // the title gets what the two icons leave, then truncates
                let title_w = (ui.available_width() - 2.0 * 48.0 - 8.0 - if show_fill { 60.0 } else { 0.0 }).max(60.0);
                ui.allocate_ui_with_layout(Vec2::new(title_w, 48.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_max_width(title_w);
                    // shrink to fit (down to 12) before truncating, so "Match momentum" stays whole
                    let mut size: f32 = if meta.title.chars().count() > 12 { 19.0 } else { 22.0 };
                    let est = |sz: f32| meta.title.chars().count() as f32 * sz * 0.62 * text_scale_pct() as f32 / 100.0;
                    while size > 12.0 && est(size) > title_w {
                        size -= 1.0;
                    }
                    ui.label(one_line(ui, &meta.title, head(size), TEXT_PRIMARY, ui.available_width()));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if show_fill && ui.add(egui::Button::new(RichText::new(if self.viewer.zoom > 1.01 { "Fit" } else { "Fill" }).font(semi(13.0)).color(accent())).fill(Color32::TRANSPARENT).min_size(Vec2::splat(48.0))).clicked() {
                        // ease to the new zoom (see the animation step below) instead of snapping
                        self.viewer.target_zoom = Some(if self.viewer.zoom > 1.01 { 1.0 } else { fill_zoom });
                        self.viewer.target_pan = Vec2::ZERO;
                        self.viewer.pan_vel = Vec2::ZERO;
                    }
                    let icon_btn = |ui: &mut Ui, kind: &str, on: bool| -> bool {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                        let c = if resp.is_pointer_button_down_on() { TEXT_PRIMARY } else if on { accent() } else { TEXT_SECONDARY };
                        crate::icon::paint(ui.painter(), r.center(), kind, 24.0, on, c);
                        resp.clicked()
                    };
                    // the panel is off until asked for: on a computer Info docks the inspector, on a phone it
                    // opens the sheet over the board
                    let info_on = if docked { self.viewer.show_inspector } else { self.viewer.show_manifest };
                    if icon_btn(ui, crate::icon::INFO, info_on) {
                        if docked {
                            self.viewer.show_inspector = !self.viewer.show_inspector;
                        } else {
                            self.viewer.show_manifest = !self.viewer.show_manifest;
                        }
                    }
                    ui.add_space(8.0);
                    if icon_btn(ui, crate::icon::EXPORT, false) {
                        self.viewer.show_export = true;
                    }
                });
            });
            if scope_variants(&e, board).len() > 1 { sideways(ui, "scopes").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let vars = scope_variants(&e, board);
                    let has_full = vars.iter().any(|v| v.0 == "Full match");
                    if !has_full {
                        let _ = chip(ui, "Full match", false, true);
                    }
                    let _ = has_full;
                    for (label, id) in vars {
                        let active = id == board && !(label.ends_with("HALF") && false);
                        if chip(ui, &label, active, true) && id != board {
                            if let Some(Screen::Viewer { board: b, .. }) = self.stack.last_mut() {
                                *b = id.clone();
                            }
                            let now = self.now;
                            self.viewer.hidden.clear();
                            self.viewer.selected = None;
                            self.viewer.opened_at = now;
                            self.viewer.zoom = 1.0;
                            self.viewer.pan = Vec2::ZERO;
                            self.viewer.at_top = true;
                            self.viewer.target_zoom = None;
                            self.viewer.pan_vel = Vec2::ZERO;
                            self.viewer.scrubbing = false;
                        }
                    }
                });
            }); }
        });
        // ---- board canvas
        let canvas = Rect::from_min_max(egui::pos2(full.left(), full.top() + chrome), egui::pos2(full.right(), full.bottom() - 8.0));
        let resp = ui.interact(canvas, ui.scope_id().with("canvas"), Sense::click_and_drag());
        self.exclusion = Some(canvas);
        // portrait boards fit the width and scroll; landscape boards fit whole. The canvas is the whole
        // window unless the inspector is docked, so a portrait board uses the width it is given.
        let fit_w = if aspect > 1.1 { canvas.width() } else { canvas.width().min(canvas.height() / aspect) };
        let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let ctx = ui.ctx().clone();
        let fits_whole = aspect <= 1.1;
        // pinch / ctrl-scroll zoom: direct manipulation, cancels any easing
        let (zoom_delta, multi) = ui.input(|i| (i.zoom_delta(), i.multi_touch()));
        if resp.hovered() || multi.is_some() {
            let z = (self.viewer.zoom * zoom_delta).clamp(1.0, 5.0);
            if (z - self.viewer.zoom).abs() > 1e-4 {
                if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
                    let c = canvas.center() + self.viewer.pan;
                    let k = z / self.viewer.zoom;
                    self.viewer.pan += (p - c) * (1.0 - k);
                }
                self.viewer.zoom = z;
                self.viewer.target_zoom = None;
                self.viewer.pan_vel = Vec2::ZERO;
            }
        }
        // mouse wheel / two-finger trackpad: moves a board taller than the canvas (ctrl + wheel zooms, above).
        // The clamp below stops it at the edges. An open sheet covers the board, so the wheel is not for it.
        let sheet_open = self.viewer.show_export || (self.viewer.show_manifest && !docked);
        if resp.contains_pointer() && !sheet_open {
            let d = ui.input(|i| i.smooth_scroll_delta());
            if d != Vec2::ZERO {
                self.viewer.pan += d;
                self.viewer.target_zoom = None;
                self.viewer.pan_vel = Vec2::ZERO;
            }
        }
        // double tap: ease in at the tapped point, or back out
        if resp.double_clicked() {
            if self.viewer.zoom > 1.01 {
                self.viewer.target_zoom = Some(1.0);
                self.viewer.target_pan = if fits_whole { Vec2::ZERO } else { Vec2::new(0.0, self.viewer.pan.y) };
            } else if let Some(p) = resp.interact_pointer_pos() {
                let k = 2.5 / self.viewer.zoom;
                self.viewer.target_zoom = Some(2.5);
                self.viewer.target_pan = self.viewer.pan + (p - (canvas.center() + self.viewer.pan)) * (1.0 - k);
            }
            self.viewer.pan_vel = Vec2::ZERO;
        }
        // press tracking: a finger held still for 0.3 s on the board starts scrubbing
        let down = resp.is_pointer_button_down_on();
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if down {
            let now = self.now;
            if self.viewer.press_t0.is_none() {
                self.viewer.press_t0 = Some(now);
                self.viewer.press_pos = pointer.unwrap_or(canvas.center());
            } else if !self.viewer.scrubbing && !resp.dragged() && now - self.viewer.press_t0.unwrap_or(now) > 0.3 && pointer.map(|p| (p - self.viewer.press_pos).length() < 10.0).unwrap_or(false) {
                self.viewer.scrubbing = true;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        let was_scrubbing = self.viewer.scrubbing;
        if !down {
            self.viewer.press_t0 = None;
            self.viewer.scrubbing = false;
        }
        // a board that fits whole at 1x has nothing to pan: dragging scrubs the tooltip instead
        let scrub_mode = self.viewer.scrubbing || (fits_whole && self.viewer.zoom <= 1.01 && self.viewer.target_zoom.is_none() && down);
        let mut animating = false;
        if scrub_mode {
            self.viewer.pan_vel = Vec2::ZERO;
        } else if resp.dragged() {
            let d = resp.drag_delta();
            self.viewer.pan += d;
            self.viewer.pan_vel = self.viewer.pan_vel * 0.5 + d / dt * 0.5;
            self.viewer.target_zoom = None;
        } else if self.viewer.pan_vel.length() > 1.0 {
            // inertial fling: exponential decay after release
            self.viewer.pan += self.viewer.pan_vel * dt;
            self.viewer.pan_vel *= 0.88_f32.powf(dt * 60.0);
            animating = true;
        } else {
            self.viewer.pan_vel = Vec2::ZERO;
        }
        // eased zoom toward its target
        if let Some(tz) = self.viewer.target_zoom {
            let k = 1.0 - 0.001_f32.powf(dt);
            self.viewer.zoom += (tz - self.viewer.zoom) * k;
            let (tp, p) = (self.viewer.target_pan, self.viewer.pan);
            self.viewer.pan += (tp - p) * k;
            if (tz - self.viewer.zoom).abs() < 0.004 && (self.viewer.target_pan - self.viewer.pan).length() < 0.5 {
                self.viewer.zoom = tz;
                self.viewer.pan = self.viewer.target_pan;
                self.viewer.target_zoom = None;
            }
            animating = true;
        }
        let size = Vec2::new(fit_w, fit_w * aspect) * self.viewer.zoom;
        // keep the board on screen
        let max_pan = ((size - canvas.size()) / 2.0).max(Vec2::ZERO);
        if self.viewer.at_top {
            self.viewer.pan = Vec2::new(0.0, max_pan.y);
            self.viewer.at_top = false;
        }
        let before = self.viewer.pan;
        self.viewer.pan = self.viewer.pan.clamp(-max_pan, max_pan);
        if self.viewer.pan.x != before.x {
            self.viewer.pan_vel.x = 0.0;
        }
        if self.viewer.pan.y != before.y {
            self.viewer.pan_vel.y = 0.0;
        }
        if animating {
            ctx.request_repaint();
        }
        let mut centre = canvas.center() + self.viewer.pan;
        if size.y < canvas.height() {
            // short board on a tall phone: sit just under the chrome instead of floating mid-screen
            centre.y = canvas.top() + size.y / 2.0 + 6.0;
        }
        let rect = Rect::from_center_size(centre, size);
        // native vector board: crisp at any zoom, tappable marks and legend
        let crests = self.crest_ids(ui.ctx(), m);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(canvas));
        child.set_clip_rect(canvas);
        match &sc {
            Some(sc) => {
                let anim = if self.prefs.reduced_motion { None } else { Some((self.now - self.viewer.opened_at) as f32) };
                crate::scene::paint(&child, rect, sc, &crate::scene::PaintOpts { anim, hidden: Some(&self.viewer.hidden), selected: self.viewer.selected.map(|s| s.0), thumb: false, crests });
                // live scrubbing: the tooltip follows the finger across marks
                if scrub_mode && down {
                    if let Some(pos) = pointer {
                        if let crate::scene::Hit::Mark(i, t) = crate::scene::hit(rect, sc, pos, &self.viewer.hidden) {
                            self.viewer.selected = Some((i, t));
                        }
                    }
                }
                if resp.clicked() && !was_scrubbing {
                    if let Some(pos) = resp.interact_pointer_pos() {
                        match crate::scene::hit(rect, sc, pos, &self.viewer.hidden) {
                            crate::scene::Hit::Legend(l) => {
                                if !self.viewer.hidden.remove(&l) {
                                    self.viewer.hidden.insert(l);
                                }
                                self.viewer.selected = None;
                            }
                            crate::scene::Hit::Mark(i, t) => {
                                // on whole-fit boards the press already selected it: a tap must not toggle it off
                                let toggle = !(fits_whole && self.viewer.zoom <= 1.01);
                                self.viewer.selected = if toggle && self.viewer.selected.map(|s| s.0) == Some(i) { None } else { Some((i, t)) };
                            }
                            crate::scene::Hit::None => self.viewer.selected = None,
                        }
                    }
                }
                // desktop hover preview
                let mut shown = false;
                if let Some((i, t)) = self.viewer.selected {
                    if let (Some(a), Some(txt)) = (crate::scene::mark_anchor(rect, sc, i), sc.tips.get(t as usize)) {
                        crate::scene::tooltip(&child, a, txt, canvas);
                        shown = true;
                    }
                }
                if !shown && !ui.input(|i| i.any_touches()) {
                    if let Some(pos) = resp.hover_pos() {
                        if let crate::scene::Hit::Mark(i, t) = crate::scene::hit(rect, sc, pos, &self.viewer.hidden) {
                            if let (Some(a), Some(txt)) = (crate::scene::mark_anchor(rect, sc, i), sc.tips.get(t as usize)) {
                                crate::scene::tooltip(&child, a, txt, canvas);
                            }
                        }
                    }
                }
            }
            None => {
                child.painter().rect_filled(rect, PANEL_RADIUS as f32, BG_SURFACE);
                child.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Board data missing: rebuild this match", body(13.0), TEXT_SECONDARY);
            }
        }
        // ---- provenance sheet
        if self.viewer.show_manifest && !docked {
            self.manifest_sheet(ui, m, board, full, &meta.how);
        }
        if self.viewer.show_export {
            self.export_sheet(ui, m, board, full);
        }
    }

    fn manifest_sheet(&mut self, ui: &mut Ui, m: usize, board: &str, full: Rect, how: &str) {
        let p = self.lib.entries[m].dir.join("boards").join(format!("{board}.manifest.json"));
        let v: serde_json::Value = std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let sheet = Rect::from_min_max(egui::pos2(full.left(), full.top() + full.height() * 0.35), full.max);
        ui.painter().rect_filled(sheet, egui::CornerRadius { nw: 22, ne: 22, sw: 0, se: 0 }, BG_SIDEBAR);
        ui.painter().line_segment([sheet.left_top() + Vec2::new(sheet.width() / 2.0 - 24.0, 10.0), sheet.left_top() + Vec2::new(sheet.width() / 2.0 + 24.0, 10.0)], Stroke::new(4.0, BORDER_SUBTLE));
        let mut su = ui.new_child(egui::UiBuilder::new().max_rect(sheet.shrink(16.0)));
        su.add_space(12.0);
        su.horizontal(|ui| {
            ui.label(RichText::new("Provenance").font(head(26.0)).color(TEXT_PRIMARY));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if chip(ui, "Close", false, true) {
                    self.viewer.show_manifest = false;
                }
            });
        });
        ScrollArea::vertical().id_salt("manifest").show(&mut su, |ui| {
            Self::manifest_body(ui, board, &v, how, false);
        });
    }

    /// Provenance, models and checks of one board; `docked` words the gesture hint for a pointer.
    fn manifest_body(ui: &mut Ui, board: &str, v: &serde_json::Value, how: &str, docked: bool) {
            let row = |ui: &mut Ui, k: &str, val: String| {
                ui.label(RichText::new(sentence(k)).font(bold(12.0)).color(TEXT_SECONDARY));
                ui.label(RichText::new(val).font(body(13.0)).color(TEXT_PRIMARY));
            };
            if !how.is_empty() {
                ui.label(RichText::new("How to read").font(bold(12.0)).color(TEXT_SECONDARY));
                ui.label(RichText::new(how).font(body(15.0)).color(TEXT_PRIMARY));
                ui.label(RichText::new(if docked { if cfg!(target_os = "macos") { "Scroll to move · Cmd + scroll to zoom · click a mark for details" } else { "Scroll to move · Ctrl + scroll to zoom · click a mark for details" } } else { "Pinch to zoom · tap a mark for details" }).font(body(12.0)).color(TEXT_MUTED));
                ui.add_space(8.0);
            }
            row(ui, "board", v["board"].as_str().unwrap_or(board).to_string());
            row(ui, "metric_version", v["metric_version"].as_str().unwrap_or("?").to_string());
            if let Some(o) = v["models"].as_object() {
                for (k, x) in o {
                    row(ui, k, x.as_str().unwrap_or("").to_string());
                }
            }
            row(ui, "sources used", v["sources_used"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default());
            row(ui, "built at", v["built_at"].as_str().unwrap_or("").to_string());
            ui.label(RichText::new("Fallbacks").font(bold(12.0)).color(TEXT_SECONDARY));
            for f in v["fallbacks"].as_array().cloned().unwrap_or_default() {
                ui.label(RichText::new(format!("• {}", f.as_str().unwrap_or(""))).font(body(12.0)).color(TEXT_PRIMARY));
            }
            ui.label(RichText::new("Theme decisions").font(bold(12.0)).color(TEXT_SECONDARY));
            for f in v["theme"]["decisions"].as_array().cloned().unwrap_or_default() {
                ui.label(RichText::new(format!("• {}", f.as_str().unwrap_or(""))).font(body(12.0)).color(TEXT_PRIMARY));
            }
            ui.label(RichText::new("Consistency gates").font(bold(12.0)).color(TEXT_SECONDARY));
            for c in v["checks"].as_array().cloned().unwrap_or_default() {
                let ok = c["ok"].as_bool().unwrap_or(false);
                ui.label(RichText::new(format!("{}: {}: {}", if ok { "Pass" } else { "Fail" }, c["name"].as_str().unwrap_or(""), c["detail"].as_str().unwrap_or(""))).font(body(12.0)).color(if ok { accent() } else { RATING_LOW }));
            }
    }

    /// PNG bytes of a board at 2x, rendered from its SVG.
    fn board_png(&self, m: usize, board: &str) -> Result<Vec<u8>, String> {
        let svg = std::fs::read_to_string(self.board_path(m, board)).map_err(|e| e.to_string())?;
        let (w, h, px) = matchhub::render::rasterize(&svg, 2.0).map_err(|e| e.to_string())?;
        let img = image::RgbaImage::from_raw(w, h, px).ok_or("bad image size")?;
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok(out.into_inner())
    }

    fn export_name(&self, m: usize, board: &str, kind: ExportKind) -> String {
        format!("{}_{board}.{}", self.lib.entries[m].s.id, kind.ext())
    }

    /// The bytes of an export: the board as PNG (2x) or as a one-page PDF.
    pub fn export_bytes(&self, m: usize, board: &str, kind: ExportKind) -> Result<Vec<u8>, String> {
        match kind {
            ExportKind::Png => self.board_png(m, board),
            ExportKind::Pdf => self.board_pdf(m, board),
        }
    }

    /// A one-page PDF of the board: the 2x raster on a page of the board's own size.
    fn board_pdf(&self, m: usize, board: &str) -> Result<Vec<u8>, String> {
        let png = self.board_png(m, board)?;
        let img = image::load_from_memory(&png).map_err(|e| e.to_string())?.to_rgb8();
        let title = self.lib.entries[m].s.boards.iter().find(|b| b.id == board).map(|b| b.title.clone()).unwrap_or_else(|| board.to_string());
        Ok(matchhub::render::pdf::image_pdf(img.as_raw(), img.width(), img.height(), 2.0, &title))
    }

    /// Writes the file next to the app's data (desktop, and Android older than 10); `reveal` shows it in Finder.
    fn export_to_folder(&mut self, ctx: &egui::Context, m: usize, board: &str, kind: ExportKind, reveal: bool) {
        #[allow(unused_mut)]
        let mut dir = self.root.join("exports");
        #[cfg(target_os = "android")]
        if let Some(p) = self.android.as_ref().and_then(|a| a.external_data_path()) {
            dir = p.join("exports");
        }
        let _ = std::fs::create_dir_all(&dir);
        let out = dir.join(self.export_name(m, board, kind));
        match self.export_bytes(m, board, kind).and_then(|b| std::fs::write(&out, b).map_err(|e| e.to_string())) {
            Ok(()) => {
                let shown = reveal && reveal_in_file_manager(&out);
                self.toast(ctx, &format!("Saved to {}{}", out.display(), if shown { " and shown in the file manager" } else { "" }));
            }
            Err(e) => self.toast(ctx, &format!("Export failed: {e}")),
        }
    }

    /// Menu under the share icon, on a phone a bottom sheet: save as PNG or PDF (and show in Finder), Android gallery and share, cancel.
    fn export_sheet(&mut self, ui: &mut Ui, m: usize, board: &str, full: Rect) {
        let android = cfg!(target_os = "android");
        let reveal_label = reveal_label();
        let rows = if android { 4.0 } else { 3.0 + reveal_label.is_some() as u32 as f32 };
        // a phone: a sheet from the bottom edge; a computer: a small menu under the share icon that opened it
        let menu = self.class != crate::layout::Class::Compact;
        let k = text_scale_pct() as f32 / 100.0;
        let row_h = 60.0 * k;
        let sheet = if menu {
            Rect::from_min_size(egui::pos2(full.right() - 16.0 - 340.0 * k, full.top() + 54.0), Vec2::new(340.0 * k, (rows - 1.0) * row_h + 16.0))
        } else {
            Rect::from_min_max(egui::pos2(full.left(), (full.bottom() - rows * row_h - 40.0).max(full.top())), full.max)
        };
        // pressing outside closes it
        if ui.interact(full, ui.scope_id().with("export_scrim"), Sense::click()).clicked() {
            self.viewer.show_export = false;
        }
        ui.interact(sheet, ui.scope_id().with("export_sheet"), Sense::click());
        if menu {
            ui.painter().rect_filled(full, 0.0, crate::style::alpha(crate::style::BG_BASE, 90));
            ui.painter().rect_filled(sheet, 20.0, BG_CONTROL);
            ui.painter().rect_stroke(sheet, 20.0, Stroke::new(1.0, BORDER_SUBTLE), egui::StrokeKind::Inside);
        } else {
            ui.painter().rect_filled(full, 0.0, crate::style::alpha(crate::style::BG_BASE, 140));
            ui.painter().rect_filled(sheet, egui::CornerRadius { nw: 22, ne: 22, sw: 0, se: 0 }, BG_SIDEBAR);
            ui.painter().line_segment([sheet.left_top() + Vec2::new(sheet.width() / 2.0 - 24.0, 10.0), sheet.left_top() + Vec2::new(sheet.width() / 2.0 + 24.0, 10.0)], Stroke::new(4.0, BORDER_SUBTLE));
        }
        let mut su = ui.new_child(egui::UiBuilder::new().max_rect(sheet.shrink(8.0)));
        su.spacing_mut().item_spacing.y = 0.0;
        if !menu {
            su.add_space(16.0);
        }
        let w = su.available_width();
        let row = |ui: &mut Ui, label: &str, hint: &str| -> bool {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            let t = hover(ui, &resp);
            let p = ui.painter();
            p.rect_filled(r, 14.0, alpha(BG_HOVER, (t * 255.0) as u8));
            let icon = match label {
                "Save as PDF" => crate::icon::FILE_TEXT,
                "Cancel" => crate::icon::X,
                l if l.starts_with("Save") && !l.contains("show") => crate::icon::DOWNLOAD_SIMPLE,
                l if l.starts_with("Share") => crate::icon::EXPORT,
                _ => crate::icon::FOLDER_OPEN,
            };
            crate::icon::paint(p, egui::pos2(r.left() + 26.0, r.center().y), icon, 21.0, false, mix(ACCENT, TEXT_SECONDARY, (t * 100.0) as u32));
            let x = r.left() + 52.0;
            let y = r.center().y;
            if hint.is_empty() {
                p.text(egui::pos2(x, y), egui::Align2::LEFT_CENTER, label, semi(14.5), TEXT_PRIMARY);
            } else {
                p.text(egui::pos2(x, y - 9.0 * k), egui::Align2::LEFT_CENTER, label, semi(14.5), TEXT_PRIMARY);
                let g = super::one_line(ui, hint, body(11.5), TEXT_SECONDARY, r.right() - x - 8.0);
                p.galley(egui::pos2(x, y + 10.0 * k - g.size().y / 2.0), g, TEXT_SECONDARY);
            }
            resp.clicked()
        };
        let ctx = ui.ctx().clone();
        if row(&mut su, if android { "Save to Pictures" } else { "Save as PNG" }, if android { "Pictures/DataHub, shows up in your gallery" } else { "PNG at 2x, in the exports folder" }) {
            self.viewer.show_export = false;
            #[cfg(target_os = "android")]
            {
                let name = self.export_name(m, board, ExportKind::Png);
                let saved = self.board_png(m, board).ok().and_then(|png| self.android.as_ref().and_then(|a| crate::android_bridge::save_png_to_pictures(a, &name, &png)));
                match saved {
                    Some(_) => self.toast(&ctx, "Saved to Pictures/DataHub"),
                    None => self.export_to_folder(&ctx, m, board, ExportKind::Png, false),
                }
            }
            #[cfg(not(target_os = "android"))]
            self.export_to_folder(&ctx, m, board, ExportKind::Png, false);
        }
        if row(&mut su, "Save as PDF", "One page the size of the board, in the exports folder") {
            self.viewer.show_export = false;
            self.export_to_folder(&ctx, m, board, ExportKind::Pdf, false);
        }
        if let Some((label, hint)) = &reveal_label {
            if row(&mut su, label, hint) {
                self.viewer.show_export = false;
                self.export_to_folder(&ctx, m, board, ExportKind::Png, true);
            }
        }
        if android && row(&mut su, "Share…", "Send it to Drive, Files, a chat or any other app") {
            self.viewer.show_export = false;
            #[cfg(target_os = "android")]
            {
                let name = self.export_name(m, board, ExportKind::Png);
                let ok = self.board_png(m, board).ok().and_then(|png| self.android.as_ref().and_then(|a| crate::android_bridge::save_png_to_pictures(a, &name, &png).and_then(|uri| crate::android_bridge::share_png(a, &uri))));
                if ok.is_none() {
                    self.toast(&ctx, "Could not open the share sheet");
                }
            }
        }
        if !menu && row(&mut su, "Cancel", "") {
            self.viewer.show_export = false;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ExportKind {
    Png,
    Pdf,
}

impl ExportKind {
    pub fn ext(self) -> &'static str {
        match self {
            ExportKind::Png => "png",
            ExportKind::Pdf => "pdf",
        }
    }
}

/// The command that shows a file in the system's file manager: Finder on macOS, Explorer on Windows, none elsewhere.
pub fn reveal_command(os: &str, path: &std::path::Path) -> Option<(&'static str, Vec<String>)> {
    match os {
        "macos" => Some(("open", vec!["-R".into(), path.display().to_string()])),
        "windows" => Some(("explorer", vec![format!("/select,{}", path.display())])),
        _ => None,
    }
}

/// Shows `path` in Finder (macOS) or Explorer (Windows); false where there is no such command or it failed to start.
pub fn reveal_in_file_manager(path: &std::path::Path) -> bool {
    match reveal_command(std::env::consts::OS, path) {
        Some((cmd, args)) => std::process::Command::new(cmd).args(args).spawn().is_ok(),
        None => false,
    }
}

/// The sheet row that saves and then shows the file, where the system has a file manager command.
fn reveal_label() -> Option<(String, String)> {
    match std::env::consts::OS {
        "macos" => Some(("Save PNG and show in Finder".into(), "Saves, then reveals the file in Finder".into())),
        "windows" => Some(("Save PNG and show in Explorer".into(), "Saves, then reveals the file in Explorer".into())),
        _ => None,
    }
}

#[cfg(test)]
mod export_tests {
    use super::*;
    #[test]
    fn finder_and_explorer_commands() {
        let p = std::path::Path::new("/Users/me/Data Hub/exports/a b.png");
        let (cmd, args) = reveal_command("macos", p).unwrap();
        assert_eq!((cmd, args.as_slice()), ("open", &["-R".to_string(), p.display().to_string()][..]));
        let (cmd, args) = reveal_command("windows", p).unwrap();
        assert_eq!(cmd, "explorer");
        assert!(args[0].starts_with("/select,"));
        assert!(reveal_command("linux", p).is_none());
        assert_eq!(ExportKind::Pdf.ext(), "pdf");
    }
}

/// "metric_version" -> "Metric version"
fn sentence(k: &str) -> String {
    let t = k.replace('_', " ").replace("psxg", "xGOT").replace("vaep", "VAEP");
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
