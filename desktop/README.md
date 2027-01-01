# play.germade for the desktop

A native launcher (Rust, SDL3, egui) for Linux and Macs with Apple silicon, worked by a pad: made for Steam's game mode (gamescope). It opens
each game's own program, waits for it and comes back. No browser. It is an early proof, with two games:

| Game | File, in `~/.local/share/play.germade/roms/` | Program |
|---|---|---|
| Sonic the Hedgehog 2 | The Mega Drive ROM, revision 01. Any name, ending in `.bin`, `.md` or `.gen` | [rsdk-air](https://github.com/jgermade/rsdk-air) |
| Street Fighter II | `sf2.zip` (MAME's World 910522 set) | [fightnow](https://github.com/jgermade/fightnow) |

**No game is included**: you bring your own files. The folder is made the first time that it is opened.

A file that is dropped on the window is known by what it has, whatever its name: a cartridge by its SHA-256, also alone in a `.zip`, and
an arcade set by the CRC-32 of the files in its `.zip`. It is copied with the right name; nothing is moved or overwritten, and what is not
known is not kept.

## In Steam

1. Unpack it where it is going to stay, and open `play-germade` once from the desktop.
2. Drop your files on its window, or copy them to `~/.local/share/play.germade/roms/`.
3. In Steam: *Add a Non-Steam Game*, *Browse*, and choose `play-germade`.

It needs glibc 2.39 or later and OpenGL 3.3. `play-germade --help` tells the options.

If something goes wrong, `~/.local/share/play.germade/logs/` says what happened: `launcher.log`, and a file for each game.

## On a Mac

1. Unpack the `.zip`. The application is not signed by a known developer, so macOS stops it. If you trust it, take the
   mark of the download away, with the path of the folder: `xattr -dr com.apple.quarantine play-germade-*-macos-arm64`
2. Open `play.germade` and drop your files on its window, or copy them to `~/Library/Application Support/play.germade/roms/`.

It opens in a window; F11 is the whole screen. There, `logs/` is next to `roms/`, and *Street Fighter II* shares its settings with
the fightnow that you may have.

## Development

`catalog.json` is made from the web's catalog, for the games of `games.json`: `npm run desktop:catalog`, in the
folder above. `cargo test` runs the tests; SDL3 is compiled, and needs CMake and the headers of X11, Wayland, ALSA and
PipeWire or PulseAudio. `scripts/package.sh` leaves the package of the system it runs on in `dist/`, with the engines of `engines.json`.
