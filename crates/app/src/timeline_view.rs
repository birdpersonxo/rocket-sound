//! The keyframe editor.
//!
//! * Click a name on the left to edit that setting's curve.
//! * Drag in the ruler to move the playhead.
//! * Double-click the graph to add a key. Drag keys and their round handles.
//! * Delete removes the selected key.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use rocket_timeline::curve::{Point, bezier, bezier_points};
use rocket_timeline::{Key, Setting, Timeline};

const RULER_HEIGHT: f32 = 22.0;
/// How close the mouse must be to grab something, in pixels.
const GRAB: f32 = 9.0;

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Playhead,
    Key,
    HandleIn,
    HandleOut,
}

pub struct TimelineView {
    setting: Setting,
    selected_key: Option<usize>,
    drag: Option<Drag>,
}

impl Default for TimelineView {
    fn default() -> Self {
        Self { setting: Setting::Throttle, selected_key: None, drag: None }
    }
}

/// Converts between (seconds, value) and pixels.
struct Scale {
    graph: Rect,
    duration: f64,
    min: f64,
    max: f64,
}

impl Scale {
    fn x(&self, time: f64) -> f32 {
        self.graph.left() + (time / self.duration) as f32 * self.graph.width()
    }
    fn to_screen(&self, (time, value): Point) -> Pos2 {
        let t = (value - self.min) / (self.max - self.min);
        pos2(self.x(time), self.graph.bottom() - t as f32 * self.graph.height())
    }
    fn time_and_value(&self, p: Pos2) -> Point {
        let x = (p.x - self.graph.left()) / self.graph.width();
        let y = (self.graph.bottom() - p.y) / self.graph.height();
        (x as f64 * self.duration, self.min + y as f64 * (self.max - self.min))
    }
}

impl TimelineView {
    pub fn select(&mut self, setting: Setting) {
        self.setting = setting;
        self.selected_key = None;
        self.drag = None;
    }

    /// Returns a time if the user moved the playhead.
    pub fn show(&mut self, ui: &mut Ui, timeline: &mut Timeline, playhead: f64) -> Option<f64> {
        let mut seek = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(130.0);
                self.setting_list(ui, timeline);
            });
            seek = self.graph(ui, timeline, playhead);
        });
        seek
    }

    fn setting_list(&mut self, ui: &mut Ui, timeline: &mut Timeline) {
        ui.spacing_mut().item_spacing.y = 1.0;
        for setting in Setting::all() {
            let keys = timeline.curve(setting).keys().len();
            let text = match keys {
                0 => setting.name().to_owned(),
                _ => format!("{} ({keys})", setting.name()),
            };
            if ui.selectable_label(self.setting == setting, text).clicked() {
                self.select(setting);
            }
        }
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.y = 4.0;
        let has_keys = !timeline.curve(self.setting).keys().is_empty();
        if ui
            .add_enabled(self.selected_key.is_some(), egui::Button::new("Delete key"))
            .clicked()
        {
            self.delete_selected(timeline);
        }
        if ui
            .add_enabled(has_keys, egui::Button::new("Clear curve"))
            .on_hover_text("Remove every key, so the slider sets one steady value")
            .clicked()
        {
            timeline.curve_mut(self.setting).clear();
            self.selected_key = None;
        }
    }

    fn delete_selected(&mut self, timeline: &mut Timeline) {
        if let Some(index) = self.selected_key.take() {
            timeline.curve_mut(self.setting).remove(index);
        }
    }

    fn graph(&mut self, ui: &mut Ui, timeline: &mut Timeline, playhead: f64) -> Option<f64> {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = response.rect;
        let (min, max) = self.setting.range();
        let scale = Scale {
            // Room for the ruler on top and the value labels on the left.
            graph: Rect::from_min_max(area.min + vec2(56.0, RULER_HEIGHT + 10.0), area.max - vec2(14.0, 14.0)),
            duration: timeline.duration,
            min,
            max,
        };

        // The number of keys can change elsewhere (Ignite, Clear, presets).
        let count = timeline.curve(self.setting).keys().len();
        self.selected_key = self.selected_key.filter(|&i| i < count);

        let seek = self.interact(ui, &response, timeline, &scale);
        self.paint(ui, &painter, timeline, &scale, playhead);
        seek
    }

    fn interact(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        timeline: &mut Timeline,
        scale: &Scale,
    ) -> Option<f64> {
        let in_ruler = |p: Pos2| p.y < scale.graph.top() - 6.0;
        let mouse = response.interact_pointer_pos();

        // Pressing the button picks up whatever is under the mouse.
        if response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(p) = mouse
        {
            // Take focus from any slider, so Delete and Space work here.
            ui.ctx().memory_mut(|m| m.stop_text_input());
            self.drag = if in_ruler(p) { Some(Drag::Playhead) } else { self.pick(timeline, scale, p) };
        }

        if response.double_clicked()
            && let Some(p) = mouse
            && !in_ruler(p)
            && self.selected_key.is_none()
        {
            let (time, value) = scale.time_and_value(p);
            let key = Key::smooth(
                time.clamp(0.0, scale.duration),
                value.clamp(scale.min, scale.max),
                scale.duration * 0.04,
            );
            self.selected_key = Some(timeline.curve_mut(self.setting).insert(key));
        }

        let mut seek = None;
        if let (Some(drag), Some(p)) = (self.drag, mouse) {
            if drag == Drag::Playhead {
                seek = Some(scale.time_and_value(p).0.clamp(0.0, scale.duration));
            } else if let Some(index) = self.selected_key
                && response.dragged()
            {
                let mut key = timeline.curve(self.setting).keys()[index];
                let (time, value) = scale.time_and_value(p);
                match drag {
                    Drag::Key => {
                        key.time = time.clamp(0.0, scale.duration);
                        key.value = value.clamp(scale.min, scale.max);
                    }
                    Drag::HandleIn => key.handle_in = (time - key.time, value - key.value),
                    Drag::HandleOut => key.handle_out = (time - key.time, value - key.value),
                    Drag::Playhead => {}
                }
                timeline.curve_mut(self.setting).set(index, key);
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.drag = None;
        }

        // Delete, unless a text field is being edited.
        if ui.ctx().memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
            self.delete_selected(timeline);
        }
        seek
    }

    /// What is under the mouse? Also updates the selected key.
    fn pick(&mut self, timeline: &Timeline, scale: &Scale, p: Pos2) -> Option<Drag> {
        let keys = timeline.curve(self.setting).keys();
        let near = |point: Point| scale.to_screen(point).distance(p) < GRAB;

        // Keys first, so a short handle can never hide its key.
        if let Some(index) = keys.iter().position(|k| near((k.time, k.value))) {
            self.selected_key = Some(index);
            return Some(Drag::Key);
        }
        if let Some(k) = self.selected_key.map(|i| keys[i]) {
            if near(offset(&k, k.handle_in)) {
                return Some(Drag::HandleIn);
            }
            if near(offset(&k, k.handle_out)) {
                return Some(Drag::HandleOut);
            }
        }
        self.selected_key = None;
        None
    }

    fn paint(&self, ui: &Ui, painter: &egui::Painter, timeline: &Timeline, scale: &Scale, playhead: f64) {
        let visuals = ui.visuals();
        let grid = Stroke::new(1.0, visuals.weak_text_color().gamma_multiply(0.3));
        let (text, accent) = (visuals.text_color(), visuals.warn_fg_color);
        let font = FontId::proportional(12.0);
        let graph = scale.graph;
        painter.rect_filled(graph, 0.0, visuals.extreme_bg_color);

        // Ruler: pick a step that leaves room for the numbers.
        let step = [0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0]
            .into_iter()
            .find(|s| scale.x(*s) - scale.x(0.0) >= 45.0)
            .unwrap_or(120.0);
        for i in 0..=(scale.duration / step + 1e-6) as usize {
            let time = i as f64 * step;
            painter.vline(scale.x(time), graph.y_range(), grid);
            let at = pos2(scale.x(time), graph.top() - 8.0);
            painter.text(at, Align2::CENTER_BOTTOM, format!("{time} s"), font.clone(), text);
        }
        for part in [0.0, 0.5, 1.0] {
            let value = scale.min + part * (scale.max - scale.min);
            let y = scale.to_screen((0.0, value)).y;
            painter.hline(graph.x_range(), y, grid);
            let at = pos2(graph.left() - 6.0, y);
            painter.text(at, Align2::RIGHT_CENTER, label(self.setting, value), font.clone(), text);
        }

        self.paint_curve(painter, timeline, scale, accent, visuals.strong_text_color());

        let x = scale.x(playhead);
        let line = Stroke::new(1.5, visuals.strong_text_color());
        painter.vline(x, graph.top() - 8.0..=graph.bottom(), line);
        painter.circle_filled(pos2(x, graph.top() - 6.0), 4.5, visuals.strong_text_color());

        if timeline.curve(self.setting).keys().is_empty() {
            painter.text(
                graph.center_top() + vec2(0.0, 12.0),
                Align2::CENTER_TOP,
                "Steady value from the slider. Double-click to add a keyframe.",
                FontId::proportional(13.0),
                text,
            );
        }
    }

    fn paint_curve(&self, painter: &egui::Painter, timeline: &Timeline, scale: &Scale, accent: Color32, selected: Color32) {
        let keys = timeline.curve(self.setting).keys();
        // Curves that overshoot, and keys past the end, stay inside the graph.
        let painter = painter.with_clip_rect(scale.graph.expand(8.0));
        let line = Stroke::new(2.0, accent);

        // Outside the keys the value holds.
        let at_start = self.setting.get(&timeline.params_at(0.0));
        let at_end = self.setting.get(&timeline.params_at(f64::MAX));
        let (first, last) = match (keys.first(), keys.last()) {
            (Some(first), Some(last)) => (first.time, last.time),
            _ => (scale.duration, scale.duration),
        };
        let hold = |from: f64, to: f64, value: f64| {
            painter.line_segment([scale.to_screen((from, value)), scale.to_screen((to, value))], line);
        };
        hold(0.0, first, at_start);
        hold(last, scale.duration.max(last), at_end);

        for pair in keys.windows(2) {
            let [a, b, c, d] = bezier_points(&pair[0], &pair[1]);
            let points = (0..=48)
                .map(|i| {
                    let u = i as f64 / 48.0;
                    let value = bezier(a.1, b.1, c.1, d.1, u).clamp(scale.min, scale.max);
                    scale.to_screen((bezier(a.0, b.0, c.0, d.0, u), value))
                })
                .collect();
            painter.line(points, line);
        }

        if let Some(k) = self.selected_key.map(|i| keys[i]) {
            let center = scale.to_screen((k.time, k.value));
            for handle in [k.handle_in, k.handle_out] {
                let end = scale.to_screen(offset(&k, handle));
                painter.line_segment([center, end], Stroke::new(1.0, selected));
                painter.circle_filled(end, 4.0, selected);
            }
        }
        for (i, k) in keys.iter().enumerate() {
            let color = if self.selected_key == Some(i) { selected } else { accent };
            let square = Rect::from_center_size(scale.to_screen((k.time, k.value)), vec2(9.0, 9.0));
            painter.rect_filled(square, 1.0, color);
        }
    }
}

fn offset(key: &Key, handle: Point) -> Point {
    (key.time + handle.0, key.value + handle.1)
}

fn label(setting: Setting, value: f64) -> String {
    match setting {
        _ if setting.is_percent() => format!("{:.0}%", value * 100.0),
        Setting::NozzleDiameter => format!("{value:.1} m"),
        Setting::Distance => format!("{value:.0} km"),
        _ => format!("{value:.0}"),
    }
}
