// Which games are installed, and on which engine each one plays, as reactive state the views read.
//
// "Installed" means every file in the game's `install` list is already in OPFS
// under `<engine>/<slug>/` — the engine-owned folder. Nothing else marks it: no
// side files, no localStorage, so deleting the folder uninstalls the game.
// A game with several engines is installed on each one apart.

import { $reactive } from 'jq79';
import { enginesOf, withEngine } from '../helpers/game-engines.js';
import { GAMES } from './catalog.js';
import { t, tx } from './i18n.service.js';
import { readPrefs, writePrefs } from './prefs.service.js';
import { hasFile, removeFile, requestPersistence, storagePath, writeFile } from './storage.js';

export const library = $reactive({
  /** `<engine>/<slug>` → true when all install files are present */
  installed: {},
  /** slug → the engine chosen, for the games with several */
  engines: {},
  persistent: false,
});

/** The game as the chosen engine plays it. */
export const chosen = (game) => (game ? withEngine(game, library.engines[game.slug]) : game);

/** Whether an entry (as its engine plays it) has its files. */
export const isInstalled = (game) => !!library.installed[storagePath(game.engine, game.slug)];

/** Play `game` on `engineId` from now on. */
export async function chooseEngine(game, engineId) {
  if (!enginesOf(game).some((engine) => engine.id === engineId)) return;
  library.engines[game.slug] = engineId;
  const prefs = await readPrefs({ fresh: true });
  prefs.engines[game.slug] = engineId;
  await writePrefs(prefs);
}

const filesOf = (game) => Object.values(game.install ?? {});
/** What a game needs to be playable: its files, minus the optional ones. */
const requiredOf = (game) => filesOf(game).filter((f) => !f.optional);

export async function refresh(slug) {
  const { engines } = await readPrefs({ fresh: true });
  const games = slug ? GAMES.filter((g) => g.slug === slug) : GAMES;
  for (const game of games) {
    if (enginesOf(game).length) library.engines[game.slug] = withEngine(game, engines[game.slug]).engine;
    if (game.status !== 'ready' || !game.install) continue;
    const variants = enginesOf(game).length ? enginesOf(game).map(({ id }) => withEngine(game, id)) : [game];
    for (const variant of variants) {
      const path = storagePath(variant.engine, variant.slug);
      const present = await Promise.all(requiredOf(variant).map((f) => hasFile(path, f.file)));
      library.installed[path] = present.every(Boolean);
    }
  }
}

const sha256 = async (file) => {
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', await file.arrayBuffer()));
  return Array.from(digest, (byte) => byte.toString(16).padStart(2, '0')).join('');
};
/** More than any file with a `sha256`: a cartridge's ROM. Not read whole to say that it is another. */
const HASHED_MAX = 16 * 1024 * 1024;

/**
 * Stage the files the player picked. `files` maps the install key (the engine's
 * asset name) to a File. All are checked before any is written.
 */
export async function install(game, files) {
  const path = storagePath(game.engine, game.slug);
  const given = [];
  for (const [key, spec] of Object.entries(game.install ?? {})) {
    const file = files[key];
    if (!file && spec.optional) continue;
    const label = spec.label ? tx(spec.label) : spec.file;
    if (!file) throw new Error(t('install.missing', { file: label }));
    const ext = file.name.slice(file.name.lastIndexOf('.')).toLowerCase();
    if (spec.accept && !spec.accept.includes(ext)) {
      throw new Error(t('install.expected', { name: file.name, accept: spec.accept.join(', ') }));
    }
    if (spec.sha256 && (file.size > HASHED_MAX || (await sha256(file)) !== spec.sha256)) {
      throw new Error(t('install.wrongFile', { name: file.name, file: label }));
    }
    given.push([spec, file]);
  }
  for (const [spec, file] of given) await writeFile(path, spec.file, file);
  library.persistent = await requestPersistence();
  await refresh(game.slug);
}

/** Remove the installed data, keeping saves (they live next to it). */
export async function uninstall(game) {
  const path = storagePath(game.engine, game.slug);
  for (const spec of filesOf(game)) await removeFile(path, spec.file);
  await refresh(game.slug);
}
