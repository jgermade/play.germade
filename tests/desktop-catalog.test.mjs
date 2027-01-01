import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { OUTPUT, desktopGame, exported } from '../scripts/export-desktop-catalog.mjs';

test('the desktop catalog is the web’s (if not: npm run desktop:catalog)', () => {
  assert.equal(readFileSync(OUTPUT, 'utf8'), exported());
});

test('each desktop game has its cover, a required file and a pinned program', () => {
  const engines = JSON.parse(readFileSync(new URL('../desktop/engines.json', import.meta.url), 'utf8'));
  for (const game of JSON.parse(exported())) {
    assert.ok(existsSync(new URL(`../public/assets/covers/${game.cover}`, import.meta.url)), game.cover);
    assert.ok(game.files.some((file) => !file.optional), game.slug);
    for (const system of ['linux-x86_64', 'macos-arm64']) {
      assert.match(engines[game.run.program][system].sha256, /^[0-9a-f]{64}$/);
    }
  }
});

test('the files are those of the engine that was chosen', () => {
  const files = (engine) => desktopGame({ slug: 'sonic2', engine, run: {} }).files.map((one) => one.file);
  assert.deepEqual(files('rsdkv4'), ['Data.rsdk']);
  assert.deepEqual(files('hedge'), ['sonic2.bin', 'definitive.bin']);
});

test('each file can be known by what it has', () => {
  for (const { files } of JSON.parse(exported())) {
    for (const { file, sha256, crc32 } of files) {
      assert.ok(sha256 || crc32?.length, file);
      for (const one of crc32 ?? []) assert.match(one, /^[0-9a-f]{8}$/);
    }
  }
  assert.throws(() => desktopGame({ slug: 'sf2', engine: 'fightnow', run: {}, sets: { 'x.zip': [] } }), /no file "x.zip"/);
});

test('a game or an engine that is not in the catalog is an error', () => {
  assert.throws(() => desktopGame({ slug: 'nope', engine: 'hedge', run: {} }), /no game "nope"/);
  assert.throws(() => desktopGame({ slug: 'sonic2', engine: 'nope', run: {} }), /no engine "nope"/);
});
