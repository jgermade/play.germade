// The desktop launcher's catalog (desktop/catalog.json), made from the web's: titles, texts, files and
// hashes are written once, in src/lib/catalog.js. desktop/games.json says which games, and how each is started.
//
// Usage: npm run desktop:catalog. tests/desktop-catalog.test.mjs fails when the exported file is old.

import { readFileSync, writeFileSync } from 'node:fs';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { GAMES } from '../src/lib/catalog.js';

const CHOSEN = new URL('../desktop/games.json', import.meta.url);
export const OUTPUT = new URL('../desktop/catalog.json', import.meta.url);

/** A version of a game: an engine of the catalog, its own `description` if the web's is not right here, and what `files` changes in its files (null: it does not take that one). */
function version(game, { id, label, engine, run, description: own, files: changes = {} }) {
  const other = (game.engines ?? []).find((one) => one.id === engine);
  if (!other && game.engine !== engine) throw new Error(`desktop/games.json: ${game.slug} has no engine "${engine}"`);
  const { description, install } = { ...game, ...other };
  const all = Object.values(install);
  const lost = Object.keys(changes).find((file) => !all.some((one) => one.file === file));
  if (lost) throw new Error(`desktop/games.json: ${game.slug} has no file "${lost}"`);
  const files = all.filter(({ file }) => changes[file] !== null).map(({ file, accept, sha256, label, optional = false }) => ({
    file, accept, ...(sha256 && { sha256 }), label, optional, ...changes[file],
  }));
  return { id, label, description: own ?? description, engine, files, run };
}

/** @param {{ slug: string, versions: object[] }} chosen */
export function desktopGame({ slug, versions }, games = GAMES) {
  const game = games.find((one) => one.slug === slug);
  if (!game) throw new Error(`desktop/games.json: there is no game "${slug}" in the catalog`);
  const { title, year, cover, accent } = game;
  return { slug, title, year, cover: basename(cover), accent, versions: versions.map((one) => version(game, one)) };
}

export function exported() {
  const { games } = JSON.parse(readFileSync(CHOSEN, 'utf8'));
  return `${JSON.stringify(games.map((one) => desktopGame(one)), null, 2)}\n`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) writeFileSync(OUTPUT, exported());
