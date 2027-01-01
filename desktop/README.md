# play.germade for the desktop

A native launcher (Rust, SDL3, egui) for Linux and Macs with Apple silicon, worked by a pad: made for Steam's game mode (gamescope). It opens
each game's own program, waits for it and comes back. No browser. It is an early proof, with nine games:

| Game | Files | Program |
|---|---|---|
| Sonic the Hedgehog | *Mega Drive*: its ROM, revision 01. *RSDK*: the `Data.rsdk` of the 2013 version | [rsdk-air](https://github.com/jgermade/rsdk-air) |
| Sonic the Hedgehog 2 | *Mega Drive*: its ROM, revision 01. *RSDK*: the `Data.rsdk` of the 2013 version | rsdk-air |
| Sonic CD, Sonic Mania | The `Data.rsdk` of each one | rsdk-air |
| Sonic 3 A.I.R. | The ROM of *Sonic & Knuckles + Sonic 3* (4 MB) | [Its official one](https://github.com/Eukaryot/sonic3air), downloaded apart, with rsdk-air |
| Ghouls'n Ghosts | MAME's `ghouls.zip` | [gng](https://github.com/jgermade/gng) |
| Street Fighter II | *The World Warrior*: MAME's `sf2.zip` (World 910522). *Champion Edition*: `sf2ce.zip` | [fightnow](https://github.com/jgermade/fightnow) |
| Super Street Fighter II, Street Fighter Alpha 3 | `ssf2.zip`, `sfa3.zip`, and their keys if they are not inside | fightnow |

The ROM of *Sonic 1 Definitive* is optional, and gives its sprites to the two games of the Mega Drive.

**No game is included**: you bring your own files. Only the games that have them are in the launcher.

## To install games

*Install games*, the last tile (or X on the pad, or I), has all of them, and the files that each one needs. Drop them on the window, or use
*Choose a file*, that works with the pad. Here they can be uninstalled too: their files are deleted, and the saved games stay.

A file is known by what it has, whatever its name: a cartridge by its SHA-256, also alone in a `.zip`; an arcade set by the CRC-32 of the
files in its `.zip`; a `Data.rsdk` by the game that it has inside. It is copied to `~/.local/share/play.germade/roms/`, and what is there already is not
overwritten. The files can also be copied there by hand, with any name.

*Sonic 3 A.I.R.* is played with its official program, which is not in the package. *Install games* downloads it from its GitHub release when you ask for it
(some 20 MB), checks its SHA-256, and can uninstall it. Its soundtrack can be changed for the remastered one in the game's own options. It keeps its own copy of the
ROM next to its saved games, and that one stays when it is uninstalled.

A game with two versions keeps the last one that was chosen: Y on the pad, Tab, or a click.

## In Steam

1. Unpack it where it is going to stay, and open `play-germade` once from the desktop.
2. Install your games.
3. In Steam: *Add a Non-Steam Game*, *Browse*, and choose `play-germade`.

It needs glibc 2.39 or later and OpenGL 3.3. `play-germade --help` tells the options.

If something goes wrong, `~/.local/share/play.germade/logs/` says what happened: `launcher.log`, and a file for each game.

## On a Mac

1. Unpack the `.zip`. The application is not signed by a known developer, so macOS stops it. If you trust it, take the
   mark of the download away, with the path of the folder: `xattr -dr com.apple.quarantine play-germade-*-macos-arm64`
2. Open `play.germade` and install your games. The files go to `~/Library/Application Support/play.germade/roms/`.

It opens in a window; F11 is the whole screen. There, `logs/` is next to `roms/`, and fightnow's games and Sonic 3 A.I.R. share their settings
and saved games with those that you may have.

## Development

`catalog.json` is made from the web's catalog, for the games of `games.json`: `npm run desktop:catalog`, in the
folder above. `cargo test` runs the tests; SDL3 is compiled, and needs CMake and the headers of X11, Wayland, ALSA and
PipeWire or PulseAudio. `scripts/package.sh` leaves the package of the system it runs on in `dist/`, with the engines of `engines.json`.
