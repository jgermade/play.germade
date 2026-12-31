# play.germade for the desktop

A native launcher (Rust, SDL3, egui) for Linux, worked by a pad: made for Steam's game mode (gamescope). It opens
each game's own program, waits for it and comes back. No browser. It is an early proof, with two games:

| Game | File, in `~/.local/share/play.germade/roms/` | Program |
|---|---|---|
| Sonic the Hedgehog 2 | The Mega Drive ROM, revision 01. Any name, ending in `.bin`, `.md` or `.gen` | [rsdk-air](https://github.com/jgermade/rsdk-air) |
| Street Fighter II | `sf2.zip` (MAME's World 910522 set) | [fightnow](https://github.com/jgermade/fightnow) |

**No game is included**: you bring your own files. The folder is made the first time that it is opened.

## In Steam

1. Unpack it where it is going to stay, and open `play-germade` once from the desktop.
2. Copy your files to `~/.local/share/play.germade/roms/`.
3. In Steam: *Add a Non-Steam Game*, *Browse*, and choose `play-germade`.

It needs glibc 2.39 or later and OpenGL 3.3. `play-germade --help` tells the options.

If something goes wrong, `~/.local/share/play.germade/logs/` says what happened: `launcher.log`, and a file for each game.

## Development

`catalog.json` is made from the web's catalog, for the games of `games.json`: `npm run desktop:catalog`, in the
folder above. `cargo test` runs the tests; SDL3 is compiled, and needs CMake and the headers of X11, Wayland, ALSA and
PipeWire or PulseAudio. `scripts/package.sh` leaves the package in `dist/`, with the engines of `engines.json`.
