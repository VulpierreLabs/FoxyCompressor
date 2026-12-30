use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};
use rfd::FileDialog;
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

const INK: Color32 = Color32::from_rgb(238, 242, 249);
const MUTED: Color32 = Color32::from_rgb(158, 171, 190);
const ORANGE: Color32 = Color32::from_rgb(245, 117, 59);
const PANEL: Color32 = Color32::from_rgb(20, 28, 42);
const PANEL_RAISED: Color32 = Color32::from_rgb(27, 37, 54);
const FIELD: Color32 = Color32::from_rgb(13, 20, 32);
const TEAL: Color32 = Color32::from_rgb(82, 199, 177);
const BORDER: Color32 = Color32::from_rgb(47, 61, 81);

#[derive(Clone, Copy, PartialEq)]
enum Preset {
    Quality,
    Balanced,
    Compact,
}

impl Preset {
    fn label(self) -> &'static str {
        match self {
            Self::Quality => "Quality",
            Self::Balanced => "Balanced",
            Self::Compact => "Compact",
        }
    }
    fn image_quality(self) -> u8 {
        match self {
            Self::Quality => 92,
            Self::Balanced => 84,
            Self::Compact => 70,
        }
    }
    fn video_crf(self) -> u8 {
        match self {
            Self::Quality => 20,
            Self::Balanced => 24,
            Self::Compact => 29,
        }
    }
    fn video_speed(self) -> &'static str {
        match self {
            Self::Quality => "slow",
            Self::Balanced => "medium",
            Self::Compact => "medium",
        }
    }
    fn description(self) -> &'static str {
        match self {
            Self::Quality => "Preserve fine detail",
            Self::Balanced => "Recommended for most files",
            Self::Compact => "Prioritize smaller output",
        }
    }
}

struct App {
    input: String,
    output: String,
    image_preset: Preset,
    video_preset: Preset,
    image_quality: u8,
    video_crf: u8,
    video_bitrate: String,
    video_speed: String,
    archive_level: u32,
    logo: Option<egui::TextureHandle>,
    background: Option<egui::TextureHandle>,
    assets_checked: bool,
    ffmpeg_available: bool,
    overwrite: bool,
    copy_videos: bool,
    running: bool,
    child: Option<Child>,
    receiver: Option<Receiver<String>>,
    logs: Vec<String>,
    completed: usize,
    total: usize,
    video_progress: Option<f32>,
    status: String,
    started: Option<Instant>,
    eta: Option<Duration>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            input: String::new(),
            output: String::new(),
            image_preset: Preset::Balanced,
            video_preset: Preset::Balanced,
            image_quality: 80,
            video_crf: 28,
            video_bitrate: String::new(),
            video_speed: Preset::Balanced.video_speed().into(),
            archive_level: 6,
            logo: None,
            background: None,
            assets_checked: false,
            ffmpeg_available: false,
            overwrite: false,
            copy_videos: false,
            running: false,
            child: None,
            receiver: None,
            logs: Vec::new(),
            completed: 0,
            total: 0,
            video_progress: None,
            status: "Choose a source and destination to get started.".into(),
            started: None,
            eta: None,
        }
    }
}

impl App {
    fn start(&mut self) {
        if self.input.is_empty() || self.output.is_empty() {
            self.status = "Choose an input and output folder first.".into();
            return;
        }
        let input = Path::new(&self.input);
        let output = Path::new(&self.output);
        if !input.is_dir() {
            self.status = "The source folder does not exist or cannot be opened.".into();
            return;
        }
        if input
            .canonicalize()
            .ok()
            .zip(resolve_path_for_validation(output))
            .is_some_and(|(input, output)| paths_overlap(&input, &output))
        {
            self.status = "Source and destination must be separate folders.".into();
            return;
        }
        let Some(cli) = cli_path() else {
            self.status = "Could not find the FoxyCompressor command-line engine.".into();
            return;
        };
        let mut command = Command::new(cli);
        command
            .arg(&self.input)
            .arg(&self.output)
            .arg("--image-quality")
            .arg(self.image_quality.to_string())
            .arg("--video-crf")
            .arg(self.video_crf.to_string())
            .arg("--video-preset")
            .arg(&self.video_speed)
            .arg("--archive-level")
            .arg(self.archive_level.to_string());
        if !self.video_bitrate.trim().is_empty() {
            command
                .arg("--video-bitrate")
                .arg(self.video_bitrate.trim());
        }
        if self.copy_videos {
            command.arg("--copy-videos");
        }
        if self.overwrite {
            command.arg("--overwrite");
        }
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        match command.spawn() {
            Ok(mut child) => {
                let (sender, receiver) = mpsc::channel();
                if let Some(stream) = child.stdout.take() {
                    let sender = sender.clone();
                    thread::spawn(move || forward_events(stream, sender));
                }
                if let Some(stream) = child.stderr.take() {
                    thread::spawn(move || forward_events(stream, sender));
                }
                self.child = Some(child);
                self.receiver = Some(receiver);
                self.logs.clear();
                self.completed = 0;
                self.total = 0;
                self.video_progress = None;
                self.started = Some(Instant::now());
                self.eta = None;
                self.running = true;
                self.status = "Scanning input...".into();
            }
            Err(error) => self.status = format!("Could not start the CLI: {error}"),
        }
    }

    fn cancel(&mut self) {
        if let Some(child) = &mut self.child {
            let _ = child.kill();
        }
        self.child = None;
        self.running = false;
        self.status = "Cancelled. Completed output remains available.".into();
    }

    fn poll(&mut self) {
        let mut events = Vec::new();
        if let Some(receiver) = &self.receiver {
            while let Ok(event) = receiver.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            self.consume(event);
        }
        if let Some(child) = &mut self.child {
            if let Ok(Some(result)) = child.try_wait() {
                self.running = false;
                self.child = None;
                self.video_progress = None;
                self.status = if result.success() {
                    "Compression complete."
                } else {
                    "Compression completed with warnings or errors."
                }
                .into();
            }
        }
    }

    fn consume(&mut self, event: String) {
        let event = event.trim().to_owned();
        if let Some(total) = event
            .strip_prefix("@FOXY_TOTAL ")
            .and_then(|value| value.parse().ok())
        {
            self.total = total;
            self.status = format!("Preparing {total} operations...");
            return;
        }
        if let Some(value) = event
            .strip_prefix("@FOXY_VIDEO ")
            .and_then(|value| value.parse::<f32>().ok())
        {
            self.video_progress = Some(value);
            self.status = format!("Encoding video: {:.0}%", value * 100.0);
            return;
        }
        if let Some(value) = event.strip_prefix("@FOXY_PROGRESS ") {
            let mut parts = value.splitn(3, ' ');
            self.completed = parts
                .next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(self.completed);
            self.total = parts
                .next()
                .and_then(|value| value.parse().ok())
                .unwrap_or(self.total);
            self.video_progress = None;
            self.status = parts.next().unwrap_or("Processing").replace('_', " ");
            if self.completed > 0 {
                if let Some(started) = self.started {
                    self.eta = Some(Duration::from_secs_f32(
                        started.elapsed().as_secs_f32() / self.completed as f32
                            * self.total.saturating_sub(self.completed) as f32,
                    ));
                }
            }
            return;
        }
        if let Some(value) = event.strip_prefix("@FOXY_STAGE ") {
            self.status = format!("Compressing {value}");
            return;
        }
        if !event.is_empty() {
            self.logs.push(event);
            if self.logs.len() > 150 {
                self.logs.remove(0);
            }
        }
    }

    fn progress(&self) -> f32 {
        let base = if self.total == 0 {
            0.0
        } else {
            self.completed as f32 / self.total as f32
        };
        if let Some(video) = self.video_progress {
            if self.total > 0 {
                return (base + video / self.total as f32).min(0.99);
            }
        }
        base.min(0.99)
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if !self.assets_checked {
            self.assets_checked = true;
            self.ffmpeg_available = ffmpeg_available();
            if let Ok(image) =
                ::image::load_from_memory(include_bytes!("../../assets/foxy-mark.png"))
            {
                let image = image.to_rgba8();
                self.logo = Some(ctx.load_texture(
                    "foxy-mark",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [image.width() as usize, image.height() as usize],
                        image.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                ));
            }
            if let Ok(image) =
                ::image::load_from_memory(include_bytes!("../../assets/background.png"))
            {
                let image = image.to_rgba8();
                self.background = Some(ctx.load_texture(
                    "foxy-background",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [image.width() as usize, image.height() as usize],
                        image.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                ));
            }
        }

        paint_background(ctx, self.background.as_ref());
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let width = ui.available_width().min(1040.0);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                            ui.set_max_width(width);
                            ui.add_space(24.0);
                            header(ui, self.logo.as_ref(), self.ffmpeg_available);
                            ui.add_space(28.0);
                            section_heading(
                                ui,
                                "WORKSPACE",
                                "Choose your folders",
                                "Your originals stay untouched. Results are organized into a separate destination.",
                            );
                            ui.add_space(12.0);
                            if ui.available_width() >= 720.0 {
                                ui.columns(2, |columns| {
                                    folder_card(
                                        &mut columns[0],
                                        "Source folder",
                                        "Files to process · read-only",
                                        &mut self.input,
                                        "Select a source folder",
                                    );
                                    folder_card(
                                        &mut columns[1],
                                        "Destination",
                                        "Organized output is written here",
                                        &mut self.output,
                                        "Select a destination folder",
                                    );
                                });
                            } else {
                                folder_card(
                                    ui,
                                    "Source folder",
                                    "Files to process · read-only",
                                    &mut self.input,
                                    "Select a source folder",
                                );
                                ui.add_space(10.0);
                                folder_card(
                                    ui,
                                    "Destination",
                                    "Organized output is written here",
                                    &mut self.output,
                                    "Select a destination folder",
                                );
                            }

                            ui.add_space(26.0);
                            section_heading(
                                ui,
                                "ENCODING",
                                "Choose a profile",
                                "Use a preset to get started, then fine-tune any setting below.",
                            );
                            ui.add_space(12.0);
                            if ui.available_width() >= 720.0 {
                                ui.columns(2, |columns| {
                                    image_profile(
                                        &mut columns[0],
                                        &mut self.image_preset,
                                        &mut self.image_quality,
                                    );
                                    video_profile(
                                        &mut columns[1],
                                        &mut self.video_preset,
                                        &mut self.video_crf,
                                        &mut self.video_speed,
                                        self.ffmpeg_available,
                                    );
                                });
                            } else {
                                image_profile(ui, &mut self.image_preset, &mut self.image_quality);
                                ui.add_space(10.0);
                                video_profile(
                                    ui,
                                    &mut self.video_preset,
                                    &mut self.video_crf,
                                    &mut self.video_speed,
                                    self.ffmpeg_available,
                                );
                            }

                            ui.add_space(12.0);
                            egui::CollapsingHeader::new(
                                egui::RichText::new("Advanced settings").strong().color(INK),
                            )
                            .id_salt("advanced-settings")
                            .default_open(false)
                            .show(ui, |ui| {
                                advanced_settings(
                                    ui,
                                    &mut self.image_quality,
                                    &mut self.video_crf,
                                    &mut self.video_bitrate,
                                    &mut self.video_speed,
                                    &mut self.archive_level,
                                    &mut self.overwrite,
                                    &mut self.copy_videos,
                                );
                            });

                            ui.add_space(20.0);
                            run_panel(self, ui);
                            ui.add_space(12.0);
                            if !self.logs.is_empty() {
                                egui::CollapsingHeader::new(
                                    egui::RichText::new("Activity details")
                                        .strong()
                                        .color(MUTED),
                                )
                                .default_open(false)
                                .show(ui, |ui| {
                                    egui::Frame::NONE
                                        .fill(FIELD)
                                        .corner_radius(12)
                                        .inner_margin(12.0)
                                        .show(ui, |ui| {
                                            egui::ScrollArea::vertical()
                                                .max_height(150.0)
                                                .stick_to_bottom(true)
                                                .show(ui, |ui| {
                                                    for line in &self.logs {
                                                        ui.label(
                                                            egui::RichText::new(line)
                                                                .monospace()
                                                                .size(11.0)
                                                                .color(MUTED),
                                                        );
                                                    }
                                                });
                                        });
                                });
                            }
                            ui.add_space(24.0);
                            ui.label(
                                egui::RichText::new("FOXYCOMPRESSOR  ·  VERSION 4.0")
                                    .small()
                                    .color(MUTED),
                            );
                            ui.add_space(24.0);
                        });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

fn header(ui: &mut egui::Ui, logo: Option<&egui::TextureHandle>, ffmpeg: bool) {
    egui::Frame::NONE
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(18)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(9, 14, 23))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .corner_radius(14)
                    .inner_margin(4.0)
                    .show(ui, |ui| {
                        if let Some(logo) = logo {
                            ui.image((logo.id(), Vec2::splat(56.0)));
                        } else {
                            paint_fox(ui);
                        }
                    });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("FOXYCOMPRESSOR")
                            .size(22.0)
                            .strong()
                            .color(INK),
                    );
                    ui.label(
                        egui::RichText::new("MEDIA WORKSPACE  ·  V4.0")
                            .size(10.0)
                            .strong()
                            .color(MUTED),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        egui::RichText::new("Batch processing, with your originals kept safe.")
                            .small()
                            .color(MUTED),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_badge(
                        ui,
                        if ffmpeg {
                            "FFmpeg ready"
                        } else {
                            "FFmpeg optional"
                        },
                        if ffmpeg { TEAL } else { MUTED },
                    );
                });
            });
        });
}

fn section_heading(ui: &mut egui::Ui, eyebrow: &str, title: &str, note: &str) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(eyebrow)
                .size(10.0)
                .strong()
                .color(ORANGE),
        );
        ui.label(egui::RichText::new(title).size(19.0).strong().color(INK));
        ui.label(egui::RichText::new(note).small().color(MUTED));
    });
}

fn folder_card(ui: &mut egui::Ui, title: &str, note: &str, value: &mut String, hint: &str) {
    egui::Frame::NONE
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(16)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_min_width(280.0);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(title).strong().color(INK));
                    ui.label(egui::RichText::new(note).small().color(MUTED));
                });
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let field_width = (ui.available_width() - 84.0).max(110.0);
                ui.add(
                    egui::TextEdit::singleline(value)
                        .hint_text(hint)
                        .desired_width(field_width),
                );
                if ui.button(egui::RichText::new("Browse…").strong()).clicked() {
                    if let Some(path) = FileDialog::new().pick_folder() {
                        *value = path.display().to_string();
                    }
                }
            });
            if !value.is_empty() {
                let valid = Path::new(value).is_dir();
                ui.label(
                    egui::RichText::new(if valid {
                        "Folder is available"
                    } else {
                        "Folder not found"
                    })
                    .size(10.0)
                    .color(if valid { TEAL } else { ORANGE }),
                );
            }
        });
}

fn status_badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    egui::Frame::NONE
        .fill(FIELD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(20)
        .inner_margin(egui::Margin::symmetric(11, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(color, "●");
                ui.label(egui::RichText::new(label).small().strong().color(INK));
            });
        });
}

fn advanced_settings(
    ui: &mut egui::Ui,
    image_quality: &mut u8,
    video_crf: &mut u8,
    video_bitrate: &mut String,
    video_speed: &mut String,
    archive_level: &mut u32,
    overwrite: &mut bool,
    copy_videos: &mut bool,
) {
    egui::Frame::NONE
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(16)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.add(egui::Slider::new(image_quality, 1..=100).text("Image quality"));
            ui.add(egui::Slider::new(video_crf, 0..=51).text("Video quality · lower is better"));
            ui.horizontal(|ui| {
                ui.label("Video speed");
                egui::ComboBox::from_id_salt("video-speed")
                    .selected_text(video_speed.as_str())
                    .show_ui(ui, |ui| {
                        for speed in ["ultrafast", "veryfast", "fast", "medium", "slow", "slower"] {
                            ui.selectable_value(video_speed, speed.into(), speed);
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Optional video bitrate target");
                ui.add(
                    egui::TextEdit::singleline(video_bitrate)
                        .hint_text("Auto · e.g. 2M")
                        .desired_width(110.0),
                );
            });
            ui.label(
                egui::RichText::new("Leave blank to let CRF choose an efficient bitrate.")
                    .small()
                    .color(MUTED),
            );
            ui.add(egui::Slider::new(archive_level, 0..=9).text("7z archive strength"));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(overwrite, "Replace existing output files");
                ui.checkbox(copy_videos, "Copy videos without re-encoding");
            });
        });
}

fn run_panel(app: &mut App, ui: &mut egui::Ui) {
    egui::Frame::NONE
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(18)
        .inner_margin(18.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("READY WHEN YOU ARE")
                            .size(10.0)
                            .strong()
                            .color(ORANGE),
                    );
                    ui.label(egui::RichText::new(&app.status).strong().color(INK));
                    if app.running && app.total > 0 {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} of {} operations",
                                app.completed, app.total
                            ))
                            .small()
                            .color(MUTED),
                        );
                    }
                });
                if app.running {
                    if let Some(eta) = app.eta {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("ETA {}", duration_text(eta)))
                                    .color(MUTED),
                            );
                        });
                    }
                }
            });
            if app.running {
                ui.add_space(12.0);
                let progress = app.progress();
                ui.add(
                    egui::ProgressBar::new(progress)
                        .fill(ORANGE)
                        .text(format!("{:.0}%", progress * 100.0))
                        .desired_height(16.0),
                );
            }
            ui.add_space(14.0);
            if app.running {
                if ui
                    .add_sized(
                        [ui.available_width(), 46.0],
                        egui::Button::new(egui::RichText::new("Cancel run").strong().color(INK))
                            .fill(PANEL_RAISED),
                    )
                    .clicked()
                {
                    app.cancel();
                }
            } else if ui
                .add_sized(
                    [ui.available_width(), 48.0],
                    egui::Button::new(
                        egui::RichText::new("Start processing")
                            .size(16.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(ORANGE),
                )
                .clicked()
            {
                app.start();
            }
        });
}

fn image_profile(ui: &mut egui::Ui, preset: &mut Preset, quality: &mut u8) {
    profile_card(ui, "IMAGES", "Convert supported pictures to WebP", |ui| {
        ui.horizontal_wrapped(|ui| {
            for option in [Preset::Quality, Preset::Balanced, Preset::Compact] {
                if ui
                    .selectable_label(*preset == option, option.label())
                    .clicked()
                {
                    *preset = option;
                    *quality = option.image_quality();
                }
            }
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(preset.description())
                .small()
                .color(MUTED),
        );
        ui.label(
            egui::RichText::new(format!("WebP quality  ·  {quality}/100"))
                .strong()
                .color(INK),
        );
    });
}

fn video_profile(
    ui: &mut egui::Ui,
    preset: &mut Preset,
    crf: &mut u8,
    speed: &mut String,
    ffmpeg_available: bool,
) {
    profile_card(ui, "VIDEO", "Re-encode to efficient H.264 MP4", |ui| {
        ui.horizontal_wrapped(|ui| {
            for option in [Preset::Quality, Preset::Balanced, Preset::Compact] {
                if ui
                    .selectable_label(*preset == option, option.label())
                    .clicked()
                {
                    *preset = option;
                    *crf = option.video_crf();
                    *speed = option.video_speed().into();
                }
            }
        });
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(preset.description())
                .small()
                .color(MUTED),
        );
        ui.label(
            egui::RichText::new(format!("CRF {crf}  ·  {} preset", speed))
                .strong()
                .color(INK),
        );
        if !ffmpeg_available {
            ui.label(
                egui::RichText::new("FFmpeg not detected · videos will be copied as-is")
                    .small()
                    .color(ORANGE),
            );
        }
    });
}

fn profile_card(ui: &mut egui::Ui, title: &str, note: &str, content: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(16)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_min_width(300.0);
            ui.label(egui::RichText::new(title).size(10.0).strong().color(ORANGE));
            ui.label(egui::RichText::new(note).strong().color(INK));
            ui.add_space(8.0);
            content(ui);
        });
}

fn forward_events(mut stream: impl Read, sender: mpsc::Sender<String>) {
    let mut bytes = [0; 1024];
    let mut current = Vec::new();
    while let Ok(size) = stream.read(&mut bytes) {
        if size == 0 {
            break;
        }
        for byte in &bytes[..size] {
            if *byte == b'\r' || *byte == b'\n' {
                if !current.is_empty() {
                    let _ = sender.send(String::from_utf8_lossy(&current).into_owned());
                    current.clear();
                }
            } else {
                current.push(*byte);
            }
        }
    }
    if !current.is_empty() {
        let _ = sender.send(String::from_utf8_lossy(&current).into_owned());
    }
}

fn cli_path() -> Option<PathBuf> {
    let executable_name = if cfg!(windows) {
        "foxycompressor.exe"
    } else {
        "foxycompressor"
    };
    if let Some(mut path) = std::env::current_exe().ok() {
        path.set_file_name(executable_name);
        if path.is_file() {
            return Some(path);
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|directory| directory.join(executable_name))
        .find(|path| path.is_file())
}

fn ffmpeg_available() -> bool {
    let executable_name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let local_assets = std::env::current_exe()
        .ok()
        .and_then(|executable| executable.parent().map(|parent| parent.join("assets")));
    let project_assets = std::env::current_dir().ok().map(|path| path.join("assets"));
    [local_assets, project_assets]
        .into_iter()
        .flatten()
        .map(|directory| directory.join(executable_name))
        .chain(
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                .map(|directory| directory.join(executable_name)),
        )
        .any(|path| path.is_file())
}

fn resolve_path_for_validation(path: &Path) -> Option<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(path)
    };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            component => normalized.push(component.as_os_str()),
        }
    }

    let mut unresolved = Vec::new();
    let mut existing = normalized.as_path();
    while !existing.exists() {
        unresolved.push(existing.file_name()?.to_os_string());
        existing = existing.parent()?;
    }
    let mut resolved = existing.canonicalize().ok()?;
    for component in unresolved.iter().rev() {
        resolved.push(component);
    }
    Some(resolved)
}

fn paths_overlap(first: &Path, second: &Path) -> bool {
    first.starts_with(second) || second.starts_with(first)
}

fn duration_text(value: Duration) -> String {
    let seconds = value.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn paint_background(ctx: &egui::Context, background: Option<&egui::TextureHandle>) {
    let rect = ctx.screen_rect();
    let time = ctx.input(|input| input.time) as f32;
    let painter = ctx.layer_painter(egui::LayerId::background());
    if let Some(background) = background {
        let image_size = background.size_vec2();
        let viewport_aspect = rect.width() / rect.height().max(1.0);
        let image_aspect = image_size.x / image_size.y.max(1.0);
        let uv = if image_aspect > viewport_aspect {
            let visible_width = viewport_aspect / image_aspect;
            let left = (1.0 - visible_width) * 0.5;
            egui::Rect::from_min_max(Pos2::new(left, 0.0), Pos2::new(left + visible_width, 1.0))
        } else {
            let visible_height = image_aspect / viewport_aspect;
            let top = (1.0 - visible_height) * 0.5;
            egui::Rect::from_min_max(Pos2::new(0.0, top), Pos2::new(1.0, top + visible_height))
        };
        painter.image(background.id(), rect, uv, Color32::WHITE);
    } else {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(25, 31, 46));
    }
    painter.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(10, 16, 30, 92));

    let rows = (rect.height() / 120.0).ceil() as usize + 1;
    for row in 0..rows {
        let y = rect.top() + row as f32 * 120.0 + (time * 9.0 + row as f32 * 1.7).sin() * 10.0;
        painter.add(egui::Shape::line(
            vec![
                Pos2::new(rect.left(), y),
                Pos2::new(rect.center().x, y + (time * 0.25 + row as f32).sin() * 12.0),
                Pos2::new(rect.right(), y),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_premultiplied(120, 160, 185, 15)),
        ));
    }
    for index in 0..12 {
        let x = rect.left() + ((index as f32 * 173.0 + time * 5.0) % rect.width().max(1.0));
        let y = rect.top() + ((index as f32 * 97.0 + time * 7.0) % rect.height().max(1.0));
        painter.circle_filled(
            Pos2::new(x, y),
            1.4,
            Color32::from_rgba_premultiplied(255, 196, 142, 38),
        );
    }
}

fn paint_fox(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(52.0, 42.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.circle_filled(rect.center_bottom() - Vec2::new(0.0, 9.0), 17.0, ORANGE);
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(rect.left() + 10.0, rect.top() + 17.0),
            Pos2::new(rect.left() + 14.0, rect.top()),
            Pos2::new(rect.left() + 25.0, rect.top() + 13.0),
        ],
        ORANGE,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![
            Pos2::new(rect.right() - 10.0, rect.top() + 17.0),
            Pos2::new(rect.right() - 14.0, rect.top()),
            Pos2::new(rect.right() - 25.0, rect.top() + 13.0),
        ],
        ORANGE,
        Stroke::NONE,
    ));
}

fn main() -> eframe::Result<()> {
    let icon = window_icon();
    eframe::run_native(
        "FoxyCompressor",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1060.0, 900.0])
                .with_min_inner_size([540.0, 620.0])
                .with_icon(icon),
            ..Default::default()
        },
        Box::new(|creation| {
            configure_theme(&creation.egui_ctx);
            Ok(Box::new(App::default()))
        }),
    )
}

fn configure_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = PANEL;
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.faint_bg_color = PANEL_RAISED;
    visuals.extreme_bg_color = FIELD;
    visuals.selection.bg_fill = ORANGE;
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.inactive.bg_fill = PANEL_RAISED;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(42, 55, 76);
    visuals.widgets.active.bg_fill = ORANGE;
    visuals.widgets.noninteractive.fg_stroke.color = INK;
    visuals.widgets.inactive.fg_stroke.color = INK;
    visuals.widgets.hovered.fg_stroke.color = Color32::WHITE;
    visuals.widgets.active.fg_stroke.color = Color32::WHITE;
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = Vec2::new(10.0, 10.0);
        style.spacing.button_padding = Vec2::new(12.0, 8.0);
        style.visuals.clip_rect_margin = 8.0;
    });
}

fn window_icon() -> egui::IconData {
    let fallback = egui::IconData::default();
    let Ok(directory) = ico::IconDir::read(Cursor::new(include_bytes!(
        "../../assets/foxycompressor.ico"
    ))) else {
        return fallback;
    };
    let Some(entry) = directory.entries().iter().max_by_key(|entry| entry.width()) else {
        return fallback;
    };
    let Ok(image) = entry.decode() else {
        return fallback;
    };
    egui::IconData {
        rgba: image.rgba_data().to_vec(),
        width: image.width(),
        height: image.height(),
    }
}
