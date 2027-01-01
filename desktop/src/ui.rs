//! Draws the launcher, with the look of the web's: the art of the chosen game behind, its cover lifted and lit.
//! Everything is measured in points of a screen 720 high, whatever it has.

use crate::{
    browse::Browser,
    catalog::Language,
    input::Action,
    library::Status,
    package::Progress,
    state::{Button, Dialog, Installed, Screen, State, short},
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
    /// A tile of home that was not the chosen one. That one is played.
    Tile(usize),
    /// A version of the game that is chosen at home.
    Version(usize),
    /// A game of the view to install, and one of the buttons of the chosen one.
    Listed(usize),
    Press(usize),
    /// Something of the list of files.
    Entry(usize),
    /// The button of a dialog: `true`, the one of the right.
    Answer(bool),
    /// The same as with the keyboard.
    Act(Action),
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
    let shown = match &state.screen {
        Screen::Home => state.chosen(),
        _ => Some(state.listed),
    };
    draw_backdrop(&painter, &context, screen, shown, art);

    // Under a dialog, or while a game opens, nothing of this can be clicked.
    let free = state.dialog.is_none() && state.playing.is_none();
    let free = free.then_some(&*ui);
    let view = View { free, painter: &painter, screen, state, language: state.language };
    let title = match &state.screen {
        Screen::Home => "play.germade",
        Screen::Install => view.pick("Install games", "Instalar juegos"),
        Screen::Browse(_) => view.pick("Choose a file", "Elegir archivo"),
    };
    painter.text(pos2(GUTTER, 52.0), Align2::LEFT_CENTER, title, bold(24.0), TEXT);
    let click = match &state.screen {
        Screen::Home => view.home(art),
        Screen::Install => view.install(art),
        Screen::Browse(browser) => view.browse(browser),
    };
    let click = view.hints().or(click);

    if let Some(playing) = state.playing {
        painter.rect_filled(screen, 0.0, faded(BACKGROUND, 0.8));
        let word = view.pick("Opening", "Abriendo");
        let text = format!("{word} {}…", state.games[playing].title);
        painter.text(screen.center(), Align2::CENTER_CENTER, text, bold(26.0), TEXT);
        return None;
    }
    let click = match &state.dialog {
        Some(dialog) => draw_dialog(ui, &painter, screen, dialog, state),
        None => click,
    };
    if state.dragging {
        draw_drop(&painter, screen, state.language);
    } else if state.keeping > 0 {
        let word = state.language.pick("Looking at the files…", "Mirando los archivos…");
        painter.text(pos2(screen.right() - GUTTER, 52.0), Align2::RIGHT_CENTER, word, medium(16.0), SOFT);
    } else if state.installing.is_some() && state.screen == Screen::Home {
        let (_, word) = state.about_package();
        let text = format!("Sonic 3 A.I.R.: {word}");
        painter.text(pos2(screen.right() - GUTTER, 52.0), Align2::RIGHT_CENTER, text, medium(16.0), SOFT);
    }
    click
}

/// What every part of the picture needs.
struct View<'a> {
    /// Only what has this can be clicked.
    free: Option<&'a Ui>,
    painter: &'a Painter,
    screen: Rect,
    state: &'a State,
    language: Language,
}

impl View<'_> {
    fn pick<'b>(&self, english: &'b str, spanish: &'b str) -> &'b str {
        self.language.pick(english, spanish)
    }

    fn clicked(&self, place: Rect, id: Id) -> bool {
        self.free.is_some_and(|ui| clicked(ui, place, id))
    }

    /// How far a list goes so that what is chosen is in the middle, if it does not fit.
    fn moved(&self, id: &str, middle: f32, room: f32, all: f32) -> f32 {
        let wanted = (middle - room / 2.0).clamp(0.0, (all - room).max(0.0));
        self.painter.ctx().animate_value_with_time(Id::unique(("moved", id)), wanted, 0.22)
    }

    fn home(&self, art: &[Art]) -> Option<Click> {
        let (state, painter) = (self.state, self.painter);
        let mut click = None;
        let step = TILE + GAP;
        let count = state.shown.len() + 1;
        let room = (self.screen.width() - 2.0 * GUTTER).max(TILE);
        let moved = self.moved("home", step * state.focus as f32 + TILE / 2.0, room, step * count as f32 - GAP);
        for index in 0..count {
            let game = state.shown.get(index).copied();
            let near = painter.ctx().animate_bool_with_time(Id::unique(("near", game)), index == state.focus, 0.16);
            let place = Rect::from_min_size(pos2(GUTTER + step * index as f32 - moved, TILES_TOP), Vec2::splat(TILE));
            let tile = place.expand(6.0 * near);
            let radius = CornerRadius::same(22);
            match game {
                Some(game) => {
                    let [r, g, b] = state.games[game].accent();
                    if near > 0.0 {
                        let color = faded(Color32::from_rgb(r, g, b), 0.75 * near);
                        let glow = egui::Shadow { offset: [0, 10], blur: 46, spread: 6, color };
                        painter.add(glow.as_shape(tile, radius));
                    }
                    let light = Color32::WHITE.lerp_to_gamma(Color32::from_gray(120), 1.0 - near);
                    painter.add(RectShape::filled(tile, radius, light).with_texture(art[game].cover.id(), EVERYTHING));
                }
                None => {
                    let light = 0.05 + 0.05 * near;
                    let stroke = Stroke::new(2.0, faded(Color32::WHITE, 0.2));
                    painter.rect(tile, radius, faded(Color32::WHITE, light), stroke, StrokeKind::Inside);
                    let (middle, color) = (tile.center(), SOFT.lerp_to_gamma(TEXT, near));
                    for arm in [vec2(24.0, 0.0), vec2(0.0, 24.0)] {
                        painter.line_segment([middle - arm, middle + arm], Stroke::new(4.0, color));
                    }
                }
            }
            painter.rect_stroke(
                tile.expand(5.0 * near),
                CornerRadius::same(27),
                Stroke::new(3.0, faded(Color32::WHITE, near)),
                StrokeKind::Outside,
            );
            if self.clicked(tile, Id::unique(("tile", index))) {
                click = Some(if index == state.focus { Click::Act(Action::Accept) } else { Click::Tile(index) });
            }
        }
        self.details().or(click)
    }

    /// The tile that is chosen at home.
    fn details(&self) -> Option<Click> {
        let (state, painter) = (self.state, self.painter);
        let width = (self.screen.width() - 2.0 * GUTTER).min(720.0);
        let mut click = None;
        let (title, text, word) = match state.chosen() {
            Some(game) => {
                let (one, there, chosen) = (&state.games[game], state.installed(game), state.version(game));
                let year = one.year.to_string();
                let line = painter.text(pos2(GUTTER, 455.0), Align2::LEFT_TOP, year, medium(16.0), MUTED);
                let mut left = line.right() + 16.0;
                if let [only] = there[..] {
                    let label = &one.versions[only].label;
                    if !label.is_empty() {
                        let at = pos2(line.right(), 455.0);
                        painter.text(at, Align2::LEFT_TOP, format!("   ·   {label}"), medium(16.0), MUTED);
                    }
                }
                for version in there.iter().copied().filter(|_| there.len() > 1) {
                    let label = &one.versions[version].label;
                    let place = Rect::from_min_size(pos2(left, 451.0), vec2(self.width(label, 14.0) + 28.0, 28.0));
                    if self.button(place, label, version == chosen, 14.0, ("version", version)) {
                        click = Some(Click::Version(version));
                    }
                    left = place.right() + 8.0;
                }
                let about = one.versions[chosen].description.get(self.language);
                (one.title.as_str(), about, self.pick("Play", "Jugar"))
            }
            None => (
                self.pick("Install games", "Instalar juegos"),
                self.pick(
                    "All the games there are, and the files that each one needs. You bring them.",
                    "Todos los juegos que hay, y los archivos que necesita cada uno. Los aportas tú.",
                ),
                self.pick("Open", "Abrir"),
            ),
        };
        painter.text(pos2(GUTTER, 398.0), Align2::LEFT_TOP, title, bold(40.0), TEXT);
        let top = if state.chosen().is_some() { 490.0 } else { 458.0 };
        let bottom = paragraph(painter, pos2(GUTTER, top), width, 3, medium(18.0), SOFT, text);
        let place = Rect::from_min_size(pos2(GUTTER, bottom + 16.0), vec2(150.0, 46.0));
        if self.button(place, word, true, 17.0, "accept") {
            click = Some(Click::Act(Action::Accept));
        }
        click
    }

    fn install(&self, art: &[Art]) -> Option<Click> {
        const WIDTH: f32 = 330.0;
        const ROW: f32 = 64.0;
        let (state, mut click) = (self.state, None);
        let room = Rect::from_min_max(pos2(GUTTER, 92.0), pos2(GUTTER + WIDTH, self.screen.bottom() - 74.0));
        let moved =
            self.moved("install", ROW * (state.listed as f32 + 0.5), room.height(), ROW * state.games.len() as f32);
        let painter = self.painter.with_clip_rect(room);
        for (index, game) in state.games.iter().enumerate() {
            let top = room.top() + ROW * index as f32 - moved;
            let row = Rect::from_min_size(pos2(room.left(), top), vec2(WIDTH, ROW - 6.0));
            if index == state.listed {
                let stroke = Stroke::new(1.0, faded(Color32::WHITE, 0.3));
                painter.rect(row, CornerRadius::same(14), faded(Color32::WHITE, 0.12), stroke, StrokeKind::Inside);
            }
            let cover = Rect::from_min_size(row.min + vec2(8.0, 7.0), Vec2::splat(44.0));
            let (word, color, light) = match state.how_installed(index) {
                Installed::All => (self.pick("Installed", "Instalado"), GOOD, 255),
                Installed::Some => {
                    let there = state.installed(index);
                    (game.versions[there[0]].label.as_str(), GOOD, 255)
                }
                Installed::Wrong => (self.pick("Something is missing", "Le falta algo"), WARNING, 130),
                Installed::No => (self.pick("Not installed", "Sin instalar"), MUTED, 130),
            };
            let shape = RectShape::filled(cover, CornerRadius::same(9), Color32::from_gray(light));
            painter.add(shape.with_texture(art[index].cover.id(), EVERYTHING));
            let left = cover.right() + 12.0;
            painter.text(pos2(left, row.top() + 10.0), Align2::LEFT_TOP, &game.title, bold(16.0), TEXT);
            painter.text(pos2(left, row.top() + 32.0), Align2::LEFT_TOP, word, medium(13.0), color);
            let seen = row.intersect(room);
            if seen.is_positive() && self.clicked(seen, Id::unique(("listed", index))) {
                click = Some(Click::Listed(index));
            }
        }
        self.files(room.right() + 44.0).or(click)
    }

    /// The files of the game that is chosen in the view to install.
    fn files(&self, left: f32) -> Option<Click> {
        let (state, painter) = (self.state, self.painter);
        let game = &state.games[state.listed];
        let width = (self.screen.right() - GUTTER - left).min(640.0);
        painter.text(pos2(left, 92.0), Align2::LEFT_TOP, &game.title, bold(32.0), TEXT);
        let mut top = 144.0;
        if state.is_apart(state.listed) {
            let (is_there, word) = state.about_package();
            let middle = pos2(left + 6.0, top + 12.0);
            if is_there {
                painter.circle_filled(middle, 5.0, GOOD);
            } else {
                painter.circle_stroke(middle, 4.5, Stroke::new(1.5, MUTED));
            }
            let text = format!("{}: {word}", self.pick("Its official program", "Su programa oficial"));
            let color = if is_there || state.installing.is_some() { TEXT } else { SOFT };
            top = paragraph(painter, pos2(left + 24.0, top), width - 24.0, 2, medium(16.0), color, &text) + 5.0;
            if let (Some(progress), Some(package)) = (state.installing, &state.package) {
                let part = match progress {
                    Progress::Starting => 0.0,
                    Progress::Downloading(done) => (done as f32 / package.size.max(1) as f32).min(1.0),
                    Progress::Checking | Progress::Unpacking => 1.0,
                };
                let bar = Rect::from_min_size(pos2(left + 24.0, top + 3.0), vec2((width - 24.0).min(360.0), 6.0));
                painter.rect_filled(bar, CornerRadius::same(3), faded(Color32::WHITE, 0.14));
                let done = Rect::from_min_size(bar.min, vec2(bar.width() * part, bar.height()));
                painter.rect_filled(done, CornerRadius::same(3), GOOD);
                top += 18.0;
            }
        }
        for version in &game.versions {
            if !version.label.is_empty() {
                painter.text(pos2(left, top), Align2::LEFT_TOP, &version.label, bold(17.0), TEXT);
                top += 28.0;
            }
            for file in &version.files {
                let (color, word) = match state.library.status(&state.games, file) {
                    Status::Ready(_) => (Some(GOOD), self.pick("it is there", "está")),
                    Status::NoKey(_) => (Some(WARNING), self.pick("its key is missing", "falta su clave")),
                    Status::Wrong(_) => {
                        (Some(WARNING), self.pick("the one there is is not right", "el que hay no es el correcto"))
                    }
                    Status::Missing if file.optional => (None, self.pick("optional", "opcional")),
                    Status::Missing => (None, self.pick("missing", "falta")),
                };
                let middle = pos2(left + 6.0, top + 12.0);
                match color {
                    Some(color) => painter.circle_filled(middle, 5.0, color),
                    None => painter.circle_stroke(middle, 4.5, Stroke::new(1.5, MUTED)),
                };
                let text = format!("{}: {word}", file.label.get(self.language));
                let color = if color.is_some() { TEXT } else { SOFT };
                top = paragraph(painter, pos2(left + 24.0, top), width - 24.0, 2, medium(16.0), color, &text) + 5.0;
            }
            top += 14.0;
        }
        let folder = short(&state.library.folder);
        let text = match self.language {
            Language::English => {
                format!("Drop the files on this window, or choose them here. They are copied to {folder}.")
            }
            Language::Spanish => {
                format!("Suelta los archivos en esta ventana, o elígelos aquí. Se copian a {folder}.")
            }
        };
        top = paragraph(painter, pos2(left, top + 4.0), width, 3, medium(15.0), MUTED, &text) + 20.0;

        let (mut click, mut at) = (None, left);
        for (index, button) in state.buttons().into_iter().enumerate() {
            let word = match button {
                Button::Download => self.pick("Download the program", "Descargar el programa").to_owned(),
                Button::StopDownload => self.pick("Stop the download", "Parar la descarga").to_owned(),
                Button::Choose => self.pick("Choose a file", "Elegir archivo").to_owned(),
                Button::Uninstall(version) => {
                    let label = if game.versions.len() > 1 { &game.versions[version].label } else { "" };
                    format!("{} {label}", self.pick("Uninstall", "Desinstalar")).trim_end().to_owned()
                }
            };
            let wide = self.width(&word, 16.0) + 40.0;
            if at > left && at + wide > left + width {
                (at, top) = (left, top + 52.0);
            }
            let place = Rect::from_min_size(pos2(at, top), vec2(wide, 42.0));
            if self.button(place, &word, index == state.button, 16.0, ("press", index)) {
                click = Some(Click::Press(index));
            }
            at = place.right() + 10.0;
        }
        click
    }

    fn browse(&self, browser: &Browser) -> Option<Click> {
        const ROW: f32 = 44.0;
        let mut click = None;
        let right = self.screen.right() - GUTTER;
        let painter = self.painter;
        let title = &self.state.games[self.state.listed].title;
        painter.text(pos2(GUTTER, 84.0), Align2::LEFT_TOP, title, bold(17.0), TEXT);
        paragraph(painter, pos2(GUTTER, 106.0), right - GUTTER, 1, medium(15.0), MUTED, &short(&browser.folder));
        let room = Rect::from_min_max(pos2(GUTTER, 142.0), pos2(right, self.screen.bottom() - 74.0));
        let moved =
            self.moved("browse", ROW * (browser.focus as f32 + 0.5), room.height(), ROW * browser.entries.len() as f32);
        let painter = painter.with_clip_rect(room);
        for (index, entry) in browser.entries.iter().enumerate() {
            let top = room.top() + ROW * index as f32 - moved;
            let row = Rect::from_min_size(pos2(room.left(), top), vec2(room.width(), ROW - 4.0));
            let seen = row.intersect(room);
            if !seen.is_positive() {
                continue;
            }
            if index == browser.focus {
                painter.rect_filled(row, CornerRadius::same(12), faded(Color32::WHITE, 0.14));
            }
            let middle = row.center().y;
            let icon = Rect::from_min_size(pos2(row.left() + 14.0, middle - 7.0), vec2(20.0, 15.0));
            if entry.is_folder {
                let tab = Rect::from_min_size(icon.min - vec2(0.0, 3.0), vec2(9.0, 6.0));
                painter.rect_filled(tab, CornerRadius::same(2), MUTED);
                painter.rect_filled(icon, CornerRadius::same(3), MUTED);
            } else {
                let sheet = Rect::from_center_size(icon.center() - vec2(0.0, 1.0), vec2(14.0, 18.0));
                painter.rect_stroke(sheet, CornerRadius::same(3), Stroke::new(1.5, SOFT), StrokeKind::Inside);
            }
            let name = if entry.name == ".." { self.pick("Up", "Subir") } else { &entry.name };
            let color = if entry.is_folder { SOFT } else { TEXT };
            let at = pos2(row.left() + 48.0, middle - 11.6);
            paragraph(&painter, at, row.width() - 60.0, 1, medium(16.0), color, name);
            if self.clicked(seen, Id::unique(("entry", index))) {
                click = Some(Click::Entry(index));
            }
        }
        let only_up = browser.entries.iter().all(|entry| entry.name == "..");
        if only_up {
            let text = self.pick("There is nothing here that can be used", "Aquí no hay nada que sirva");
            painter.text(room.center(), Align2::CENTER_CENTER, text, medium(16.0), MUTED);
        }
        click
    }

    fn width(&self, word: &str, size: f32) -> f32 {
        self.painter.layout_no_wrap(word.into(), bold(size), TEXT).size().x
    }

    /// A button. The chosen one is white.
    fn button(
        &self,
        place: Rect,
        word: &str,
        chosen: bool,
        size: f32,
        id: impl std::hash::Hash + std::fmt::Debug,
    ) -> bool {
        draw_button(self.painter, place, word, chosen, size);
        self.clicked(place, Id::unique(("button", id)))
    }

    /// What each key does, from the right to the left. They can be clicked too.
    fn hints(&self) -> Option<Click> {
        let (state, pad) = (self.state, self.state.pad);
        let enter = self.pick("Enter", "Intro");
        let several = state.chosen().is_some_and(|game| state.installed(game).len() > 1);
        let back = |word| (Action::Back, if pad { "B" } else { "Esc" }, word);
        let accept = (Action::Accept, if pad { "A" } else { enter }, self.pick("Choose", "Elegir"));
        let mut hints = match (&state.dialog, &state.screen) {
            (Some(_), _) | (None, Screen::Install) => vec![back(self.pick("Back", "Atrás")), accept],
            (None, Screen::Browse(_)) => {
                vec![back(self.pick("Cancel", "Cancelar")), accept, (Action::Left, "←", self.pick("Up", "Subir"))]
            }
            (None, Screen::Home) => vec![
                back(self.pick("Quit", "Salir")),
                accept,
                (Action::Install, if pad { "X" } else { "I" }, self.pick("Install", "Instalar")),
            ],
        };
        if several && state.dialog.is_none() && state.screen == Screen::Home {
            hints.push((Action::Version, if pad { "Y" } else { "Tab" }, self.pick("Version", "Versión")));
        }
        let (painter, mut click) = (self.painter, None);
        let mut right = self.screen.right() - GUTTER;
        let y = self.screen.bottom() - 40.0;
        for (action, key, word) in hints {
            let text = painter.text(pos2(right, y), Align2::RIGHT_CENTER, word, medium(15.0), SOFT);
            let galley = painter.layout_no_wrap(key.into(), bold(13.0), TEXT);
            let size = vec2((galley.size().x + 16.0).max(26.0), 26.0);
            let cap = Rect::from_min_size(pos2(text.left() - 10.0 - size.x, y - 13.0), size);
            painter.rect_filled(cap, CornerRadius::same(13), faded(Color32::WHITE, 0.16));
            painter.galley(cap.center() - galley.size() / 2.0, galley, TEXT);
            if self.clicked(cap.union(text).expand(4.0), Id::unique(("hint", key))) {
                click = Some(Click::Act(action));
            }
            right = cap.left() - 26.0;
        }
        click
    }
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

fn draw_backdrop(painter: &Painter, context: &Context, screen: Rect, shown: Option<usize>, art: &[Art]) {
    painter.rect_filled(screen, 0.0, BACKGROUND);
    for (index, art) in art.iter().enumerate() {
        let seen = context.animate_bool_with_time(Id::unique(("backdrop", index)), Some(index) == shown, 0.5);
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

fn draw_button(painter: &Painter, place: Rect, word: &str, chosen: bool, size: f32) {
    let (fill, color) = if chosen { (TEXT, BACKGROUND) } else { (faded(Color32::WHITE, 0.09), TEXT) };
    painter.rect_filled(place, CornerRadius::same((place.height() / 2.0) as u8), fill);
    painter.text(place.center(), Align2::CENTER_CENTER, word, bold(size), color);
}

fn draw_dialog(ui: &Ui, painter: &Painter, screen: Rect, dialog: &Dialog, state: &State) -> Option<Click> {
    let language = state.language;
    painter.rect_filled(screen, 0.0, faded(BACKGROUND, 0.72));
    let (title, text) = match dialog {
        Dialog::Quit(_) => (language.pick("Quit play.germade?", "¿Salir de play.germade?").to_owned(), String::new()),
        Dialog::Uninstall { game, version, files, .. } => {
            let name = state.name(*game, *version);
            let title = match language {
                Language::English => format!("Uninstall {name}?"),
                Language::Spanish => format!("¿Desinstalar {name}?"),
            };
            (title, state.about_uninstall(files))
        }
        Dialog::Download { game, .. } => {
            let title = format!("{} {}", language.pick("Download", "Descargar"), state.games[*game].title);
            (title, state.about_download())
        }
        Dialog::Notice { title, text } => (title.clone(), text.clone()),
    };
    let width = 560.0;
    let mut job = LayoutJob::simple(text, medium(18.0), SOFT, width - 72.0);
    job.halign = Align::LEFT;
    let galley = painter.layout_job(job);
    let title = painter.layout_job(LayoutJob::simple(title, bold(24.0), TEXT, width - 72.0));
    let title_height = title.size().y.max(32.0);
    let height = 36.0 + title_height + 16.0 + galley.size().y + 24.0 + 46.0 + 30.0;
    let panel = Rect::from_center_size(screen.center(), vec2(width, height));
    painter.rect(
        panel,
        CornerRadius::same(24),
        PANEL,
        Stroke::new(1.0, faded(Color32::WHITE, 0.16)),
        StrokeKind::Inside,
    );
    painter.galley(panel.min + vec2(36.0, 36.0), title, TEXT);
    painter.galley(panel.min + vec2(36.0, 52.0 + title_height), galley, SOFT);

    let place = |from_right: f32| {
        Rect::from_min_size(panel.max - vec2(36.0 + 150.0 + from_right * 164.0, 30.0 + 46.0), vec2(150.0, 46.0))
    };
    let button = |place, word, chosen, id: &str| {
        draw_button(painter, place, word, chosen, 17.0);
        clicked(ui, place, Id::unique(id))
    };
    let (on_yes, no, yes) = match dialog {
        Dialog::Quit(on_yes) => (*on_yes, language.pick("Stay", "Quedarse"), language.pick("Quit", "Salir")),
        Dialog::Uninstall { yes, .. } => {
            (*yes, language.pick("Keep it", "Conservar"), language.pick("Uninstall", "Desinstalar"))
        }
        Dialog::Download { yes, .. } => {
            (*yes, language.pick("Not now", "Ahora no"), language.pick("Download", "Descargar"))
        }
        Dialog::Notice { .. } => {
            let seen = button(place(0.0), language.pick("Got it", "Entendido"), true, "seen");
            return seen.then_some(Click::Answer(false));
        }
    };
    let no = button(place(1.0), no, !on_yes, "no");
    let yes = button(place(0.0), yes, on_yes, "yes");
    (no || yes).then_some(Click::Answer(yes))
}
