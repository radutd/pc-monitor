#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod log;
mod sensors;
mod theme;
mod updater;

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};
use sensors::{Sample, Specs};
use theme::t;
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Points kept per graph (one per second).
const HISTORY: usize = 90;
const MINI: egui::Vec2 = vec2(230.0, 164.0);

#[derive(Clone, Copy)]
enum Weight {
    Regular,
    Semi,
    Heavy,
}

fn font(w: Weight, size: f32) -> FontId {
    if t().mono {
        return FontId::new(size * 0.92, FontFamily::Monospace);
    }
    match w {
        Weight::Regular => FontId::new(size, FontFamily::Proportional),
        Weight::Semi => FontId::new(size, FontFamily::Name("semi".into())),
        Weight::Heavy => FontId::new(size, FontFamily::Name("heavy".into())),
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let faces: [(&str, &'static [u8], FontFamily); 3] = [
        ("regular", include_bytes!("../assets/Onest-Regular.ttf"), FontFamily::Proportional),
        ("semi", include_bytes!("../assets/Onest-SemiBold.ttf"), FontFamily::Name("semi".into())),
        ("heavy", include_bytes!("../assets/Onest-ExtraBold.ttf"), FontFamily::Name("heavy".into())),
    ];
    let fallback = f.families[&FontFamily::Proportional].clone();
    for (name, bytes, family) in faces {
        f.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
        let list = f.families.entry(family).or_insert_with(|| fallback.clone());
        list.insert(0, name.into());
    }
    ctx.set_fonts(f);
}

#[derive(Default)]
struct Series(VecDeque<Option<f32>>);

impl Series {
    fn push(&mut self, v: Option<f32>) {
        self.0.push_back(v);
        if self.0.len() > HISTORY {
            self.0.pop_front();
        }
    }
}

/// Line graph, newest value at the right edge. Gaps where there was no reading.
fn graph(p: &egui::Painter, r: Rect, s: &Series, max: f32, color: Color32, fill: bool) {
    if let (Some((screen, _)), true) = (t().screen, fill || r.height() < 60.0) {
        theme::well(p, r.expand(3.0), screen);
    }
    let step = r.width() / (HISTORY - 1) as f32;
    let start = HISTORY - s.0.len();
    let mut runs: Vec<Vec<Pos2>> = vec![Vec::new()];
    for (i, v) in s.0.iter().enumerate() {
        match v {
            Some(v) => runs.last_mut().unwrap().push(pos2(
                r.left() + (start + i) as f32 * step,
                r.bottom() - (v / max.max(0.001)).clamp(0.0, 1.0) * r.height(),
            )),
            None => runs.push(Vec::new()),
        }
    }
    if runs.iter().all(|r| r.len() < 2) {
        // Dashed placeholder until there is data.
        let mut x = r.left();
        while x < r.right() {
            p.line_segment([pos2(x, r.bottom() - 2.0), pos2((x + 3.0).min(r.right()), r.bottom() - 2.0)], Stroke::new(1.0, t().border));
            x += 6.0;
        }
        return;
    }
    for run in runs.into_iter().filter(|r| r.len() > 1) {
        if fill {
            // One quad per segment keeps the mesh correct for any shape.
            let tint = color.gamma_multiply(0.16);
            let mut mesh = egui::Mesh::default();
            for w in run.windows(2) {
                let n = mesh.vertices.len() as u32;
                for v in [w[0], w[1], pos2(w[1].x, r.bottom()), pos2(w[0].x, r.bottom())] {
                    mesh.colored_vertex(v, tint);
                }
                mesh.add_triangle(n, n + 1, n + 2);
                mesh.add_triangle(n, n + 2, n + 3);
            }
            p.add(mesh);
        }
        p.add(Shape::line(run, Stroke::new(1.5, color)));
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Chip,
    Thermometer,
    Gpu,
    Layers,
    Bolt,
    Drive,
    Gauge,
    Image,
    Fan,
    Ram,
    Network,
}

/// Small outline icons drawn on a 16x16 grid.
fn icon(p: &egui::Painter, at: Pos2, kind: Icon, color: Color32) {
    let s = Stroke::new(1.3, color);
    let q = |x: f32, y: f32| at + vec2(x, y);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(pts.iter().map(|&(x, y)| q(x, y)).collect(), s));
    };
    let rect = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_stroke(Rect::from_min_size(q(x, y), vec2(w, h)), 2.0, s, StrokeKind::Middle);
    };
    match kind {
        Icon::Chip => {
            rect(3.0, 3.0, 10.0, 10.0);
            rect(6.0, 6.0, 4.0, 4.0);
            for v in [6.0, 10.0] {
                line(&[(v, 0.5), (v, 3.0)]);
                line(&[(v, 13.0), (v, 15.5)]);
                line(&[(0.5, v), (3.0, v)]);
                line(&[(13.0, v), (15.5, v)]);
            }
        }
        Icon::Thermometer => {
            line(&[(6.0, 10.0), (6.0, 2.5), (7.0, 1.0), (9.0, 1.0), (10.0, 2.5), (10.0, 10.0)]);
            p.circle_stroke(q(8.0, 12.0), 3.0, s);
        }
        Icon::Gpu => {
            rect(1.0, 3.0, 14.0, 9.0);
            p.circle_stroke(q(6.0, 7.5), 2.2, s);
            line(&[(11.0, 6.0), (11.0, 9.0)]);
            line(&[(3.0, 12.0), (3.0, 15.0)]);
        }
        Icon::Layers => {
            line(&[(8.0, 1.0), (15.0, 4.5), (8.0, 8.0), (1.0, 4.5), (8.0, 1.0)]);
            line(&[(1.0, 8.0), (8.0, 11.5), (15.0, 8.0)]);
            line(&[(1.0, 11.5), (8.0, 15.0), (15.0, 11.5)]);
        }
        Icon::Bolt => line(&[(9.0, 1.0), (2.5, 9.0), (8.0, 9.0), (7.0, 15.0), (13.5, 7.0), (8.0, 7.0), (9.0, 1.0)]),
        Icon::Drive => {
            rect(1.0, 4.0, 14.0, 8.0);
            line(&[(4.0, 9.5), (8.0, 9.5)]);
            p.circle_filled(q(12.0, 9.0), 1.0, color);
        }
        Icon::Gauge => {
            let arc: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::PI * (0.8 + 1.4 * i as f32 / 16.0);
                    (8.0 + 7.0 * a.cos(), 9.0 + 7.0 * a.sin())
                })
                .collect();
            line(&arc);
            line(&[(8.0, 9.0), (11.0, 6.0)]);
        }
        Icon::Fan => {
            p.circle_stroke(q(8.0, 8.0), 7.0, s);
            p.circle_filled(q(8.0, 8.0), 1.6, color);
            for k in 0..3 {
                let a = k as f32 * std::f32::consts::TAU / 3.0;
                let at_angle = |a: f32, d: f32| (8.0 + d * a.cos(), 8.0 + d * a.sin());
                line(&[(8.0, 8.0), at_angle(a, 5.0), at_angle(a + 0.8, 4.0), (8.0, 8.0)]);
            }
        }
        Icon::Ram => {
            rect(1.0, 4.0, 14.0, 7.0);
            for x in [4.0, 8.0, 12.0] {
                line(&[(x, 6.0), (x, 9.0)]);
                line(&[(x, 11.0), (x, 14.0)]);
            }
        }
        Icon::Network => {
            line(&[(5.0, 14.0), (5.0, 2.0)]);
            line(&[(2.0, 5.0), (5.0, 2.0), (8.0, 5.0)]);
            line(&[(11.0, 2.0), (11.0, 14.0)]);
            line(&[(8.0, 11.0), (11.0, 14.0), (14.0, 11.0)]);
        }
        Icon::Image => {
            rect(2.0, 2.0, 12.0, 12.0);
            p.circle_stroke(q(6.0, 6.0), 1.3, s);
            line(&[(3.0, 13.0), (9.5, 8.0), (14.0, 11.5)]);
        }
    }
}

/// Text cut off with an ellipsis so it never leaves its card.
fn clipped(p: &egui::Painter, at: Pos2, text: &str, id: FontId, color: Color32, width: f32, rows: usize) {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), id, color, width);
    job.wrap.max_rows = rows;
    let galley = p.layout_job(job);
    p.galley(at, galley, color);
}

fn panel(p: &egui::Painter, r: Rect) {
    theme::surface(p, r, 14.0, t().card);
}

struct Card<'a> {
    icon: Icon,
    title: &'a str,
    value: Option<String>,
    unit: String,
    caption: String,
    series: &'a Series,
    max: f32,
    color: Color32,
    fill: bool,
    /// Optional right-hand reading: value, unit, caption.
    second: Option<(String, &'static str, &'static str)>,
}

fn card(p: &egui::Painter, r: Rect, c: Card) {
    panel(p, r);
    let l = r.left() + 21.0;
    let right = r.right() - 21.0;
    icon(p, pos2(l, r.top() + 20.0), c.icon, t().muted);
    p.text(pos2(l + 25.0, r.top() + 28.0), Align2::LEFT_CENTER, c.title, font(Weight::Semi, 12.5), t().muted);
    let status = if c.value.is_some() { "Measured" } else { "Unavailable" };
    p.text(pos2(right, r.top() + 28.0), Align2::RIGHT_CENTER, status, font(Weight::Regular, 12.0), t().muted);

    let value = c.value.as_deref().unwrap_or("–");
    let big = p.text(pos2(l - 1.0, r.top() + 87.0), Align2::LEFT_BOTTOM, value, font(Weight::Heavy, 33.0), t().text);
    if c.value.is_some() {
        p.text(pos2(big.right() + 4.0, r.top() + 82.0), Align2::LEFT_BOTTOM, &c.unit, font(Weight::Regular, 12.0), t().muted);
    }
    let mut caption_width = right - l;
    if let Some((value, unit, caption)) = &c.second {
        let u = p.text(pos2(right, r.top() + 82.0), Align2::RIGHT_BOTTOM, *unit, font(Weight::Regular, 12.0), t().muted);
        p.text(pos2(u.left() - 4.0, r.top() + 87.0), Align2::RIGHT_BOTTOM, value, font(Weight::Heavy, 26.0), t().text);
        p.text(pos2(right, r.top() + 97.0), Align2::RIGHT_TOP, *caption, font(Weight::Regular, 12.0), t().muted);
        caption_width = (right - l) / 2.0;
    }
    clipped(p, pos2(l, r.top() + 97.0), &c.caption, font(Weight::Regular, 12.0), t().muted, caption_width, 2);
    let g = Rect::from_min_max(pos2(l, r.bottom() - 54.0), pos2(right, r.bottom() - 20.0));
    graph(p, g, c.series, c.max, c.color, c.fill);
}

#[derive(Default)]
struct History {
    cpu_load: Series,
    cpu_temp: Series,
    gpu_load: Series,
    gpu_temp: Series,
    vram: Series,
    power: Series,
    nvme: Series,
    disk: Series,
    cpu_clock: Series,
    fan: Series,
    ram: Series,
    net: Series,
}

struct App {
    rx: Receiver<Sample>,
    now: Sample,
    specs: Specs,
    history: History,
    energy_wh: f64,
    last_sample: Option<Instant>,
    peak_cpu: Option<f32>,
    peak_gpu: Option<f32>,
    detailed: bool,
    choosing_theme: bool,
    /// Command line to pass to the restarted app.
    args: Vec<String>,
    /// A file the user picked, waiting to be checked or confirmed.
    picked: Receiver<std::path::PathBuf>,
    pick: std::sync::mpsc::Sender<std::path::PathBuf>,
    pending: Option<updater::Update>,
    log: Option<log::CsvLog>,
    mini: bool,
    /// Window size and maximised state to return to after mini mode.
    restore: Option<(egui::Vec2, bool)>,
    /// Result of the last snapshot, filled in by the screenshot callback.
    notice: Arc<Mutex<Option<(String, Instant)>>>,
}

fn total_power(s: &Sample) -> Option<f32> {
    match (s.cpu_power, s.gpu_power) {
        (None, None) => None,
        (c, g) => Some(c.unwrap_or(0.0) + g.unwrap_or(0.0)),
    }
}

fn max_opt(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

fn save_png(img: &egui::ColorImage) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    let dir = home.map(std::path::PathBuf::from).unwrap_or_default().join("Pictures");
    std::fs::create_dir_all(&dir)?;
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
    let path = dir.join(format!("pc-monitor-{secs}.png"));
    let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect();
    image::save_buffer(&path, &bytes, img.resolution()[0] as u32, img.resolution()[1] as u32, image::ExtendedColorType::Rgba8)?;
    Ok(path)
}

impl App {
    fn receive(&mut self) {
        while let Ok(s) = self.rx.try_recv() {
            let now = Instant::now();
            if let (Some(last), Some(w)) = (self.last_sample, total_power(&s)) {
                let dt = now.duration_since(last).as_secs_f64();
                // A long gap means the PC slept; don't bill that time.
                if dt < 10.0 {
                    self.energy_wh += w as f64 * dt / 3600.0;
                }
            }
            self.last_sample = Some(now);
            let h = &mut self.history;
            h.cpu_load.push(s.cpu_load);
            h.cpu_temp.push(s.cpu_temp);
            h.gpu_load.push(s.gpu_load);
            h.gpu_temp.push(s.gpu_temp);
            h.vram.push(s.vram_used);
            h.power.push(total_power(&s));
            h.nvme.push(s.nvme_temp);
            h.disk.push(s.disk_read);
            h.cpu_clock.push(s.cpu_clock);
            h.fan.push(s.cpu_fan.as_ref().map(|f| f.1));
            h.ram.push((s.ram_total_gb > 0.0).then_some(s.ram_used_gb));
            h.net.push(s.net_down);
            let failed = self.log.as_mut().and_then(|l| l.write(&s).err());
            if let Some(e) = failed {
                self.log = None;
                self.notify(format!("Logging stopped: {e}"));
            }
            self.peak_cpu = max_opt(self.peak_cpu, s.cpu_temp);
            self.peak_gpu = max_opt(self.peak_gpu, s.gpu_temp);
            self.now = s;
        }
    }

    fn notify(&self, msg: String) {
        if let Ok(mut n) = self.notice.lock() {
            *n = Some((msg, Instant::now()));
        }
    }

    fn toggle_log(&mut self) {
        if let Some(log) = self.log.take() {
            self.notify(format!("Log saved: {}", log.path.display()));
            return;
        }
        match log::CsvLog::start(sensors::decimal_comma()) {
            Ok(log) => {
                self.notify(format!("Logging to {}", log.path.display()));
                self.log = Some(log);
            }
            Err(e) => self.notify(format!("Could not start the log: {e}")),
        }
    }

    fn set_mini(&mut self, ctx: &egui::Context, mini: bool) {
        use egui::ViewportCommand as V;
        self.mini = mini;
        if mini {
            let (size, maximized) = ctx.input(|i| {
                (i.content_rect().size(), i.viewport().maximized.unwrap_or(false))
            });
            self.restore = Some((size, maximized));
            ctx.send_viewport_cmd(V::Maximized(false));
            ctx.send_viewport_cmd(V::Decorations(false));
            ctx.send_viewport_cmd(V::MinInnerSize(MINI));
            ctx.send_viewport_cmd(V::InnerSize(MINI));
            ctx.send_viewport_cmd(V::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        } else {
            let (size, maximized) = self.restore.take().unwrap_or((vec2(1500.0, 900.0), false));
            ctx.send_viewport_cmd(V::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(V::Decorations(true));
            ctx.send_viewport_cmd(V::MinInnerSize(vec2(720.0, 420.0)));
            ctx.send_viewport_cmd(V::InnerSize(size));
            ctx.send_viewport_cmd(V::Maximized(maximized));
        }
    }

    /// Compact always-on-top view. Drag to move; button, double-click or Esc to leave.
    fn mini_view(&mut self, ui: &mut egui::Ui) {
        let r = ui.max_rect();
        let drag = ui.interact(r, ui.scope_id().with("drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        let close = Rect::from_min_size(pos2(r.right() - 62.0, r.top() + 8.0), vec2(52.0, 22.0));
        let button = ui
            .interact(close, ui.scope_id().with("expand"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if button.clicked() || drag.double_clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.set_mini(ui.ctx(), false);
        }

        let p = ui.painter();
        theme::background(p, r);
        theme::surface(p, r, 0.0, t().card);
        p.text(r.min + vec2(14.0, 19.0), Align2::LEFT_CENTER, "Monitor", font(Weight::Heavy, 13.0), t().text);
        theme::surface(p, close, 11.0, if button.hovered() { t().hover } else { t().pill });
        p.text(close.center(), Align2::CENTER_CENTER, "Full", font(Weight::Semi, 11.5), t().text);

        let s = &self.now;
        let num = |v: Option<f32>, unit: &str| v.map_or("–".to_string(), |v| format!("{v:.0}{unit}"));
        let heat = |v: Option<f32>, limit: f32| if v.is_some_and(|v| v >= limit) { t().red } else { t().text };
        let ram = if s.ram_total_gb > 0.0 { format!("{:.1} GB", s.ram_used_gb) } else { "–".into() };
        let rows = [
            ("CPU", num(s.cpu_temp, " °C"), heat(s.cpu_temp, 85.0), num(s.cpu_load, " %")),
            ("GPU", num(s.gpu_temp, " °C"), heat(s.gpu_temp, 85.0), num(s.gpu_load, " %")),
            ("NVMe", num(s.nvme_temp, " °C"), heat(s.nvme_temp, 70.0), String::new()),
            ("RAM", ram, t().text, String::new()),
        ];
        for (i, (name, main, color, side)) in rows.into_iter().enumerate() {
            let y = r.top() + 52.0 + i as f32 * 28.0;
            p.text(pos2(r.left() + 14.0, y), Align2::LEFT_CENTER, name, font(Weight::Semi, 12.0), t().muted);
            p.text(pos2(r.left() + 140.0, y), Align2::RIGHT_CENTER, main, font(Weight::Heavy, 17.0), color);
            p.text(pos2(r.right() - 14.0, y), Align2::RIGHT_CENTER, side, font(Weight::Semi, 13.0), t().muted);
        }
    }

    /// Show the file picker on its own thread so readings keep coming in.
    fn choose_update(&self, ctx: &egui::Context) {
        #[cfg(windows)]
        {
            let (tx, ctx) = (self.pick.clone(), ctx.clone());
            std::thread::spawn(move || {
                let file = rfd::FileDialog::new()
                    .set_title("Choose the new PC Monitor")
                    .add_filter("PC Monitor (.exe, .zip)", &["exe", "zip"])
                    .pick_file();
                if let Some(file) = file {
                    let _ = tx.send(file);
                    ctx.request_repaint();
                }
            });
        }
        #[cfg(not(windows))]
        {
            let _ = (ctx, &self.pick);
            self.notify("The file picker is only available on Windows".into());
        }
    }

    fn check_picked(&mut self) {
        while let Ok(path) = self.picked.try_recv() {
            match updater::load(&path) {
                Ok(update) => self.pending = Some(update),
                Err(e) => self.notify(e),
            }
        }
    }

    fn confirm_update(&mut self, ctx: &egui::Context) {
        let Some(update) = &self.pending else { return };
        let text = format!(
            "Installed: {}\nSelected: {} ({})\n\nThe app will restart. Energy since start resets\nand CSV logging stops.",
            updater::VERSION,
            update.version,
            update.compared()
        );
        let (mut install, mut cancel) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("update")).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 12.0);
            ui.label(egui::RichText::new("Install this version?").font(font(Weight::Heavy, 16.0)).color(t().text));
            ui.label(text);
            ui.horizontal(|ui| {
                install = ui.button("Install and restart").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if install {
            if let Some(update) = self.pending.take() {
                match updater::install_and_restart(&update, &self.args) {
                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => self.notify(e),
                }
            }
        } else if cancel || modal.should_close() {
            self.pending = None;
        }
    }

    /// Version, release date and the update button, at the bottom of the page.
    fn version_bar(&self, ui: &mut egui::Ui, r: Rect) {
        let p = ui.painter().clone();
        panel(&p, r);
        p.text(r.min + vec2(21.0, 23.0), Align2::LEFT_CENTER, format!("PC Monitor {}", updater::VERSION), font(Weight::Heavy, 14.0), t().text);
        p.text(r.min + vec2(21.0, 47.0), Align2::LEFT_CENTER, format!("Updated {}", updater::RELEASED), font(Weight::Regular, 12.0), t().muted);
        let b = Rect::from_min_size(pos2(r.right() - 157.0, r.center().y - 20.0), vec2(136.0, 40.0));
        let hit = ui.interact(b, ui.scope_id().with("update"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        theme::surface(&p, b, 20.0, if hit.hovered() { t().hover } else { t().pill });
        p.text(b.center(), Align2::CENTER_CENTER, "Install update", font(Weight::Semi, 13.0), t().text);
        if hit.clicked() {
            self.choose_update(ui.ctx());
        }
    }

    fn theme_picker(&mut self, ctx: &egui::Context) {
        if !self.choosing_theme {
            return;
        }
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("themes")).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            ui.label(egui::RichText::new("Themes").font(font(Weight::Heavy, 16.0)));
            egui::Grid::new("theme-grid").spacing(vec2(10.0, 10.0)).show(ui, |ui| {
                for (i, th) in theme::THEMES.iter().enumerate() {
                    let (r, hit) = ui.allocate_exact_size(vec2(210.0, 46.0), Sense::click());
                    let p = ui.painter();
                    // A preview in the colours of that theme.
                    let corner = 10.0 * th.round;
                    p.rect_filled(r, corner, th.bg_top);
                    p.rect_filled(r.shrink(5.0), corner * 0.6, th.card);
                    for (k, c) in [th.green, th.amber, th.blue].into_iter().enumerate() {
                        p.circle_filled(pos2(r.right() - 50.0 + k as f32 * 15.0, r.center().y), 5.0, c);
                    }
                    p.text(r.left_center() + vec2(15.0, 0.0), Align2::LEFT_CENTER, th.name, font(Weight::Semi, 13.0), th.text);
                    let chosen = theme::current() == i;
                    if chosen || hit.hovered() {
                        let color = if chosen { t().accent } else { t().muted };
                        p.rect_stroke(r, corner, Stroke::new(2.0, color), StrokeKind::Outside);
                    }
                    if hit.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        if let Err(e) = theme::select(ui.ctx(), i) {
                            self.notify(format!("Theme applied, but not saved: {e}"));
                        }
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            close = ui.button("Close").clicked();
        });
        if close || modal.should_close() {
            self.choosing_theme = false;
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let full = ui.max_rect();
        let r = Rect::from_min_size(full.min, vec2(full.width(), 53.0));
        let p = ui.painter().clone();
        p.rect_filled(r, 0.0, t().header);
        p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, t().border));
        let y = r.top() + 19.0;
        let mut title = p.text(pos2(r.left() + 32.0, y), Align2::LEFT_CENTER, "Monitor", font(Weight::Heavy, 14.0), t().header_text);
        let ver = p.text(pos2(title.right() + 8.0, y), Align2::LEFT_CENTER, format!("v{}", updater::VERSION), font(Weight::Semi, 11.0), if t().bevel { t().header_muted } else { t().accent });
        title = title.union(ver);

        let save = Rect::from_min_size(pos2(r.right() - 145.0, r.top()), vec2(137.0, 40.0));
        let tabs = Rect::from_min_size(pos2(save.left() - 196.0, r.top()), vec2(186.0, 42.0));
        let mini = Rect::from_min_size(pos2(tabs.left() - 70.0, r.top()), vec2(60.0, 40.0));
        let logb = Rect::from_min_size(pos2(mini.left() - 110.0, r.top()), vec2(102.0, 40.0));
        let sub = format!("{} · {}c {}t · {:.0} GB", self.specs.cpu, self.specs.cores, self.specs.threads, self.specs.ram_gb);
        let themes = Rect::from_min_size(pos2(logb.left() - 92.0, r.top()), vec2(84.0, 40.0));
        let room = (themes.left() - title.right() - 28.0).max(0.0);
        clipped(&p, pos2(title.right() + 14.0, y - 8.0), &sub, font(Weight::Regular, 12.0), t().header_muted, room, 1);

        for (rect, id) in [(mini, "mini"), (logb, "log"), (themes, "themes")] {
            let hit = ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            theme::surface(&p, rect, 20.0, if hit.hovered() { t().hover } else { t().pill });
            let label = match id {
                "mini" => "Mini",
                "themes" => "Themes",
                _ if self.log.is_some() => "Stop log",
                _ => "Log CSV",
            };
            let mut at = rect.center();
            if id == "log" && self.log.is_some() {
                p.circle_filled(rect.left_center() + vec2(17.0, 0.0), 3.5, t().red);
                at.x += 7.0;
            }
            p.text(at, Align2::CENTER_CENTER, label, font(Weight::Semi, 12.5), t().text);
            if hit.clicked() {
                match id {
                    "mini" => self.set_mini(ui.ctx(), true),
                    "themes" => self.choosing_theme = true,
                    _ => self.toggle_log(),
                }
            }
        }

        theme::surface(&p, tabs, 21.0, t().pill);
        for (label, detailed, x, w) in [("Overview", false, 4.0, 90.0), ("Detailed", true, 94.0, 90.0)] {
            let b = Rect::from_min_size(tabs.min + vec2(x, 0.0), vec2(w, 40.0));
            let hit = ui.interact(b, ui.scope_id().with(label), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if hit.clicked() {
                self.detailed = detailed;
            }
            let on = self.detailed == detailed;
            if on {
                theme::selected(&p, b, 20.0);
            }
            p.text(b.center(), Align2::CENTER_CENTER, label, font(Weight::Semi, 13.0), if on { t().text } else { t().muted });
        }

        let hit = ui.interact(save, ui.scope_id().with("save"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        theme::surface(&p, save, 20.0, if hit.hovered() { t().hover } else { t().pill });
        icon(&p, save.left_center() + vec2(13.0, -8.0), Icon::Image, t().text);
        p.text(save.left_center() + vec2(35.0, 0.0), Align2::LEFT_CENTER, "Save snapshot", font(Weight::Heavy, 12.5), t().text);
        if hit.clicked() {
            let notice = self.notice.clone();
            let ctx = ui.ctx().clone();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let msg = match save_png(&img) {
                    Ok(path) => format!("Saved {}", path.display()),
                    Err(e) => format!("Could not save snapshot: {e}"),
                };
                if let Ok(mut n) = notice.lock() {
                    *n = Some((msg, Instant::now()));
                }
                ctx.request_repaint();
            })));
        }
        ui.allocate_rect(r, Sense::hover());
    }

    fn state_card(&self, p: &egui::Painter, r: Rect) {
        panel(p, r);
        let s = &self.now;
        let load = s.cpu_load.unwrap_or(0.0).max(s.gpu_load.unwrap_or(0.0));
        let hot = s.cpu_temp.is_some_and(|t| t >= 85.0)
            || s.gpu_temp.is_some_and(|t| t >= 85.0)
            || s.nvme_temp.is_some_and(|t| t >= 70.0);
        let (state, color, text) = if hot {
            ("Hot", t().red, "A temperature is high, check cooling")
        } else if load >= 60.0 {
            ("Busy", t().green, "Working hard")
        } else {
            ("Idle", t().muted, "Running normally")
        };
        let l = r.left() + 21.0;
        let right = r.right() - 21.0;
        let heading = p.text(pos2(l, r.top() + 33.0), Align2::LEFT_CENTER, "System state", font(Weight::Heavy, 16.0), t().text);
        let pill = Rect::from_min_size(pos2(heading.right() + 18.0, r.top() + 21.0), vec2(58.0, 24.0));
        theme::surface(p, pill, 12.0, t().pill);
        p.circle_filled(pill.left_center() + vec2(13.0, 0.0), 3.0, if state == "Idle" { t().text } else { color });
        p.text(pill.left_center() + vec2(22.0, 0.0), Align2::LEFT_CENTER, state, font(Weight::Semi, 12.0), t().text);

        let (msg, msg_color) = if s.lhm_ok {
            (text, t().text)
        } else {
            ("Temperatures unavailable: start LibreHardwareMonitor and turn on its Remote Web Server", t().warn)
        };
        clipped(p, pos2(l, r.top() + 62.0), msg, font(Weight::Regular, 13.0), msg_color, r.width() * 0.62, 1);
        let fmt = |v: Option<f32>| v.map_or("–".into(), |v| format!("{v:.0} °C"));
        p.text(
            pos2(right, r.top() + 70.0),
            Align2::RIGHT_CENTER,
            format!("Peak: CPU {} · GPU {}", fmt(self.peak_cpu), fmt(self.peak_gpu)),
            font(Weight::Regular, 12.5),
            t().muted,
        );
        let bar = Rect::from_min_max(pos2(l, r.top() + 96.0), pos2(right, r.top() + 104.0));
        theme::well(p, bar, t().track);
        if load >= 2.0 {
            let w = bar.width() * (load / 100.0).min(1.0);
            p.rect_filled(Rect::from_min_size(bar.min, vec2(w, bar.height())), 4.0, if hot { t().red } else if t().bevel { t().accent } else { t().green });
        }
    }

    fn cards(&self) -> Vec<Card<'_>> {
        let s = &self.now;
        let h = &self.history;
        let int = |v: Option<f32>| v.map(|v| format!("{v:.0}"));
        let gpu = s.gpu_name.clone().or_else(|| self.specs.gpu.clone()).unwrap_or_else(|| "GPU".into());
        let mb = 1024.0 * 1024.0;
        let new = |icon, title, value, unit: &str, caption: String, series, max, color, fill| Card {
            icon, title, value, unit: unit.to_string(), caption, series, max, color, fill, second: None,
        };
        let cpu = format!("{} · {} cores · {} threads", self.specs.cpu, self.specs.cores, self.specs.threads);
        let part = |v: Option<f32>| v.map_or("–".into(), |v| format!("{v:.0} W"));
        let peak = |x: &Series| x.0.iter().flatten().fold(0.0f32, |a, b| a.max(*b));
        let mut all = vec![
            new(Icon::Gauge, "CPU load", int(s.cpu_load), "%", cpu.clone(), &h.cpu_load, 100.0, t().green, false),
            new(Icon::Thermometer, "CPU temp", int(s.cpu_temp), "°C", self.specs.cpu.clone(), &h.cpu_temp, 100.0, t().amber, true),
            new(Icon::Gpu, "GPU load", int(s.gpu_load), "%", gpu.clone(), &h.gpu_load, 100.0, t().green, false),
            new(Icon::Thermometer, "GPU temp", int(s.gpu_temp), "°C", gpu.clone(), &h.gpu_temp, 100.0, t().amber, true),
        ];
        if self.detailed {
            let total = s.vram_total.map(|t| t / 1024.0);
            let mut clock = new(
                Icon::Gauge,
                "Clock speed",
                s.cpu_clock.map(|v| format!("{:.2}", v / 1000.0)),
                "GHz",
                "CPU average".into(),
                &h.cpu_clock,
                peak(&h.cpu_clock) * 1.1,
                t().green,
                false,
            );
            clock.second = Some((s.gpu_clock.map_or("–".into(), |v| format!("{v:.0}")), "MHz", "GPU core"));
            let mut fans: Vec<String> = Vec::new();
            if let Some((name, _)) = &s.cpu_fan {
                fans.push(name.clone());
            }
            if let Some(v) = s.gpu_fan {
                fans.push(format!("GPU {v:.0} RPM"));
            }
            fans.extend(s.other_fans.iter().map(|(n, v)| format!("{n} {v:.0}")));
            let fan = new(
                Icon::Fan,
                "Fans",
                int(s.cpu_fan.as_ref().map(|f| f.1)),
                "RPM",
                if fans.is_empty() { "No fan sensors found".into() } else { fans.join(" · ") },
                &h.fan,
                peak(&h.fan) * 1.2,
                t().blue,
                false,
            );
            let has_ram = s.ram_total_gb > 0.0;
            let ram = new(
                Icon::Ram,
                "RAM",
                has_ram.then(|| format!("{:.1}", s.ram_used_gb)),
                &format!("/ {:.0} GB", self.specs.ram_gb),
                if has_ram { format!("{:.0} % in use", 100.0 * s.ram_used_gb / s.ram_total_gb) } else { String::new() },
                &h.ram,
                s.ram_total_gb.max(1.0),
                t().green,
                true,
            );
            // Shown in megabits, the unit internet plans use.
            let mbit = |v: f32| v * 8.0 / 1_000_000.0;
            let net = new(
                Icon::Network,
                "Network",
                s.net_down.map(|v| format!("{:.1}", mbit(v))),
                "Mbps",
                format!(
                    "Up {} Mbps · {}",
                    s.net_up.map_or("–".into(), |v| format!("{:.1}", mbit(v))),
                    s.net_name.as_deref().unwrap_or("no adapter")
                ),
                &h.net,
                peak(&h.net).max(125_000.0),
                t().blue,
                false,
            );
            all.extend([clock, fan, ram]);
            all.extend([
                new(
                    Icon::Layers,
                    "VRAM",
                    s.vram_used.map(|v| format!("{:.1}", v / 1024.0)),
                    &total.map_or("GB".into(), |t| format!("/ {t:.0} GB")),
                    "Video memory in use".into(),
                    &h.vram,
                    s.vram_total.unwrap_or(1.0),
                    t().green,
                    true,
                ),
                new(
                    Icon::Bolt,
                    "Power",
                    int(total_power(s)),
                    "W",
                    format!("CPU {} · GPU {}", part(s.cpu_power), part(s.gpu_power)),
                    &h.power,
                    peak(&h.power) * 1.1,
                    t().green,
                    true,
                ),
                new(
                    Icon::Chip,
                    "NVMe temp",
                    int(s.nvme_temp),
                    "°C",
                    s.nvme_name.clone().unwrap_or_else(|| "No NVMe sensor found".into()),
                    &h.nvme,
                    90.0,
                    t().amber,
                    true,
                ),
                new(
                    Icon::Drive,
                    "Disk read",
                    s.disk_read.map(|v| format!("{:.1}", v / mb)),
                    "MB/s",
                    s.disk_write.map_or(String::new(), |v| format!("Write {:.1} MB/s", v / mb)),
                    &h.disk,
                    peak(&h.disk).max(mb),
                    t().blue,
                    false,
                ),
                net,
            ]);
        }
        all
    }

    fn specs_panel(&self, p: &egui::Painter, r: Rect) {
        panel(p, r);
        let l = r.left() + 21.0;
        let w = r.width() - 42.0;
        p.text(pos2(l, r.top() + 30.0), Align2::LEFT_CENTER, "PC specs", font(Weight::Heavy, 16.0), t().text);
        let ram = match self.specs.ram_mhz {
            Some(mhz) => format!("{:.0} GB · {mhz} MHz", self.specs.ram_gb),
            None => format!("{:.0} GB", self.specs.ram_gb),
        };
        let rows = [
            ("Processor", format!("{} · {}c {}t", self.specs.cpu, self.specs.cores, self.specs.threads)),
            ("Memory", ram),
            ("Graphics", self.now.gpu_name.clone().or_else(|| self.specs.gpu.clone()).unwrap_or_else(|| "Not detected".into())),
            ("RAM in use", format!("{:.1} / {:.1} GB", self.now.ram_used_gb, self.now.ram_total_gb)),
            ("System", self.specs.os.clone()),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = r.top() + 56.0 + i as f32 * 42.0;
            p.text(pos2(l, y), Align2::LEFT_TOP, *k, font(Weight::Regular, 12.0), t().muted);
            clipped(p, pos2(l, y + 17.0), v, font(Weight::Semi, 13.0), t().text, w, 1);
        }
    }

    fn history_panel(&self, p: &egui::Painter, r: Rect) {
        panel(p, r);
        let l = r.left() + 21.0;
        let right = r.right() - 21.0;
        p.text(pos2(l, r.top() + 30.0), Align2::LEFT_CENTER, "Temperature history", font(Weight::Heavy, 16.0), t().text);
        let mut x = right;
        for (name, color) in [("NVMe", t().blue), ("GPU", t().green), ("CPU", t().amber)] {
            let t = p.text(pos2(x, r.top() + 30.0), Align2::RIGHT_CENTER, name, font(Weight::Regular, 12.0), t().muted);
            if theme::t().bevel {
                p.circle_filled(pos2(t.left() - 9.0, r.top() + 30.0), 5.0, Color32::BLACK);
            }
            p.circle_filled(pos2(t.left() - 9.0, r.top() + 30.0), 3.5, color);
            x = t.left() - 28.0;
        }
        let g = Rect::from_min_max(pos2(l + 34.0, r.top() + 60.0), pos2(right, r.bottom() - 30.0));
        if let Some((screen, _)) = t().screen {
            theme::well(p, g.expand(4.0), screen);
        }
        let grid = t().screen.map_or(t().border, |s| s.1);
        for deg in [0, 25, 50, 75, 100] {
            let y = g.bottom() - g.height() * deg as f32 / 100.0;
            p.line_segment([pos2(g.left(), y), pos2(g.right(), y)], Stroke::new(1.0, grid));
            p.text(pos2(g.left() - 8.0, y), Align2::RIGHT_CENTER, format!("{deg}°"), font(Weight::Regular, 11.0), t().muted);
        }
        p.text(pos2(g.left(), r.bottom() - 16.0), Align2::LEFT_CENTER, format!("{HISTORY} s ago"), font(Weight::Regular, 11.0), t().muted);
        p.text(pos2(g.right(), r.bottom() - 16.0), Align2::RIGHT_CENTER, "now", font(Weight::Regular, 11.0), t().muted);
        for (s, c) in [(&self.history.cpu_temp, t().amber), (&self.history.gpu_temp, t().green), (&self.history.nvme, t().blue)] {
            if s.0.iter().flatten().count() > 1 {
                graph(p, g, s, 100.0, c, false);
            }
        }
    }

    fn body(&self, ui: &mut egui::Ui) {
        const GAP: f32 = 18.0;
        let avail = ui.available_width();
        let width = (avail - 48.0).clamp(300.0, 1432.0);
        let cards = self.cards();
        let cols = if width >= 1000.0 { 4 } else if width >= 520.0 { 2 } else { 1 };
        let rows = cards.len().div_ceil(cols);
        let wide = width >= 900.0;
        let bottom = if !wide && self.detailed { 280.0 * 2.0 + GAP } else { 280.0 };
        let height = 30.0 + 127.0 + 26.0 + rows as f32 * (195.0 + GAP) + 8.0 + 72.0 + 26.0 + bottom + GAP + 72.0 + 24.0;
        let (area, _) = ui.allocate_exact_size(vec2(avail, height), Sense::hover());
        let p = ui.painter().clone();
        let p = &p;
        let x = area.left() + ((avail - width) / 2.0).max(0.0).floor();
        let mut y = area.top() + 30.0;

        self.state_card(p, Rect::from_min_size(pos2(x, y), vec2(width, 127.0)));
        y += 127.0 + 26.0;

        let cw = (width - GAP * (cols - 1) as f32) / cols as f32;
        for (i, c) in cards.into_iter().enumerate() {
            let at = pos2(x + (i % cols) as f32 * (cw + GAP), y + (i / cols) as f32 * (195.0 + GAP));
            card(p, Rect::from_min_size(at, vec2(cw, 195.0)), c);
        }
        y += rows as f32 * (195.0 + GAP) + 8.0;

        let e = Rect::from_min_size(pos2(x, y), vec2(width, 72.0));
        panel(p, e);
        p.text(e.min + vec2(21.0, 23.0), Align2::LEFT_CENTER, "Energy since start", font(Weight::Regular, 12.0), t().muted);
        let energy = if total_power(&self.now).is_none() && self.energy_wh == 0.0 {
            "–".to_string()
        } else if self.energy_wh >= 1000.0 {
            format!("{:.2} kWh", self.energy_wh / 1000.0)
        } else {
            format!("{:.1} Wh", self.energy_wh)
        };
        p.text(e.min + vec2(21.0, 47.0), Align2::LEFT_CENTER, energy, font(Weight::Heavy, 15.0), t().text);
        p.text(e.right_center() - vec2(21.0, 0.0), Align2::RIGHT_CENTER, "CPU + GPU only", font(Weight::Regular, 12.0), t().muted);
        y += 72.0 + 26.0;

        if !self.detailed {
            self.specs_panel(p, Rect::from_min_size(pos2(x, y), vec2(width, 280.0)));
        } else if wide {
            let left = (width * 0.29).floor();
            self.specs_panel(p, Rect::from_min_size(pos2(x, y), vec2(left, 280.0)));
            self.history_panel(p, Rect::from_min_size(pos2(x + left + GAP, y), vec2(width - left - GAP, 280.0)));
        } else {
            self.specs_panel(p, Rect::from_min_size(pos2(x, y), vec2(width, 280.0)));
            self.history_panel(p, Rect::from_min_size(pos2(x, y + 280.0 + GAP), vec2(width, 280.0)));
        }
        self.version_bar(ui, Rect::from_min_size(pos2(x, y + bottom + GAP), vec2(width, 72.0)));
    }
}

impl eframe::App for App {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Runs even while minimised, so energy keeps counting.
        self.receive();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        theme::background(ui.painter(), ui.max_rect());
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        if self.mini {
            self.mini_view(ui);
            return;
        }
        self.check_picked();
        self.header(ui);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.body(ui));

        self.confirm_update(ui.ctx());
        self.theme_picker(ui.ctx());
        let notice = self.notice.lock().ok().and_then(|n| n.clone());
        if let Some((msg, at)) = notice {
            if at.elapsed().as_secs() < 5 {
                let screen = ui.max_rect();
                let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("toast")));
                let galley = p.layout_no_wrap(msg, font(Weight::Semi, 12.5), t().text);
                let r = Rect::from_center_size(screen.center_bottom() - vec2(0.0, 34.0), galley.size() + vec2(32.0, 18.0));
                p.rect(r, 10.0 * t().round, t().menu, Stroke::new(1.0, t().accent), StrokeKind::Inside);
                p.galley(r.min + vec2(16.0, 9.0), galley, t().text);
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
            }
        }
    }
}

/// Window and taskbar icon.
fn app_icon() -> egui::IconData {
    let png = include_bytes!("../assets/logo-256.png");
    // The file is built into the app, so decoding it cannot fail at run time.
    let img = image::load_from_memory(png).expect("bundled logo is a valid PNG").into_rgba8();
    let (width, height) = img.dimensions();
    egui::IconData { rgba: img.into_raw(), width, height }
}

fn main() -> eframe::Result {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `--install <file>` does the same as the Install update button, without the window.
    if args.first().map(String::as_str) == Some("--install") {
        let result = args
            .get(1)
            .ok_or_else(|| "Missing file name".to_string())
            .and_then(|f| updater::load(std::path::Path::new(f)))
            .and_then(|u| updater::install_and_restart(&u, &[]));
        if let Err(e) = result {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    updater::cleanup();
    args.truncate(1);
    let url = args.first().cloned().unwrap_or_else(|| "http://127.0.0.1:8085/data.json".into());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PC Monitor")
            .with_icon(Arc::new(app_icon()))
            .with_inner_size([1500.0, 900.0])
            .with_min_inner_size([720.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "PC Monitor",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            theme::load(&cc.egui_ctx);
            let (tx, rx) = sensors::channel();
            let ctx = cc.egui_ctx.clone();
            sensors::spawn(url, tx, move || ctx.request_repaint());
            let (pick, picked) = std::sync::mpsc::channel();
            Ok(Box::new(App {
                rx,
                now: Sample::default(),
                specs: sensors::specs(),
                history: History::default(),
                energy_wh: 0.0,
                last_sample: None,
                peak_cpu: None,
                peak_gpu: None,
                detailed: true,
                choosing_theme: false,
                args,
                pick,
                picked,
                pending: None,
                log: None,
                mini: false,
                restore: None,
                notice: Arc::default(),
            }))
        }),
    )
}
