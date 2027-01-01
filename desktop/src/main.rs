//! play.germade for the desktop: shows the games, starts the program of the one that is chosen, and comes back.

mod catalog;
mod drop;
mod files;
mod input;
mod journal;
mod run;
mod state;
mod ui;

use catalog::Language;
use drop::Keeper;
use files::Folders;
use glow::HasContext;
use input::{Action, Held};
use journal::Journal;
use run::{Ending, Running};
use sdl3::{
    GamepadSubsystem, Sdl,
    event::{Event, WindowEvent},
    gamepad::Gamepad,
    keyboard::Scancode,
    mouse::{Cursor, MouseButton, SystemCursor},
    video::{GLProfile, SwapInterval, Window},
};
use state::{Request, State};
use std::{
    env,
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant},
};
use ui::{Art, Click};

type Failure = Box<dyn std::error::Error>;

const HELP: &str = "play-germade [options]

  --windowed      a window, and not the whole screen: the usual on a Mac
  --fullscreen    the whole screen: the usual everywhere else
  --play GAME     open this game at once: sonic2, sf2
  --lang en|es    the language, if it is not to be the system's
  --keep-window   do not hide the launcher while a game is played
  --version

The games' files can be dropped on the window. They go in ~/.local/share/play.germade/roms/, or on a Mac in
~/Library/Application Support/play.germade/roms/";

/// The window goes when the game's is there, or after this.
const HIDE_AFTER: Duration = Duration::from_secs(3);
/// After a game, what is still held from it does nothing.
const DEAF: Duration = Duration::from_millis(400);

struct Options {
    windowed: bool,
    keep_window: bool,
    language: Language,
    /// The game to open at once.
    play: Option<String>,
}

fn options() -> Result<Option<Options>, String> {
    let mut options = Options {
        windowed: cfg!(target_os = "macos"),
        keep_window: false,
        language: Language::of_system(),
        play: None,
    };
    let mut given = env::args().skip(1);
    while let Some(one) = given.next() {
        match one.as_str() {
            "--windowed" => options.windowed = true,
            "--fullscreen" => options.windowed = false,
            "--play" => match given.next() {
                Some(game) => options.play = Some(game),
                None => return Err("--play needs a game".into()),
            },
            "--keep-window" => options.keep_window = true,
            "--lang" => match given.next().as_deref() {
                Some("en") => options.language = Language::English,
                Some("es") => options.language = Language::Spanish,
                _ => return Err("--lang needs en or es".into()),
            },
            "--version" => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--help" | "-h" => {
                println!("{HELP}");
                return Ok(None);
            }
            _ => return Err(format!("unknown option: {one}\n\n{HELP}")),
        }
    }
    Ok(Some(options))
}

fn main() -> ExitCode {
    let options = match options() {
        Ok(Some(options)) => options,
        Ok(None) => return ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    match play(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            let _ = sdl3::messagebox::show_simple_message_box(
                sdl3::messagebox::MessageBoxFlag::ERROR,
                "play.germade",
                &error.to_string(),
                None,
            );
            ExitCode::FAILURE
        }
    }
}

/// The pads. They are let go while a game is played, so that it has them for itself.
#[derive(Default)]
struct Pads {
    system: Option<GamepadSubsystem>,
    open: Vec<Gamepad>,
}

impl Pads {
    /// SDL tells of each one that is there with an event.
    fn take(&mut self, sdl: &Sdl, journal: &mut Journal) {
        match sdl.gamepad() {
            Ok(system) => self.system = Some(system),
            Err(error) => journal.write(format_args!("no gamepads: {error}")),
        }
    }

    fn let_go(&mut self) {
        self.open.clear();
        self.system = None;
    }
}

fn play(options: &Options) -> Result<(), Failure> {
    let folders = Folders::of_system()?;
    let mut journal = Journal::new(&folders.logs().join("launcher.log"));
    journal.write(format_args!("play.germade {}", env!("CARGO_PKG_VERSION")));
    for name in [
        "XDG_SESSION_TYPE",
        "XDG_CURRENT_DESKTOP",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "GAMESCOPE_WAYLAND_DISPLAY",
        "SteamAppId",
        "SteamGameId",
        "LANG",
    ] {
        if let Ok(value) = env::var(name) {
            journal.write(format_args!("{name}={value}"));
        }
    }
    let base = env::current_exe()?.parent().map(PathBuf::from).ok_or("the program has no folder")?;
    // Inside of an application of macOS, all but the program is in another folder.
    let base = if base.ends_with("Contents/MacOS") { base.with_file_name("Resources") } else { base };

    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let attributes = video.gl_attr();
    attributes.set_context_profile(GLProfile::Core);
    attributes.set_context_version(3, 3);
    // Of the size of the screen from the start: it shows for a moment before it is a full screen one.
    let screen =
        video.get_primary_display().and_then(|display| display.get_bounds()).ok().filter(|_| !options.windowed);
    let (width, height) = screen.map_or((1280, 720), |screen| (screen.width(), screen.height()));
    let mut builder = video.window("play.germade", width, height);
    builder.opengl().resizable().high_pixel_density().position_centered();
    if !options.windowed {
        builder.fullscreen();
    }
    let mut window = builder.build()?;
    let context = window.gl_create_context()?;
    window.gl_make_current(&context)?;
    // SAFETY: the context was made current just before, in this thread, and lives until the end.
    let gl = Arc::new(unsafe {
        glow::Context::from_loader_function(|name| {
            video.gl_get_proc_address(name).map_or(std::ptr::null(), |function| function as *const _)
        })
    });
    let synced = video.gl_set_swap_interval(SwapInterval::VSync).is_ok();
    // SAFETY: as before.
    let (renderer, version) =
        unsafe { (gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION)) };
    journal.write(format_args!("video {}, {renderer}, OpenGL {version}, vsync {synced}", video.current_video_driver()));
    if let Ok(mode) = video.get_primary_display().and_then(|display| display.get_mode()) {
        journal.write(format_args!("display {}x{} at {:.2} Hz", mode.w, mode.h, mode.refresh_rate));
    }

    let egui = egui::Context::default();
    egui.set_fonts(ui::fonts());
    let mut painter = egui_glow::Painter::new(gl, "", None, true)?;
    let mut state = State::new(catalog::games(), folders.roms(), options.language);
    let mut at_once = false;
    if let Some(slug) = &options.play {
        let game = state.games.iter().position(|game| game.slug == *slug);
        state.focus = game.ok_or_else(|| format!("there is no game \"{slug}\""))?;
        at_once = true;
    }
    let mut art = Vec::new();
    for game in &state.games {
        let (one, problem) = Art::load(&egui, &base.join("covers").join(&game.cover), game.accent());
        art.push(one);
        if let Some(problem) = problem {
            journal.write(problem);
        }
    }

    let keeper = Keeper::new(folders.roms());
    let mut dropping = Vec::new();
    // Without them the pointer is always the same.
    let cursors = Cursor::from_system(SystemCursor::Arrow).and_then(|arrow| {
        let hand = Cursor::from_system(SystemCursor::Hand)?;
        Ok([arrow, hand])
    });
    let mut is_hand = false;
    let mut pads = Pads::default();
    pads.take(&sdl, &mut journal);
    let mut events = sdl.event_pump()?;
    let mut held = Held::default();
    let mut running: Option<Running> = None;
    let mut deaf_until = Instant::now();
    let mut pointer = egui::Pos2::ZERO;
    let mut hidden = false;
    let mut quitting = false;
    let mut size = (0, 0);
    let start = Instant::now();
    // What there is to wait before drawing again, if nothing happens.
    let mut rest = Duration::ZERO;
    loop {
        let mut input = Vec::new();
        let mut actions = Vec::new();
        let first = if rest.is_zero() { events.poll_event() } else { events.wait_event_timeout(rest) };
        let now = Instant::now();
        let more: Vec<Event> = std::iter::from_fn(|| events.poll_event()).collect();
        let scale = ui::scale(window.size_in_pixels());
        // SDL's mouse is in the window's units, that are not always pixels.
        let density = window.size_in_pixels().0 as f32 / window.size().0.max(1) as f32;
        for event in first.into_iter().chain(more) {
            match event {
                Event::Quit { .. } => quitting = true,
                Event::Window { win_event, .. } => match win_event {
                    WindowEvent::CloseRequested => quitting = true,
                    WindowEvent::MouseLeave => input.push(egui::Event::PointerGone),
                    WindowEvent::FocusGained if running.is_none() => state.look(),
                    WindowEvent::FocusLost if running.is_some() && !hidden && !options.keep_window => {
                        hide(&mut window, &mut hidden, &mut journal);
                    }
                    _ => {}
                },
                Event::GamepadAdded { which, .. } => {
                    if let Some(system) = &pads.system {
                        match system.open(which) {
                            Ok(pad) => {
                                let name = pad.name().unwrap_or_default();
                                let (vendor, product) = (pad.vendor_id(), pad.product_id());
                                journal.write(format_args!(
                                    "pad: {name} {:04x}:{:04x}",
                                    vendor.unwrap_or(0),
                                    product.unwrap_or(0)
                                ));
                                state.pad = true;
                                pads.open.push(pad);
                            }
                            Err(error) => journal.write(format_args!("a pad could not be opened: {error}")),
                        }
                    }
                }
                Event::GamepadRemoved { .. } => {
                    pads.open.retain(Gamepad::connected);
                    held.release();
                    state.pad = !pads.open.is_empty();
                }
                event @ (Event::GamepadButtonDown { .. }
                | Event::GamepadButtonUp { .. }
                | Event::GamepadAxisMotion { .. }) => {
                    let action = held.pad(&event, now);
                    state.pad |= action.is_some();
                    actions.extend(action);
                }
                Event::KeyDown { scancode: Some(key), repeat, .. } => {
                    state.pad = false;
                    // The keyboard repeats by itself.
                    match key {
                        Scancode::Left => actions.push(Action::Left),
                        Scancode::Right => actions.push(Action::Right),
                        Scancode::Return | Scancode::KpEnter | Scancode::Space if !repeat => {
                            actions.push(Action::Accept);
                        }
                        Scancode::Escape if !repeat => actions.push(Action::Back),
                        Scancode::F11 if !repeat => {
                            let whole = window.fullscreen_state() == sdl3::video::FullscreenType::Off;
                            window.set_fullscreen(whole)?;
                        }
                        _ => {}
                    }
                }
                Event::DropBegin { .. } => state.dragging = running.is_none(),
                Event::DropFile { filename, .. } if running.is_none() => dropping.push(PathBuf::from(filename)),
                // Also when they go away without being dropped.
                Event::DropComplete { .. } => {
                    state.dragging = false;
                    let paths = std::mem::take(&mut dropping);
                    if !paths.is_empty() {
                        window.raise();
                        journal.write(format_args!("dropped: {paths:?}"));
                        state.keeping += usize::from(keeper.give(paths));
                    }
                }
                Event::MouseMotion { x, y, .. } => {
                    pointer = egui::pos2(x, y) * density / scale;
                    input.push(egui::Event::PointerMoved(pointer));
                }
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, .. } => input.push(click(pointer, true)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => input.push(click(pointer, false)),
                _ => {}
            }
        }
        actions.extend(held.repeat(now));
        if let Some(dropped) = keeper.done() {
            journal.write(format_args!("{dropped:?}"));
            state.kept(&dropped);
        }

        // The game that is played.
        let mut came_back = false;
        if let Some(game) = &mut running {
            if quitting {
                game.stop();
            }
            let ending = game.ending()?;
            if let Some(ending) = ending {
                journal.write(format_args!("it ended after {:.1} s: {ending:?}", game.since.elapsed().as_secs_f32()));
                let index = state.playing.take().unwrap_or(state.focus);
                if let Ending::Badly { why, log } = &ending {
                    state.failed(index, why, log);
                }
                running = None;
                came_back = true;
            } else if !hidden && !options.keep_window && game.since.elapsed() > HIDE_AFTER {
                hide(&mut window, &mut hidden, &mut journal);
            }
        }
        if quitting && running.is_none() {
            journal.write("the end");
            painter.destroy();
            return Ok(());
        }
        if came_back {
            if hidden {
                window.show();
                hidden = false;
            }
            window.raise();
            state.look();
            pads.take(&sdl, &mut journal);
            held.release();
            deaf_until = Instant::now() + DEAF;
        }
        if hidden {
            rest = Duration::from_millis(50);
            continue;
        }

        if now < deaf_until || running.is_some() {
            actions.clear();
            input.clear();
        }
        if std::mem::take(&mut at_once) {
            actions.push(Action::Accept);
        }
        let mut requests: Vec<Request> = actions.into_iter().filter_map(|action| state.act(action)).collect();

        // The picture.
        let pixels = window.size_in_pixels();
        if pixels != size {
            size = pixels;
            journal.write(format_args!("window {}x{}, scale {:.2}", size.0, size.1, ui::scale(size)));
        }
        let scale = ui::scale(size);
        egui.set_pixels_per_point(scale);
        let area = egui::vec2(size.0 as f32, size.1 as f32) / scale;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, area)),
            time: Some(start.elapsed().as_secs_f64()),
            max_texture_side: Some(painter.max_texture_side()),
            events: input,
            ..Default::default()
        };
        let mut clicked = None;
        let mut output = egui.run_ui(raw, |ui| clicked = ui::draw(ui, &state, &art).or(clicked));
        if let Ok([arrow, hand]) = &cursors {
            let over = output.platform_output.cursor_icon == egui::CursorIcon::PointingHand;
            if over != is_hand {
                if over {
                    hand.set()
                } else {
                    arrow.set()
                }
                is_hand = over;
            }
        }
        let shapes = egui.tessellate(output.shapes, output.pixels_per_point);
        painter.clear([size.0, size.1], [0.0, 0.0, 0.0, 1.0]);
        painter.paint_and_update_textures([size.0, size.1], scale, &shapes, &mut output.textures_delta);
        window.gl_swap_window();
        rest = output.viewport_output.values().map(|one| one.repaint_delay).min().unwrap_or_default();
        rest = rest.min(Duration::from_millis(if held.is_held() || running.is_some() || state.keeping > 0 {
            16
        } else {
            250
        }));

        match clicked {
            Some(Click::Game(index)) => state.focus = index,
            Some(Click::Play) => requests.extend(state.act(Action::Accept)),
            Some(Click::Answer(right)) => {
                state.act(if right { Action::Right } else { Action::Left });
                requests.extend(state.act(Action::Accept));
            }
            None => {}
        }
        if clicked.is_some() || !requests.is_empty() {
            rest = Duration::ZERO;
        }

        match requests.into_iter().next() {
            Some(Request::Quit) => quitting = true,
            Some(Request::Play { game, rom }) => {
                // In the units of the windows, as the games' programs ask for it.
                let whole = (!options.windowed).then(|| window.size());
                let one = &state.games[game];
                let log = folders.logs().join(format!("{}.log", one.slug));
                let programs = base.join("engines");
                let started = run::command(one, &rom, &folders, &programs, whole).and_then(|command| {
                    journal.write(format_args!("{}: {command:?}", one.slug));
                    pads.let_go();
                    held.release();
                    Running::start(command, log.clone())
                });
                match started {
                    Ok(one) => {
                        journal.write(format_args!("process {}", one.id()));
                        state.playing = Some(game);
                        running = Some(one);
                    }
                    Err(error) => {
                        journal.write(format_args!("it was not started: {error}"));
                        pads.take(&sdl, &mut journal);
                        state.failed(game, &error.to_string(), &folders.logs().join("launcher.log"));
                    }
                }
            }
            None => {}
        }
    }
}

fn hide(window: &mut Window, hidden: &mut bool, journal: &mut Journal) {
    journal.write("the launcher hides");
    window.hide();
    *hidden = true;
}

fn click(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}
