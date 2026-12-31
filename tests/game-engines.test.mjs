import { test } from 'node:test';
import assert from 'node:assert/strict';
import { enginesOf, withEngine } from '../src/helpers/game-engines.js';
import { gameBySlug } from '../src/lib/catalog.js';

const game = {
  slug: 'one', engine: 'a', description: 'A', install: { data: { file: 'a' } },
  engines: [{ id: 'a', label: 'Engine A' }, { id: 'b', label: 'Engine B', description: 'B', touch: 'pad', install: { rom: { file: 'b' } } }],
};

test('another engine changes what it says, and nothing else', () => {
  const b = withEngine(game, 'b');
  assert.deepEqual([b.slug, b.engine, b.engineLabel, b.description, b.touch], ['one', 'b', 'Engine B', 'B', 'pad']);
  assert.deepEqual(b.install, { rom: { file: 'b' } });
  assert.equal(game.engine, 'a');
});

test('without a choice, or with one that is not there, the default engine', () => {
  for (const id of [undefined, null, 'c']) {
    const played = withEngine(game, id);
    assert.deepEqual([played.engine, played.description, played.touch], ['a', 'A', undefined]);
  }
});

test('a game with one engine has nothing to choose', () => {
  const single = { slug: 'two', engine: 'a' };
  assert.deepEqual(enginesOf(single), []);
  assert.equal(withEngine(single, 'b'), single);
  assert.deepEqual(enginesOf(null), []);
});

test('Sonic 1 and 2 start on RSDKv4, with nativemd-hedge to choose', () => {
  for (const slug of ['sonic1', 'sonic2']) {
    const sonic = gameBySlug(slug);
    assert.equal(sonic.engine, 'rsdkv4');
    assert.deepEqual(enginesOf(sonic).map(({ id }) => id), ['rsdkv4', 'hedge']);
    assert.deepEqual(Object.keys(withEngine(sonic, 'rsdkv4').install), ['data']);
    assert.deepEqual(Object.keys(withEngine(sonic, 'hedge').install), ['rom', 'definitive']);
  }
});
