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

/** @param {{ slug: string, engine: string, run: object, sets?: Record<string, string[]> }} chosen */
export function desktopGame({ slug, engine, run, sets = {} }, games = GAMES) {
  const game = games.find((one) => one.slug === slug);
  if (!game) throw new Error(`desktop/games.json: there is no game "${slug}" in the catalog`);
  const other = (game.engines ?? []).find((one) => one.id === engine);
  if (!other && game.engine !== engine) throw new Error(`desktop/games.json: ${slug} has no engine "${engine}"`);
  const { title, year, description, cover, accent, install } = { ...game, ...other };
  const files = Object.values(install).map(({ file, accept, sha256, label, optional = false }) => ({
    file, accept, ...(sha256 && { sha256 }), ...(sets[file] && { crc32: sets[file] }), label, optional,
  }));
  const lost = Object.keys(sets).find((file) => !files.some((one) => one.file === file));
  if (lost) throw new Error(`desktop/games.json: ${slug} has no file "${lost}"`);
  return { slug, title, year, description, cover: basename(cover), accent, engine, files, run };
}

export function exported() {
  const { games } = JSON.parse(readFileSync(CHOSEN, 'utf8'));
  return `${JSON.stringify(games.map((one) => desktopGame(one)), null, 2)}\n`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) writeFileSync(OUTPUT, exported());
