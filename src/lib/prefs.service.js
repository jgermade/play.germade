// What the player has chosen, in OPFS `launcher/library-prefs.json`: the core per system and per
// ROM (rom-library.service.js) and the engine per catalog game (library.service.js). One reader and
// writer for both, so that neither writes over the other's.

import { readFile, writeFile } from './storage.js';

const PREFS_DIR = 'launcher';
const PREFS_FILE = 'library-prefs.json';
let prefsCache = null;

/** `{ systems, games, engines }`. `fresh` reads the file again: another page may have written it. */
export async function readPrefs({ fresh = false } = {}) {
  if (prefsCache && !fresh) return prefsCache;
  const file = await readFile(PREFS_DIR, PREFS_FILE);
  try {
    prefsCache = file ? JSON.parse(await file.text()) : {};
  } catch {
    prefsCache = {};
  }
  prefsCache.systems ??= {};
  prefsCache.games ??= {};
  prefsCache.engines ??= {};
  return prefsCache;
}

export async function writePrefs(prefs) {
  prefsCache = prefs;
  await writeFile(PREFS_DIR, PREFS_FILE, new Blob([JSON.stringify(prefs, null, 2)], { type: 'application/json' }));
}
