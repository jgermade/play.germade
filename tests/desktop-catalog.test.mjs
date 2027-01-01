import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { OUTPUT, desktopGame, exported } from '../scripts/export-desktop-catalog.mjs';

test('the desktop catalog is the web’s (if not: npm run desktop:catalog)', () => {
  assert.equal(readFileSync(OUTPUT, 'utf8'), exported());
});

const games = JSON.parse(exported());
const versions = games.flatMap((game) => game.versions.map((one) => ({ slug: game.slug, ...one })));
const only = (slug, engine, files) => desktopGame({ slug, versions: [{ id: 'x', label: '', engine, run: {}, files }] }).versions[0];

test('each desktop game has its cover, and each version a required file and a pinned program', () => {
  const engines = JSON.parse(readFileSync(new URL('../desktop/engines.json', import.meta.url), 'utf8'));
  for (const { slug, cover, versions: its } of games) {
    assert.ok(existsSync(new URL(`../public/assets/covers/${cover}`, import.meta.url)), cover);
    assert.equal(new Set(its.map((one) => one.id)).size, its.length, slug);
    // With several, their names tell them apart.
    assert.ok(its.length === 1 || its.every((one) => one.label), slug);
  }
  for (const { slug, id, files, run } of versions) {
    assert.ok(files.some((file) => !file.optional), `${slug} ${id}`);
    for (const system of ['linux-x86_64', 'macos-arm64']) {
      assert.match(engines[run.program][system].sha256, /^[0-9a-f]{64}$/);
    }
    // rsdk-air looks for each file by a name of its own.
    if (run.program === 'rsdk-air') assert.deepEqual(Object.keys(run.files), files.map((one) => one.file));
  }
});

test('the files are those of the engine that was chosen', () => {
  const files = (engine) => only('sonic2', engine).files.map((one) => one.file);
  assert.deepEqual(files('rsdkv4'), ['Data.rsdk']);
  assert.deepEqual(files('hedge'), ['sonic2.bin', 'definitive.bin']);
});

test('a file can be changed, or taken away', () => {
  const { files } = only('sf2', 'fightnow', { 'sf2.zip': null, 'sf2ce.zip': { optional: false } });
  assert.deepEqual(files.map(({ file, optional }) => [file, optional]), [['sf2ce.zip', false]]);
  assert.throws(() => only('sf2', 'fightnow', { 'x.zip': null }), /no file "x.zip"/);
});

test('each file can be known by what it has', () => {
  for (const { files } of versions) {
    for (const { file, sha256, sets, keys, pack } of files) {
      assert.equal([sha256, sets, keys, pack].filter(Boolean).length, 1, file);
      for (const one of [...(sets ?? []).flat(), ...(keys ?? [])]) assert.match(one, /^[0-9a-f]{8}$/);
    }
  }
  // What every set of the same file has is enough to tell the games apart.
  const sets = versions.flatMap((one) => one.files).flatMap((one) => one.sets ?? []);
  assert.ok(sets.every((one) => new Set(one).size === one.length));
});

test('a game or an engine that is not in the catalog is an error', () => {
  assert.throws(() => only('nope', 'hedge'), /no game "nope"/);
  assert.throws(() => only('sonic2', 'nope'), /no engine "nope"/);
});
