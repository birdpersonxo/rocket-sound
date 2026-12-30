//! The window: settings on the left, the sound's frequency shape on the right,
//! and the timeline along the bottom.

// Don't open a console window behind the app in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod project_file;
mod spectrum_view;
mod timeline_view;

use eframe::egui;
use rocket_audio::AudioOutput;
use rocket_cinema::CinemaParams;
use rocket_dsp::EngineParams;
use rocket_export::Export;
use rocket_timeline::{Params, Setting, Timeline};
use spectrum_view::LiveSpectrum;
use std::path::PathBuf;
use std::time::Duration;
use timeline_view::TimelineView;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1080.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Rocket Sound",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            Ok(Box::new(RocketApp::new()))
        }),
    )
}

/// A timeline and the project file it belongs to. Undo brings back both, so
/// undoing "Open" can't make Save write into the wrong file.
type Version = (Timeline, Option<PathBuf>);

struct RocketApp {
    timeline: Timeline,
    /// What the audio thread has, so we only send changes.
    sent_timeline: Timeline,
    /// Earlier versions, for undo. The last one is the most recent.
    history: Vec<Version>,
    /// The timeline when the mouse was last up, so one drag is one undo step.
    settled: Version,
    timeline_view: TimelineView,
    /// Seconds.
    playhead: f64,
    looping: bool,
    volume_db: f32,
    audio: Result<AudioOutput, String>,
    meter: f32,
    spectrum: LiveSpectrum,
    export: Option<Export>,
    /// How the last save, open or export went.
    message: Option<Result<String, String>>,
    /// The project file, once there is one.
    project: Option<PathBuf>,
    /// The timeline as it was last saved, opened or loaded.
    saved: Timeline,
    window_title: String,
    /// Show the question "save before closing?"
    asking_to_close: bool,
    #[cfg(feature = "visual")]
    show_visual: bool,
}

impl RocketApp {
    fn new() -> Self {
        let timeline = Timeline::default();
        Self {
            audio: AudioOutput::start(timeline.clone()),
            sent_timeline: timeline.clone(),
            settled: (timeline.clone(), None),
            saved: timeline.clone(),
            history: Vec::new(),
            timeline,
            timeline_view: TimelineView::default(),
            playhead: 0.0,
            looping: false,
            volume_db: -6.0,
            meter: 0.0,
            spectrum: LiveSpectrum::default(),
            export: None,
            message: None,
            project: None,
            window_title: String::new(),
            asking_to_close: false,
            #[cfg(feature = "visual")]
            show_visual: true,
        }
    }

    fn is_playing(&self) -> bool {
        self.audio.as_ref().is_ok_and(|a| a.is_playing())
    }

    fn toggle_play(&mut self) {
        let Ok(audio) = &self.audio else { return };
        if audio.is_playing() {
            audio.pause();
        } else {
            // At the end, Play starts over.
            if self.playhead >= self.timeline.duration - 0.01 {
                self.playhead = 0.0;
            }
            audio.play_from(self.playhead);
        }
    }

    fn remember_changes(&mut self, ctx: &egui::Context) {
        if self.timeline != self.settled.0 && !ctx.input(|i| i.pointer.any_down()) {
            let before = std::mem::replace(&mut self.settled, (self.timeline.clone(), self.project.clone()));
            self.history.push(before);
            if self.history.len() > 200 {
                self.history.remove(0);
            }
        }
    }

    fn undo(&mut self) {
        if let Some(before) = self.history.pop() {
            (self.timeline, self.project) = before.clone();
            self.settled = before;
        }
    }

    /// Replaces the timeline. `project` is the file it came from.
    fn show_timeline(&mut self, timeline: Timeline, project: Option<PathBuf>) {
        self.saved = timeline.clone();
        self.timeline = timeline;
        // A scene has no file yet, so saving it can't overwrite your project.
        self.project = project;
        self.timeline_view.select(Setting::Throttle);
        self.seek(0.0);
    }

    fn open_project(&mut self) {
        let Some(path) = project_file::ask_open() else { return };
        match project_file::read(&path) {
            Ok(timeline) => {
                self.message = None;
                self.show_timeline(timeline, Some(path));
            }
            Err(error) => self.message = Some(Err(error)),
        }
    }

    /// Asks for a name the first time. Returns true once it is saved.
    fn save_project(&mut self) -> bool {
        let Some(path) = self.project.clone().or_else(project_file::ask_save) else { return false };
        match project_file::write(&path, &self.timeline) {
            Ok(()) => {
                self.message = Some(Ok(format!("Saved {}", path.display())));
                // The versions we can undo to now belong to this file too.
                let old = self.project.replace(path);
                for version in self.history.iter_mut().rev().take_while(|v| v.1 == old) {
                    version.1 = self.project.clone();
                }
                self.settled.1 = self.project.clone();
                self.saved = self.timeline.clone();
                true
            }
            Err(error) => {
                self.message = Some(Err(error));
                false
            }
        }
    }

    /// Puts the project name in the title bar, with a * if it has changes.
    fn update_title(&mut self, ctx: &egui::Context) {
        let name = self.project.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy());
        let star = if self.timeline != self.saved { "*" } else { "" };
        let title = format!("{}{star} - Rocket Sound", name.as_deref().unwrap_or("Untitled"));
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }

    /// Closing the window with unsaved changes asks first.
    fn guard_close(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.timeline != self.saved {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.asking_to_close = true;
        }
        if !self.asking_to_close {
            return;
        }
        let mut close = false;
        egui::Modal::new(egui::Id::unique("close")).show(ctx, |ui| {
            ui.heading("Save your changes?");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    close = self.save_project();
                    self.asking_to_close = false;
                }
                if ui.button("Don't save").clicked() {
                    self.saved = self.timeline.clone(); // so we don't ask again
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    self.asking_to_close = false;
                }
            });
        });
        if close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn seek(&mut self, seconds: f64) {
        self.playhead = seconds.clamp(0.0, self.timeline.duration);
        if let Ok(audio) = &self.audio {
            audio.seek(self.playhead);
        }
    }

    /// Send changes to the audio thread and read the meter back.
    fn sync_audio(&mut self, dt: f32) {
        if self.audio.as_ref().is_ok_and(|a| a.has_failed()) {
            self.audio = Err("The sound device stopped".into());
        }
        let Ok(audio) = &self.audio else {
            self.meter = 0.0;
            return;
        };
        if self.timeline != self.sent_timeline && audio.set_timeline(&self.timeline) {
            self.sent_timeline = self.timeline.clone();
        }
        // Decibels to a multiplier: every 20 dB is a factor of 10.
        audio.set_volume(10f32.powf(self.volume_db / 20.0));
        // Jump up to new peaks, then fall back slowly so the eye can follow.
        self.spectrum.update(audio, dt as f64);
        self.meter = audio.take_peak().max(self.meter * (-4.0 * dt).exp());
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.5; // so every slider fits
        ui.add_space(8.0);
        if let Err(message) = &self.audio {
            ui.colored_label(ui.visuals().error_fg_color, message);
            if ui.button("Try again").clicked() {
                self.audio = AudioOutput::start(self.timeline.clone());
                self.sent_timeline = self.timeline.clone();
                if let Ok(audio) = &self.audio {
                    audio.set_looping(self.looping);
                }
            }
            ui.separator();
        }

        ui.heading("Engine");
        ui.horizontal(|ui| {
            for (name, engine) in [
                ("Starship", EngineParams::STARSHIP),
                ("Falcon 9", EngineParams::FALCON_9),
                ("Small motor", EngineParams::SMALL_MOTOR),
            ] {
                let hint = format!(
                    "{:.0} × {:.2} m engines, {:.0} m/s exhaust",
                    engine.engine_count, engine.nozzle_diameter, engine.exhaust_velocity
                );
                if ui.button(name).on_hover_text(hint).clicked() {
                    // Leave the rest, such as throttle and crackle: that is performance.
                    let rocket = [Setting::EngineCount, Setting::NozzleDiameter, Setting::ExhaustVelocity];
                    self.load(&rocket, &Params { engine, ..self.timeline.base });
                }
            }
        });
        for setting in Setting::ENGINE {
            self.setting_row(ui, setting);
        }

        ui.add_space(8.0);
        ui.heading("Cinematic");
        ui.horizontal(|ui| {
            for (name, hint, cinema) in [
                ("Off", "Only the realistic engine", CinemaParams::REAL),
                ("Epic", "Heavy and dense movie rocket", CinemaParams::EPIC),
                ("Earthquake", "As much bass as it can carry", CinemaParams::EARTHQUAKE),
                ("Fighter jet", "The whine and howl lead", CinemaParams::FIGHTER),
            ] {
                if ui.button(name).on_hover_text(hint).clicked() {
                    self.load(&Setting::CINEMA, &Params { cinema, ..self.timeline.base });
                }
            }
        });
        for setting in Setting::CINEMA {
            self.setting_row(ui, setting);
        }
    }

    /// Sets steady values, replacing any keyframes on these settings.
    fn load(&mut self, settings: &[Setting], values: &Params) {
        for &setting in settings {
            self.timeline.curve_mut(setting).clear();
            setting.set(&mut self.timeline.base, setting.get(values));
        }
    }

    /// One slider. Without keyframes it sets the value for the whole timeline.
    /// With keyframes it shows the value at the playhead, and moving it sets a
    /// keyframe there.
    fn setting_row(&mut self, ui: &mut egui::Ui, setting: Setting) {
        let animated = !self.timeline.curve(setting).keys().is_empty();
        let mut value = setting.get(&self.timeline.params_at(self.playhead));

        ui.horizontal(|ui| {
            // Animated settings have an orange name, like their curves.
            let mut name = egui::RichText::new(setting.name());
            if animated {
                name = name.color(ui.visuals().warn_fg_color);
            }
            let size = egui::vec2(92.0, 20.0);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            let label = ui.allocate_ui_with_layout(size, layout, |ui| {
                ui.set_min_width(size.x);
                ui.label(name)
            });
            label.inner.on_hover_text(if animated {
                format!("{}\nAnimated: moving the slider sets a keyframe at the playhead", about(setting))
            } else {
                about(setting).to_owned()
            });

            // While playing, the keyframes are in charge.
            let can_edit = !(animated && self.is_playing());
            if ui.add_enabled(can_edit, slider(setting, &mut value)).changed() {
                if animated {
                    self.timeline.curve_mut(setting).set_value_at(self.playhead, value);
                } else {
                    setting.set(&mut self.timeline.base, value);
                }
            }
            let key = ui.button("Key").on_hover_text("Add a keyframe at the playhead");
            if key.clicked() {
                self.timeline.curve_mut(setting).set_value_at(self.playhead, value);
                self.timeline_view.select(setting);
            }
        });
    }

    /// Asks where to save, then exports in the background.
    fn start_export(&mut self) {
        let path = rfd::FileDialog::new()
            .set_title("Export sound")
            .add_filter("WAV sound", &["wav"])
            .set_file_name("rocket.wav")
            .save_file();
        if let Some(path) = path {
            self.message = None;
            self.export = Some(Export::start(self.timeline.clone(), path));
        }
    }

    /// Scenes, listening volume and export.
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Open...").on_hover_text("Open a project (Ctrl+O)").clicked() {
                self.open_project();
            }
            if ui.button("Save").on_hover_text("Save the project (Ctrl+S)").clicked() {
                self.save_project();
            }
            ui.separator();
            ui.strong("Scene");
            for (name, hint, scene) in [
                (
                    "New",
                    "A clean start: engine off, no keyframes, no effects",
                    Timeline::empty as fn() -> Timeline,
                ),
                ("Starship", "A short burn, close and cinematic", Timeline::default),
                (
                    "Falcon Heavy flight",
                    "Deep and tearing, from far away. Tuned to a real recording",
                    Timeline::falcon_heavy_flight,
                ),
            ] {
                let hint = format!("{hint}.\nReplaces the whole timeline (Undo brings it back)");
                if ui.button(name).on_hover_text(hint).clicked() {
                    self.show_timeline(scene(), None);
                }
            }
            ui.separator();

            ui.strong("Volume");
            ui.add(egui::Slider::new(&mut self.volume_db, -60.0..=12.0).fixed_decimals(0).suffix(" dB"))
                .on_hover_text("Only for listening. It does not change the exported file.");
            self.level_meter(ui);
            ui.separator();

            self.export_controls(ui);
        });
        ui.add_space(4.0);
    }

    fn level_meter(&self, ui: &mut egui::Ui) {
        let db = 20.0 * self.meter.max(1e-6).log10();
        let text = match db {
            _ if db <= -60.0 => "silent".to_owned(),
            _ if db > 0.0 => "too loud".to_owned(),
            _ => format!("{db:.0} dB"),
        };
        let mut bar = egui::ProgressBar::new((db + 60.0) / 60.0).desired_width(120.0).text(text);
        if db > 0.0 {
            bar = bar.fill(ui.visuals().error_fg_color.gamma_multiply(0.6));
        }
        ui.add(bar);
    }

    fn export_controls(&mut self, ui: &mut egui::Ui) {
        if let Some(export) = &mut self.export {
            ui.add(egui::ProgressBar::new(export.progress()).desired_width(120.0).show_percentage());
            if ui.button("Cancel").clicked() {
                export.cancel();
            }
            if let Some(result) = export.result() {
                self.message = Some(result.map(|path| format!("Saved {}", path.display())));
                self.export = None;
            }
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            return;
        }
        let hint = "The whole timeline as stereo, 96 kHz, 32-bit float";
        if ui.button("Export WAV...").on_hover_text(hint).clicked() {
            self.start_export();
        }
        // Long paths are cut short; hover to see all of it.
        match &self.message {
            Some(Ok(message)) => {
                ui.add(egui::Label::new(message).truncate());
            }
            Some(Err(message)) => {
                let text = egui::RichText::new(message).color(ui.visuals().error_fg_color);
                ui.add(egui::Label::new(text).truncate());
            }
            None => {}
        }
    }

    #[cfg(feature = "visual")]
    fn visual_scene(&self) -> rocket_visual::Scene {
        let Params { engine: p, cinema } = self.timeline.params_at(self.playhead);
        // The meter includes the listening volume: take that out again. Then
        // -40 dB is empty and 0 dB is full.
        let level = if self.is_playing() {
            let db = 20.0 * self.meter.max(1e-6).log10() - self.volume_db;
            ((db + 40.0) / 40.0).clamp(0.0, 1.0) as f64
        } else {
            0.0
        };
        rocket_visual::Scene {
            time: self.playhead,
            duration: self.timeline.duration,
            level,
            throttle: p.throttle,
            engine_count: p.engine_count,
            jet_size: p.jet_size(),
            exhaust_velocity: p.exhaust_velocity,
            peak_frequency: p.peak_frequency(),
            rumble: p.rumble,
            bass: (cinema.sub + cinema.weight + cinema.quake) / 3.0,
            crackle: p.crackle,
            shocks: p.shocks,
            distance: p.distance,
        }
    }

    fn spectrum_panel(&self, ui: &mut egui::Ui) {
        let p = self.timeline.params_at(self.playhead).engine;
        let f_peak = p.peak_frequency();
        ui.heading("What is in the sound");
        ui.weak("Orange: the formula for the realistic roar.  Blue: the real sound right now.");
        ui.label(format!(
            "size = {:.2} m × √{:.0} = {:.1} m      f = {} × {:.0} / {:.1} = {f_peak:.0} Hz",
            p.nozzle_diameter,
            p.engine_count,
            p.jet_size(),
            rocket_dsp::engine::STROUHAL,
            p.exhaust_velocity,
            p.jet_size(),
        ));
        spectrum_view::show(ui, f_peak, &self.spectrum);
    }

    fn timeline_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let label = if self.is_playing() { "Pause" } else { "Play" };
            let play = egui::Button::new(label).min_size(egui::vec2(70.0, 28.0));
            if ui.add_enabled(self.audio.is_ok(), play).on_hover_text("Space").clicked() {
                self.toggle_play();
            }
            if ui.button("Back to start").clicked() {
                self.seek(0.0);
            }
            if ui.checkbox(&mut self.looping, "Loop").changed()
                && let Ok(audio) = &self.audio
            {
                audio.set_looping(self.looping);
            }
            ui.separator();
            ui.monospace(format!("{:6.2} s", self.playhead));
            ui.label("of");
            let mut duration = self.timeline.duration;
            let drag = egui::DragValue::new(&mut duration).range(1.0..=600.0).speed(0.1);
            if ui.add(drag.fixed_decimals(1).suffix(" s")).changed() {
                self.timeline.duration = duration;
                if self.playhead > duration {
                    self.seek(duration);
                }
            }
            ui.separator();
            if ui.button("Ignite here").on_hover_text("Start the engine at the playhead").clicked() {
                self.timeline.ignite(self.playhead, 1.0);
                self.timeline_view.select(Setting::Throttle);
            }
            if ui.button("Shut down here").on_hover_text("Stop the engine at the playhead").clicked() {
                self.timeline.shut_down(self.playhead);
                self.timeline_view.select(Setting::Throttle);
            }
            ui.separator();
            let undo = egui::Button::new("Undo");
            if ui.add_enabled(!self.history.is_empty(), undo).on_hover_text("Ctrl+Z").clicked() {
                self.undo();
            }
            #[cfg(feature = "visual")]
            {
                ui.separator();
                ui.checkbox(&mut self.show_visual, "Picture");
            }
        });
        ui.add_space(4.0);
        if let Some(time) = self.timeline_view.show(ui, &mut self.timeline, self.playhead) {
            self.seek(time);
        }
    }
}

fn about(setting: Setting) -> &'static str {
    match setting {
        Setting::Throttle => "0% is off, 100% is full thrust",
        Setting::EngineCount => "Fewer engines sound smaller, higher and quieter",
        Setting::NozzleDiameter => "Width of one nozzle. Smaller sounds higher and quieter",
        Setting::ExhaustVelocity => "Faster exhaust sounds higher",
        Setting::Rumble => "Deep bass that heaves and rolls",
        Setting::Crackle => "Small, sharp pops",
        Setting::Shocks => "Giant torn waves: the deep tearing of a big rocket",
        Setting::Distance => "How far away we listen. Further away, only the bass is left",
        Setting::Sub => "A very low tone you feel in your chest",
        Setting::Weight => "Adds the roar again, one octave lower. Heavy and rich",
        Setting::Quake => "Rough shaking, 7 to 11 times a second. You feel it in the seat",
        Setting::Thickness => "Warm saturation and parallel compression",
        Setting::Jet => "Turbine whine and howl that follow the throttle",
        Setting::Boom => "The hit when the engine lights",
        Setting::Space => "Reverb: how big the world sounds",
    }
}

/// Only the text is rounded, never the value. `fixed_decimals` would round the
/// value too, which looks like an edit and would add keyframes by itself.
fn slider(setting: Setting, value: &mut f64) -> egui::Slider<'_> {
    let (min, max) = setting.range();
    let slider = egui::Slider::new(value, min..=max);
    match setting {
        Setting::EngineCount => slider.custom_formatter(|v, _| format!("{v:.0}")),
        Setting::NozzleDiameter => {
            slider.logarithmic(true).suffix(" m").custom_formatter(|v, _| format!("{v:.2}"))
        }
        Setting::ExhaustVelocity => slider.suffix(" m/s").custom_formatter(|v, _| format!("{v:.0}")),
        Setting::Distance => slider.suffix(" km").custom_formatter(|v, _| format!("{v:.1}")),
        _ => slider
            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
            .custom_parser(|s| Some(s.trim().trim_end_matches('%').trim().parse::<f64>().ok()? / 100.0)),
    }
}

impl eframe::App for RocketApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dt = ui.input(|i| i.stable_dt);
        if let Ok(audio) = &self.audio
            && audio.is_playing()
        {
            self.playhead = audio.time().min(self.timeline.duration);
        }
        // Undo or a new scene can make the timeline shorter.
        if self.playhead > self.timeline.duration {
            self.seek(self.timeline.duration);
        }
        // Space plays and pauses, unless you are typing or on a button.
        if ui.ctx().memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(egui::Key::Space)) {
            self.toggle_play();
        }

        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
            self.undo();
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save_project();
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
            self.open_project();
        }

        egui::Panel::top("top bar").show(ui, |ui| self.top_bar(ui));
        #[cfg(feature = "visual")]
        if self.show_visual {
            egui::Panel::right("visual").exact_size(300.0).show(ui, |ui| {
                ui.add_space(8.0);
                rocket_visual::show(ui, &self.visual_scene());
            });
        }
        egui::Panel::bottom("timeline")
            .resizable(true)
            .default_size(380.0)
            .min_size(370.0)
            .max_size(480.0)
            .show(ui, |ui| self.timeline_panel(ui));
        egui::Panel::left("settings").exact_size(345.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.settings_panel(ui));
        });
        egui::CentralPanel::default().show(ui, |ui| self.spectrum_panel(ui));

        self.remember_changes(ui.ctx());
        self.update_title(ui.ctx());
        self.guard_close(ui.ctx());
        self.sync_audio(dt);
        if self.is_playing() || self.meter > 0.001 {
            ui.ctx().request_repaint();
        } else {
            // Catch anything the audio thread reports a moment later.
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
    }
}
