#!/usr/bin/env bash
# Opens the packaged application on a Mac without anybody in front (the workflow's), alone and with a game, and leaves
# in dist/smoke/ what is seen and what it says. The game's file is made up: its program opens and says so.
set -euo pipefail
cd "$(dirname "$0")/.."
app=$(ls -d dist/*/play.germade.app)/Contents/MacOS/play-germade
export XDG_DATA_HOME=$PWD/dist/smoke/data
rm -rf dist/smoke
mkdir -p "$XDG_DATA_HOME/play.germade/roms"
log=$XDG_DATA_HOME/play.germade/logs/launcher.log
says() { grep -q "$1" "$log" || { echo "the log does not say: $1" >&2; cat "$log" >&2; exit 1; }; }

"$app" & launcher=$!
sleep 8
screencapture -x dist/smoke/launcher.png || true
kill "$launcher"; wait "$launcher"
says 'OpenGL'; says 'the end'
cp "$log" dist/smoke/launcher.log

node scripts/made-up-set.mjs sf2.zip "$XDG_DATA_HOME/play.germade/roms/sf2.zip"
"$app" --play sf2 & launcher=$!
sleep 10
screencapture -x dist/smoke/game.png || true
pkill -x fightnow
sleep 4
screencapture -x dist/smoke/back.png || true
kill "$launcher"; wait "$launcher"
says 'process '; says 'it ended after'; says 'the end'

# What a game that is not installed needs.
"$app" --play sonic1 & launcher=$!
sleep 5
screencapture -x dist/smoke/install.png || true
kill "$launcher"; wait "$launcher"
says 'the end'
cat dist/smoke/launcher.log "$log"
