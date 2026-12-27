//! The ten colour themes, their backgrounds and the saved choice.

use eframe::egui::{self, pos2, vec2, Color32, CornerRadius, Mesh, Pos2, Rect, Stroke, StrokeKind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// A see-through colour (egui stores colours premultiplied).
const fn glass(c: u32, a: u8) -> Color32 {
    const fn m(v: u32, a: u8) -> u8 {
        (v * a as u32 / 255) as u8
    }
    Color32::from_rgba_premultiplied(m((c >> 16) & 255, a), m((c >> 8) & 255, a), m(c & 255, a), a)
}

/// A soft colour glow: position as a fraction of the window, radius in points.
pub struct Glow(f32, f32, f32, Color32);

pub struct Theme {
    pub name: &'static str,
    pub light: bool,
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    pub glows: &'static [Glow],
    pub header: Color32,
    pub header_text: Color32,
    pub header_muted: Color32,
    pub card: Color32,
    pub border: Color32,
    pub pill: Color32,
    pub hover: Color32,
    pub track: Color32,
    /// Opaque background for pop-ups.
    pub menu: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub blue: Color32,
    pub accent: Color32,
    pub warn: Color32,
    /// Multiplies every corner radius; 0 gives square corners.
    pub round: f32,
    /// Raised 3D edges, as in Windows 95.
    pub bevel: bool,
    /// Black graph screen with a dim grid.
    pub screen: Option<(Color32, Color32)>,
    pub mono: bool,
    pub scanlines: bool,
    /// Bright line along the top edge of panels, like light on glass.
    pub shine: bool,
}

const MIDNIGHT: Theme = Theme {
    name: "Midnight",
    light: false,
    bg_top: rgb(0x0D1117),
    bg_bottom: rgb(0x0D1117),
    glows: &[],
    header: rgb(0x0E1219),
    header_text: rgb(0xF0F3F7),
    header_muted: rgb(0x8B95A5),
    card: rgb(0x151B23),
    border: rgb(0x262D38),
    pill: rgb(0x262D37),
    hover: rgb(0x333C49),
    track: rgb(0x1D2431),
    menu: rgb(0x151B23),
    text: rgb(0xF0F3F7),
    muted: rgb(0x8B95A5),
    green: rgb(0x34D399),
    amber: rgb(0xF0AA3C),
    red: rgb(0xEF5A5A),
    blue: rgb(0x38A0FF),
    accent: rgb(0x93C5FD),
    warn: rgb(0xF0AA3C),
    round: 1.0,
    bevel: false,
    screen: None,
    mono: false,
    scanlines: false,
    shine: false,
};

pub static THEMES: [Theme; 10] = [
    MIDNIGHT,
    Theme {
        name: "Frosted Glass",
        bg_top: rgb(0x14233F),
        bg_bottom: rgb(0x2A1B47),
        glows: &[
            Glow(0.12, 0.18, 520.0, glass(0x22D3EE, 150)),
            Glow(0.88, 0.30, 560.0, glass(0xA855F7, 150)),
            Glow(0.45, 0.95, 620.0, glass(0x3B82F6, 140)),
            Glow(0.70, 0.72, 360.0, glass(0xF472B6, 100)),
        ],
        header: glass(0xFFFFFF, 18),
        header_muted: rgb(0xC3CCE0),
        card: glass(0xFFFFFF, 26),
        border: glass(0xFFFFFF, 55),
        pill: glass(0xFFFFFF, 36),
        hover: glass(0xFFFFFF, 60),
        track: glass(0x000000, 60),
        menu: rgb(0x232B4A),
        muted: rgb(0xC3CCE0),
        accent: rgb(0xA5F3FC),
        round: 1.3,
        shine: true,
        ..MIDNIGHT
    },
    Theme {
        name: "Apple Glass",
        light: true,
        bg_top: rgb(0xE8EEF9),
        bg_bottom: rgb(0xF6EEF4),
        glows: &[
            Glow(0.10, 0.20, 500.0, glass(0x5AC8FA, 120)),
            Glow(0.90, 0.20, 520.0, glass(0xFF9FCB, 120)),
            Glow(0.55, 0.90, 600.0, glass(0xB4A0FF, 120)),
            Glow(0.25, 0.80, 380.0, glass(0xFFD58A, 110)),
        ],
        header: glass(0xFFFFFF, 140),
        header_text: rgb(0x1D1D1F),
        header_muted: rgb(0x55555C),
        card: glass(0xFFFFFF, 150),
        border: glass(0xFFFFFF, 230),
        pill: glass(0xFFFFFF, 190),
        hover: rgb(0xFFFFFF),
        track: glass(0x000000, 22),
        menu: rgb(0xFBFBFD),
        text: rgb(0x1D1D1F),
        muted: rgb(0x55555C),
        green: rgb(0x1F9D55),
        amber: rgb(0xD97706),
        red: rgb(0xD70015),
        blue: rgb(0x007AFF),
        accent: rgb(0x007AFF),
        warn: rgb(0x9A5200),
        round: 1.5,
        shine: true,
        ..MIDNIGHT
    },
    Theme {
        name: "Royal Purple",
        bg_top: rgb(0x1A0F2E),
        bg_bottom: rgb(0x0F0920),
        glows: &[Glow(0.5, 0.0, 700.0, glass(0x7C3AED, 70))],
        header: rgb(0x170D2A),
        header_muted: rgb(0xB4A3D6),
        card: rgb(0x241640),
        border: rgb(0x432A72),
        pill: rgb(0x3A2466),
        hover: rgb(0x4C3085),
        track: rgb(0x33215A),
        menu: rgb(0x241640),
        muted: rgb(0xB4A3D6),
        green: rgb(0xC084FC),
        amber: rgb(0xF472B6),
        blue: rgb(0x60A5FA),
        accent: rgb(0xD8B4FE),
        ..MIDNIGHT
    },
    Theme {
        name: "Hacker",
        bg_top: rgb(0x000000),
        bg_bottom: rgb(0x020A02),
        header: rgb(0x000000),
        header_text: rgb(0x39FF6A),
        header_muted: rgb(0x1FA947),
        card: rgb(0x031007),
        border: rgb(0x0F5C26),
        pill: rgb(0x07220E),
        hover: rgb(0x0C3A18),
        track: rgb(0x08220F),
        menu: rgb(0x031007),
        text: rgb(0x39FF6A),
        muted: rgb(0x1FA947),
        green: rgb(0x39FF6A),
        amber: rgb(0xB6FF3B),
        red: rgb(0xFF4D4D),
        blue: rgb(0x2EF2C9),
        accent: rgb(0x39FF6A),
        warn: rgb(0xD7FF3B),
        round: 0.2,
        mono: true,
        scanlines: true,
        ..MIDNIGHT
    },
    Theme {
        name: "Crimson Red",
        bg_top: rgb(0x1C090C),
        bg_bottom: rgb(0x0E0405),
        glows: &[Glow(0.85, 0.05, 600.0, glass(0xDC2626, 75))],
        header: rgb(0x18070A),
        header_muted: rgb(0xC79A9F),
        card: rgb(0x251015),
        border: rgb(0x55212A),
        pill: rgb(0x46171F),
        hover: rgb(0x61222D),
        track: rgb(0x3A161C),
        menu: rgb(0x251015),
        muted: rgb(0xC79A9F),
        green: rgb(0xFF4D5E),
        amber: rgb(0xFF9F43),
        red: rgb(0xFF2D2D),
        blue: rgb(0xF3D9DC),
        accent: rgb(0xFF8A95),
        ..MIDNIGHT
    },
    Theme {
        name: "Windows 95",
        light: true,
        bg_top: rgb(0x008080),
        bg_bottom: rgb(0x008080),
        header: rgb(0x000080),
        header_text: rgb(0xFFFFFF),
        header_muted: rgb(0xD0D8FF),
        card: rgb(0xC0C0C0),
        border: rgb(0x808080),
        pill: rgb(0xC0C0C0),
        hover: rgb(0xD8D8D8),
        track: rgb(0xFFFFFF),
        menu: rgb(0xC0C0C0),
        text: rgb(0x000000),
        muted: rgb(0x303030),
        green: rgb(0x00E000),
        amber: rgb(0xFFE000),
        red: rgb(0xC00000),
        blue: rgb(0x00D0FF),
        accent: rgb(0x000080),
        warn: rgb(0x800000),
        round: 0.0,
        bevel: true,
        screen: Some((rgb(0x000000), rgb(0x005000))),
        ..MIDNIGHT
    },
    Theme {
        name: "Deep Ocean",
        bg_top: rgb(0x062B3F),
        bg_bottom: rgb(0x020D18),
        glows: &[Glow(0.2, 0.0, 640.0, glass(0x0EA5E9, 75))],
        header: rgb(0x052031),
        header_muted: rgb(0x8FB8CC),
        card: rgb(0x0A2638),
        border: rgb(0x164863),
        pill: rgb(0x123B55),
        hover: rgb(0x1A5273),
        track: rgb(0x113349),
        menu: rgb(0x0A2638),
        muted: rgb(0x8FB8CC),
        green: rgb(0x2DD4BF),
        amber: rgb(0xFBBF24),
        blue: rgb(0x38BDF8),
        accent: rgb(0x67E8F9),
        ..MIDNIGHT
    },
    Theme {
        name: "Synthwave",
        bg_top: rgb(0x1B0B38),
        bg_bottom: rgb(0x3A0D45),
        glows: &[
            Glow(0.50, 1.02, 700.0, glass(0xFF6A3D, 130)),
            Glow(0.10, 0.10, 460.0, glass(0xFF2E97, 80)),
        ],
        header: rgb(0x180932),
        header_muted: rgb(0xC9A9E8),
        card: glass(0x12062A, 215),
        border: rgb(0x8B2C8F),
        pill: rgb(0x3B1459),
        hover: rgb(0x551D7C),
        track: rgb(0x2D1148),
        menu: rgb(0x1E0B3A),
        muted: rgb(0xC9A9E8),
        green: rgb(0x22F5E0),
        amber: rgb(0xFFB443),
        red: rgb(0xFF3864),
        blue: rgb(0xFF4FD8),
        accent: rgb(0x22F5E0),
        ..MIDNIGHT
    },
    Theme {
        name: "Snow Light",
        light: true,
        bg_top: rgb(0xF4F6F9),
        bg_bottom: rgb(0xF4F6F9),
        header: rgb(0xFFFFFF),
        header_text: rgb(0x111827),
        header_muted: rgb(0x5B6472),
        card: rgb(0xFFFFFF),
        border: rgb(0xD9DEE7),
        pill: rgb(0xE9EDF3),
        hover: rgb(0xDCE2EC),
        track: rgb(0xE9EDF3),
        menu: rgb(0xFFFFFF),
        text: rgb(0x111827),
        muted: rgb(0x5B6472),
        green: rgb(0x059669),
        amber: rgb(0xD97706),
        red: rgb(0xDC2626),
        blue: rgb(0x2563EB),
        accent: rgb(0x2563EB),
        warn: rgb(0x92400E),
        ..MIDNIGHT
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn t() -> &'static Theme {
    &THEMES[CURRENT.load(Ordering::Relaxed) % THEMES.len()]
}

pub fn current() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

fn settings_file() -> PathBuf {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"));
    base.map(PathBuf::from).unwrap_or_default().join("PC Monitor").join("theme.txt")
}

fn index_of(name: &str) -> Option<usize> {
    THEMES.iter().position(|t| t.name == name.trim())
}

/// Restore the theme used last time.
pub fn load(ctx: &egui::Context) {
    let saved = std::fs::read_to_string(settings_file()).ok().and_then(|s| index_of(&s));
    CURRENT.store(saved.unwrap_or(0), Ordering::Relaxed);
    apply(ctx);
}

/// Switch theme and remember it.
pub fn select(ctx: &egui::Context, index: usize) -> std::io::Result<()> {
    CURRENT.store(index, Ordering::Relaxed);
    apply(ctx);
    let file = settings_file();
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(file, t().name)
}

/// Colours for the standard widgets used in pop-ups.
fn apply(ctx: &egui::Context) {
    let th = t();
    let mut v = if th.light { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.override_text_color = Some(th.text);
    v.window_fill = th.menu;
    v.window_stroke = Stroke::new(1.0, th.border);
    v.window_corner_radius = radius(10.0);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.corner_radius = radius(6.0);
        w.weak_bg_fill = th.pill;
        w.bg_stroke = Stroke::new(1.0, th.border);
    }
    v.widgets.hovered.weak_bg_fill = th.hover;
    ctx.set_theme(if th.light { egui::Theme::Light } else { egui::Theme::Dark });
    ctx.set_visuals(v);
}

fn radius(r: f32) -> CornerRadius {
    CornerRadius::same((r * t().round).round().min(255.0) as u8)
}

fn bevel(p: &egui::Painter, r: Rect, sunken: bool) {
    let (mut hi, mut lo) = (rgb(0xFFFFFF), rgb(0x404040));
    if sunken {
        std::mem::swap(&mut hi, &mut lo);
    }
    let r = r.shrink(1.0);
    p.line_segment([r.left_top(), r.right_top()], Stroke::new(2.0, hi));
    p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(2.0, hi));
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(2.0, lo));
    p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(2.0, lo));
}

/// Every panel, button and pill is drawn through here so it follows the theme.
pub fn surface(p: &egui::Painter, r: Rect, corner: f32, fill: Color32) {
    let th = t();
    if th.bevel {
        p.rect_filled(r, 0.0, fill);
        bevel(p, r, false);
        return;
    }
    p.rect(r, radius(corner), fill, Stroke::new(1.0, th.border), StrokeKind::Inside);
    if th.shine {
        let inset = corner * th.round;
        p.line_segment(
            [r.left_top() + vec2(inset, 1.5), r.right_top() + vec2(-inset, 1.5)],
            Stroke::new(1.0, glass(0xFFFFFF, if th.light { 255 } else { 70 })),
        );
    }
}

/// Outline for the selected item.
pub fn selected(p: &egui::Painter, r: Rect, corner: f32) {
    if t().bevel {
        p.rect_filled(r, 0.0, rgb(0xDFDFDF));
        bevel(p, r, true);
    } else {
        p.rect(r, radius(corner), t().pill, Stroke::new(2.0, t().accent), StrokeKind::Inside);
    }
}

/// The recessed bar or graph area.
pub fn well(p: &egui::Painter, r: Rect, fill: Color32) {
    p.rect_filled(r, radius(4.0), fill);
    if t().bevel {
        bevel(p, r.expand(2.0), true);
    }
}

fn glow(p: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    const STEPS: u32 = 48;
    const RINGS: u32 = 8;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    // Several rings with a smooth falloff, so no hard edge shows.
    for ring in 1..=RINGS {
        let f = ring as f32 / RINGS as f32;
        let fade = (1.0 - f * f).powi(2);
        for i in 0..STEPS {
            let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + vec2(a.cos(), a.sin()) * size * f, color.gamma_multiply(fade));
        }
    }
    let at = |ring: u32, i: u32| 1 + (ring - 1) * STEPS + i % STEPS;
    for i in 0..STEPS {
        mesh.add_triangle(0, at(1, i), at(1, i + 1));
        for ring in 1..RINGS {
            mesh.add_triangle(at(ring, i), at(ring + 1, i), at(ring + 1, i + 1));
            mesh.add_triangle(at(ring, i), at(ring + 1, i + 1), at(ring, i + 1));
        }
    }
    p.add(mesh);
}

pub fn background(p: &egui::Painter, r: Rect) {
    let th = t();
    let mut mesh = Mesh::default();
    mesh.colored_vertex(r.left_top(), th.bg_top);
    mesh.colored_vertex(r.right_top(), th.bg_top);
    mesh.colored_vertex(r.right_bottom(), th.bg_bottom);
    mesh.colored_vertex(r.left_bottom(), th.bg_bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
    for g in th.glows {
        glow(p, pos2(r.left() + r.width() * g.0, r.top() + r.height() * g.1), g.2, g.3);
    }
    if th.scanlines {
        let mut y = r.top();
        while y < r.bottom() {
            p.line_segment([pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, glass(0x39FF6A, 12)));
            y += 4.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_themes_with_unique_names() {
        for (i, th) in THEMES.iter().enumerate() {
            assert_eq!(index_of(th.name), Some(i));
        }
        assert_eq!(index_of("nope"), None);
    }
}
