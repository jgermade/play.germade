#!/usr/bin/env bash
# The desktop launcher with its engines, for Linux x86_64: dist/play-germade-VERSION-linux-x86_64.tar.gz.
# The engines are those of engines.json, checked by their sha-256; they are downloaded once, to .cache/.
# No game is in it.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=play-germade-$version-linux-x86_64
out=dist/$name

node ../scripts/export-desktop-catalog.mjs
git diff --quiet -- catalog.json || echo "catalog.json was old: it has been made again" >&2
# The paths of this machine stay out of the program.
RUSTFLAGS="--remap-path-prefix=$PWD=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo" cargo build --release --locked

rm -rf "${out:?}" "$out.tar.gz"
mkdir -p "$out/covers" "$out/engines" "$out/licenses" .cache
cp target/release/play-germade README.md "$out/"
cp assets/Inter-LICENSE.txt "$out/licenses/"
node -p 'require("./catalog.json").map((game) => game.cover).join("\n")' | while read -r cover; do
  cp "../public/assets/covers/$cover" "$out/covers/"
done

node -p 'Object.entries(require("./engines.json")).filter(([id]) => id[0] !== "$")
  .map(([id, one]) => [id, one.repo, one.version, one.asset, one.sha256].join(" ")).join("\n")' |
while read -r id repo release asset sha256; do
  file=.cache/$id-$release-$asset
  [[ -f $file ]] || curl -fsSL --retry 3 -o "$file" "https://github.com/$repo/releases/download/v$release/$asset"
  echo "$sha256  $file" | sha256sum --check --quiet
  mkdir "$out/engines/$id"
  # Everything is in a folder: `rsdk-air/`, or `./`.
  tar -xzf "$file" -C "$out/engines/$id" --strip-components=1
  [[ -x $out/engines/$id/$id ]] || { echo "$asset has no $id" >&2; exit 1; }
done

tar -C dist --owner=0 --group=0 -czf "$out.tar.gz" "$name"
du -h "$out.tar.gz"
