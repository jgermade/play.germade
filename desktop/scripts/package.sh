#!/usr/bin/env bash
# The desktop launcher with its engines, for the system it is run on: dist/play-germade-VERSION-SYSTEM, a .tar.gz
# for Linux x86_64, or a .zip with an application for a Mac with Apple silicon.
# The engines are those of engines.json, checked by their sha-256; they are downloaded once, to .cache/.
# No game is in it.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) system=linux-x86_64 ;;
  Darwin-arm64) system=macos-arm64 ;;
  *) echo "there are no engines for $(uname -sm)" >&2; exit 2 ;;
esac
name=play-germade-$version-$system
out=dist/$name
flags=
program=$out resources=$out
if [[ $system == macos-arm64 ]]; then
  export MACOSX_DEPLOYMENT_TARGET=11.0
  # SDL asks which macOS it is on with a function of clang's own library, that Rust does not link.
  flags="-Clink-arg=$(clang -print-runtime-dir)/libclang_rt.osx.a"
  app=$out/play.germade.app
  program=$app/Contents/MacOS resources=$app/Contents/Resources
fi
sha256() { if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1; }

node ../scripts/export-desktop-catalog.mjs
git diff --quiet -- catalog.json || echo "catalog.json was old: it has been made again" >&2
# The paths of this machine stay out of the program.
RUSTFLAGS="$flags --remap-path-prefix=$PWD=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" cargo build --release --locked

rm -rf "${out:?}" "$out.tar.gz" "$out.zip"
mkdir -p "$program" "$resources/covers" "$resources/engines" "$resources/licenses" .cache
cp target/release/play-germade "$program/"
cp README.md "$out/"
cp assets/Inter-LICENSE.txt "$resources/licenses/"
node -p 'require("./catalog.json").map((game) => game.cover).join("\n")' | while read -r cover; do
  cp "../public/assets/covers/$cover" "$resources/covers/"
done

node -p 'Object.entries(require("./engines.json")).filter(([id]) => id[0] !== "$").map(([id, { repo, [process.argv[1]]: one }]) =>
  [id, repo, one.version, one.asset, one.sha256].join(" ")).join("\n")' "$system" |
while read -r id repo release asset wanted; do
  file=.cache/$id-$release-$asset
  [[ -f $file ]] || curl -fsSL --retry 3 -o "$file" "https://github.com/$repo/releases/download/v$release/$asset"
  [[ $(sha256 "$file") == "$wanted" ]] || { echo "$file is not the one of engines.json" >&2; exit 1; }
  mkdir "$resources/engines/$id"
  # Everything is in a folder: `rsdk-air/`, or `./`.
  tar -xzf "$file" -C "$resources/engines/$id" --strip-components=1
  [[ -x $resources/engines/$id/$id ]] || { echo "$asset has no $id" >&2; exit 1; }
done

if [[ $system == macos-arm64 ]]; then
  sed "s/VERSION/$version/" scripts/Info.plist > "$app/Contents/Info.plist"
  # Nobody vouches for it: it is only so that the Mac sees that it is whole.
  codesign --force --sign - "$app"
  codesign --verify "$app"
  ditto -c -k --keepParent "$out" "$out.zip"
  du -h "$out.zip"
else
  tar -C dist --owner=0 --group=0 -czf "$out.tar.gz" "$name"
  du -h "$out.tar.gz"
fi
