//! Draws the launcher, with the look of the web's: the art of the chosen game behind, its cover lifted and lit.
//! Everything is measured in points of a screen 720 high, whatever it has.

use crate::{
    catalog::Language,
    files::Status,
    state::{Dialog, State},
};
use egui::{
    Align, Align2, Color32, ColorImage, Context, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily,
    FontId, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
    epaint::RectShape, pos2, text::LayoutJob, vec2,
};
use std::{path::Path, sync::Arc};

/// The height of the screen, in points, and the least width that is laid out.
const HEIGHT: f32 = 720.0;
const LEAST_WIDTH: f32 = 960.0;

const BACKGROUND: Color32 = Color32::from_rgb(7, 8, 12);
const PANEL: Color32 = Color32::from_rgb(24, 27, 37);
const TEXT: Color32 = Color32::from_rgb(244, 246, 251);
const SOFT: Color32 = Color32::from_rgb(205, 211, 223);
const MUTED: Color32 = Color32::from_rgb(142, 151, 169);
const GOOD: Color32 = Color32::from_rgb(74, 222, 128);
const WARNING: Color32 = Color32::from_rgb(251, 191, 36);

const GUTTER: f32 = 64.0;
const TILE: f32 = 236.0;
const GAP: f32 = 30.0;
const TILES_TOP: f32 = 118.0;
const EVERYTHING: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1.0, 1.0) };

/// How many pixels a point has in a screen.
pub fn scale(pixels: (u32, u32)) -> f32 {
    (pixels.1 as f32 / HEIGHT).min(pixels.0 as f32 / LEAST_WIDTH).max(0.1)
}

/// What was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Game(usize),
    Play,
    /// The button of a dialog: `true`, the one of the right.
    Answer(bool),
}

pub struct Art {
    cover: TextureHandle,
    /// Tiny, so that it is blurred when it fills the screen.
    backdrop: TextureHandle,
}

impl Art {
    /// Without its picture, a game has a plain one of its colour.
    pub fn load(context: &Context, path: &Path, accent: [u8; 3]) -> (Self, Option<String>) {
        let (picture, problem) = match image::open(path) {
            Ok(picture) => (picture.to_rgb8(), None),
            Err(error) => {
                (image::RgbImage::from_pixel(8, 8, image::Rgb(accent)), Some(format!("{}: {error}", path.display())))
            }
        };
        let texture = |name: &str, picture: &image::RgbImage, options| {
            let size = [picture.width() as usize, picture.height() as usize];
            context.load_texture(name, ColorImage::from_rgb(size, picture.as_raw()), options)
        };
        let small = image::imageops::thumbnail(&picture, 12, 12);
        let small = image::imageops::blur(&small, 1.2);
        let options = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
        let art = Self {
            cover: texture("cover", &picture, options),
            backdrop: texture("backdrop", &small, TextureOptions::LINEAR),
        };
        (art, problem)
    }
}

pub fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    for (name, bytes) in [
        ("medium", &include_bytes!("../assets/Inter-Medium.ttf")[..]),
        ("bold", &include_bytes!("../assets/Inter-Bold.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        fonts.families.insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec!["medium".into()]);
    }
    fonts
}

fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn faded(color: Color32, by: f32) -> Color32 {
    color.gamma_multiply(by)
}

/// Text in lines of `width` at most. Returns where it ends.
fn paragraph(painter: &Painter, at: Pos2, width: f32, lines: usize, font: FontId, color: Color32, text: &str) -> f32 {
    let mut job = LayoutJob::simple(text.into(), font.clone(), color, width);
    job.wrap.max_rows = lines;
    job.sections[0].format.line_height = Some(font.size * 1.45);
    let galley = painter.layout_job(job);
    let bottom = at.y + galley.size().y;
    painter.galley(at, galley, color);
    bottom
}

pub fn draw(ui: &mut Ui, state: &State, art: &[Art]) -> Option<Click> {
    let context = ui.ctx().clone();
    let screen = context.content_rect();
    let painter = ui.painter().clone();
    draw_backdrop(&painter, &context, screen, state, art);

    painter.text(pos2(GUTTER, 52.0), Align2::LEFT_CENTER, "play.germade", bold(24.0), TEXT);

    // Under a dialog, or while a game opens, nothing of this can be clicked.
    let free = state.dialog.is_none() && state.playing.is_none();
    let mut click = None;
    // The covers move when they do not fit.
    let step = TILE + GAP;
    let room = (screen.width() - 2.0 * GUTTER).max(TILE);
    let all = step * state.games.len() as f32 - GAP;
    let wanted = (step * state.focus as f32 + TILE / 2.0 - room / 2.0).clamp(0.0, (all - room).max(0.0));
    let moved = context.animate_value_with_time(Id::unique("moved"), wanted, 0.22);
    for (index, (game, art)) in state.games.iter().zip(art).enumerate() {
        let near = context.animate_bool_with_time(Id::unique(("near", index)), index == state.focus, 0.16);
        let place = Rect::from_min_size(pos2(GUTTER + step * index as f32 - moved, TILES_TOP), Vec2::splat(TILE));
        let tile = place.expand(6.0 * near);
        let [r, g, b] = game.accent();
        let accent = Color32::from_rgb(r, g, b);
        let radius = CornerRadius::same(22);
        if near > 0.0 {
            let glow = egui::Shadow { offset: [0, 10], blur: 46, spread: 6, color: faded(accent, 0.75 * near) };
            painter.add(glow.as_shape(tile, radius));
        }
        let light = Color32::WHITE.lerp_to_gamma(Color32::from_gray(120), 1.0 - near);
        painter.add(RectShape::filled(tile, radius, light).with_texture(art.cover.id(), EVERYTHING));
        painter.rect_stroke(
            tile.expand(5.0 * near),
            CornerRadius::same(27),
            Stroke::new(3.0, faded(Color32::WHITE, near)),
            StrokeKind::Outside,
        );
        if free && clicked(ui, tile, Id::unique(("game", index))) {
            click = Some(if index == state.focus { Click::Play } else { Click::Game(index) });
        }
    }

    if draw_details(ui, &painter, state, free) {
        click = Some(Click::Play);
    }
    draw_hints(&painter, screen, state);

    if let Some(playing) = state.playing {
        painter.rect_filled(screen, 0.0, faded(BACKGROUND, 0.8));
        let word = state.language.pick("Opening", "Abriendo");
        let text = format!("{word} {}…", state.games[playing].title);
        painter.text(screen.center(), Align2::CENTER_CENTER, text, bold(26.0), TEXT);
        return None;
    }
    let click = match &state.dialog {
        Some(dialog) => draw_dialog(ui, &painter, screen, dialog, state.language),
        None => click,
    };
    if state.dragging {
        draw_drop(&painter, screen, state.language);
    } else if state.keeping > 0 {
        let word = state.language.pick("Looking at the files…", "Mirando los archivos…");
        painter.text(pos2(screen.right() - GUTTER, 52.0), Align2::RIGHT_CENTER, word, medium(16.0), SOFT);
    }
    click
}

/// Where the files that are dragged can be dropped: everywhere.
fn draw_drop(painter: &Painter, screen: Rect, language: Language) {
    painter.rect_filled(screen, 0.0, faded(BACKGROUND, 0.86));
    let stroke = Stroke::new(3.0, faded(Color32::WHITE, 0.5));
    painter.rect_stroke(screen.shrink(28.0), CornerRadius::same(28), stroke, StrokeKind::Inside);
    let middle = screen.center();
    let title = language.pick("Drop your ROMs here", "Suelta aquí tus ROMs");
    painter.text(middle - vec2(0.0, 16.0), Align2::CENTER_CENTER, title, bold(34.0), TEXT);
    let text = language
        .pick("They are copied. Your files stay where they are.", "Se copian. Tus archivos se quedan donde están.");
    painter.text(middle + vec2(0.0, 26.0), Align2::CENTER_CENTER, text, medium(18.0), SOFT);
}

/// Whether a place was clicked. The pointer is a hand over it.
fn clicked(ui: &Ui, place: Rect, id: Id) -> bool {
    ui.interact(place, id, Sense::click()).on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn draw_backdrop(painter: &Painter, context: &Context, screen: Rect, state: &State, art: &[Art]) {
    painter.rect_filled(screen, 0.0, BACKGROUND);
    for (index, art) in art.iter().enumerate() {
        let seen = context.animate_bool_with_time(Id::unique(("backdrop", index)), index == state.focus, 0.5);
        if seen > 0.0 {
            // A strip of the picture with the shape of the screen, and not all of it flattened.
            let part = (screen.height() / screen.width()).min(1.0);
            let strip = Rect::from_center_size(pos2(0.5, 0.45), vec2(0.9, 0.9 * part));
            let color = Color32::WHITE.gamma_multiply(0.42 * seen);
            painter.add(RectShape::filled(screen, 0.0, color).with_texture(art.backdrop.id(), strip));
        }
    }
    // Darker to the bottom and the left, where the text is.
    let mut mesh = egui::Mesh::default();
    for (corner, dark) in [
        (screen.left_top(), 0.45),
        (screen.right_top(), 0.0),
        (screen.right_bottom(), 0.75),
        (screen.left_bottom(), 0.95),
    ] {
        mesh.colored_vertex(corner, faded(BACKGROUND, dark));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// The chosen game. Returns whether its button was clicked.
fn draw_details(ui: &Ui, painter: &Painter, state: &State, free: bool) -> bool {
    let (game, status) = (&state.games[state.focus], &state.statuses[state.focus]);
    let language = state.language;
    let screen = ui.ctx().content_rect();
    let width = (screen.width() - 2.0 * GUTTER).min(720.0);
    painter.text(pos2(GUTTER, 398.0), Align2::LEFT_TOP, &game.title, bold(40.0), TEXT);
    let line = painter.text(
        pos2(GUTTER, 455.0),
        Align2::LEFT_TOP,
        format!("{}   ·   {}   ·   ", game.year, game.engine),
        medium(16.0),
        MUTED,
    );
    let (word, color) = match status {
        Status::Ready(_) => (language.pick("Ready", "Listo"), GOOD),
        Status::Wrong(_) => (language.pick("Another version", "Otra versión"), WARNING),
        Status::Missing => (language.pick("Its file is missing", "Falta su archivo"), WARNING),
    };
    painter.text(line.right_top(), Align2::LEFT_TOP, word, medium(16.0), color);

    let ready = matches!(status, Status::Ready(_));
    let needs = state.needs(state.focus);
    let (text, color) = if ready { (game.description.get(language), SOFT) } else { (needs.as_str(), TEXT) };
    let bottom = paragraph(painter, pos2(GUTTER, 487.0), width, 3, medium(18.0), color, text);

    let word = if ready { language.pick("Play", "Jugar") } else { language.pick("What it needs", "Qué necesita") };
    let place = Rect::from_min_size(pos2(GUTTER, bottom + 16.0), vec2(if ready { 150.0 } else { 190.0 }, 46.0));
    button(free.then_some(ui), painter, place, word, true, "play")
}

/// A button, that only can be clicked with `ui`. The chosen one is white.
fn button(ui: Option<&Ui>, painter: &Painter, place: Rect, word: &str, chosen: bool, id: &str) -> bool {
    let (fill, color) = if chosen { (TEXT, BACKGROUND) } else { (faded(Color32::WHITE, 0.09), TEXT) };
    painter.rect_filled(place, CornerRadius::same(23), fill);
    painter.text(place.center(), Align2::CENTER_CENTER, word, bold(17.0), color);
    ui.is_some_and(|ui| clicked(ui, place, Id::unique(id)))
}

fn draw_hints(painter: &Painter, screen: Rect, state: &State) {
    let language = state.language;
    let accept = language.pick("Choose", "Elegir");
    let back = match state.dialog {
        Some(_) => language.pick("Back", "Atrás"),
        None => language.pick("Quit", "Salir"),
    };
    let keys = if state.pad { ["B", "A"] } else { ["Esc", language.pick("Enter", "Intro")] };
    let mut right = screen.right() - GUTTER;
    let y = screen.bottom() - 40.0;
    for (key, word) in keys.into_iter().zip([back, accept]) {
        let text = painter.text(pos2(right, y), Align2::RIGHT_CENTER, word, medium(15.0), SOFT);
        let galley = painter.layout_no_wrap(key.into(), bold(13.0), TEXT);
        let size = vec2((galley.size().x + 16.0).max(26.0), 26.0);
        let cap = Rect::from_min_size(pos2(text.left() - 10.0 - size.x, y - 13.0), size);
        painter.rect_filled(cap, CornerRadius::same(13), faded(Color32::WHITE, 0.16));
        painter.galley(cap.center() - galley.size() / 2.0, galley, TEXT);
        right = cap.left() - 26.0;
    }
}

fn draw_dialog(ui: &Ui, painter: &Painter, screen: Rect, dialog: &Dialog, language: Language) -> Option<Click> {
    painter.rect_filled(screen, 0.0, faded(BACKGROUND, 0.72));
    let (title, text) = match dialog {
        Dialog::Quit(_) => (language.pick("Quit play.germade?", "¿Salir de play.germade?"), ""),
        Dialog::Notice { title, text } => (title.as_str(), text.as_str()),
    };
    let width = 560.0;
    let mut job = LayoutJob::simple(text.into(), medium(18.0), SOFT, width - 72.0);
    job.halign = Align::LEFT;
    let galley = painter.layout_job(job);
    let height = 36.0 + 32.0 + 16.0 + galley.size().y + 24.0 + 46.0 + 30.0;
    let panel = Rect::from_center_size(screen.center(), vec2(width, height));
    painter.rect(
        panel,
        CornerRadius::same(24),
        PANEL,
        Stroke::new(1.0, faded(Color32::WHITE, 0.16)),
        StrokeKind::Inside,
    );
    painter.text(panel.min + vec2(36.0, 36.0), Align2::LEFT_TOP, title, bold(24.0), TEXT);
    painter.galley(panel.min + vec2(36.0, 84.0), galley, SOFT);

    let place = |from_right: f32| {
        Rect::from_min_size(panel.max - vec2(36.0 + 150.0 + from_right * 164.0, 30.0 + 46.0), vec2(150.0, 46.0))
    };
    match dialog {
        Dialog::Quit(on_quit) => {
            let no = button(Some(ui), painter, place(1.0), language.pick("Stay", "Quedarse"), !on_quit, "no");
            let yes = button(Some(ui), painter, place(0.0), language.pick("Quit", "Salir"), *on_quit, "yes");
            (no || yes).then_some(Click::Answer(yes))
        }
        Dialog::Notice { .. } => {
            let seen = button(Some(ui), painter, place(0.0), language.pick("Got it", "Entendido"), true, "seen");
            seen.then_some(Click::Answer(false))
        }
    }
}
