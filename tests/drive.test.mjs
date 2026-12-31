// The launcher's side of the Google Drive connection, with a fake token server.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createDrive } from '../src/lib/drive.service.js';

function setup({ connected = true, server = 'https://auth.example' } = {}) {
  const store = new Map(connected ? [['play.germade.drive', '1']] : []);
  const s = { store, calls: [], left: [], answer: () => Response.json({ token: `t${s.calls.length}`, expiresIn: 3600 }) };
  const storage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v), removeItem: (k) => store.delete(k) };
  const fetch = async (url, options) => { s.calls.push(url); assert.equal(options.credentials, 'include'); return s.answer(url); };
  Object.assign(s, createDrive({ server, fetch, storage, leave: (url) => s.left.push(url) }));
  return s;
}
const is = (code) => (error) => error.code === code;

test('without a server there is nothing, whatever was remembered', async () => {
  const s = setup({ server: '' });
  assert.deepEqual([s.drive.enabled, s.drive.connected, s.arrive('connected')], [false, false, false]);
  await s.check();
  assert.equal(s.calls.length, 0);
});

test('who never connected asks nothing', async () => {
  const s = setup({ connected: false });
  await s.check();
  await assert.rejects(s.token(), is('disconnected'));
  assert.equal(s.calls.length, 0);
});

test('off to Google and back', () => {
  const s = setup({ connected: false });
  s.connect('/?focus=sonic1');
  assert.deepEqual(s.left, ['https://auth.example/connect/google?return=%2F%3Ffocus%3Dsonic1']);
  for (const nothing of [null, 'other', 'toString']) assert.equal(s.arrive(nothing), false);
  assert.equal(s.arrive('denied'), true);
  assert.deepEqual([s.drive.connected, s.drive.problem], [false, 'denied']);
  s.arrive('connected');
  assert.deepEqual([s.drive.connected, s.drive.problem, s.store.size], [true, null, 1]);
});

test('one request for a token, until it is about to end', async (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: 0 });
  const s = setup();
  assert.deepEqual(await Promise.all([s.token(), s.token()]), ['t1', 't1']);
  t.mock.timers.tick(3539_000);
  assert.equal(await s.token(), 't1');
  t.mock.timers.tick(2_000);
  assert.equal(await s.token(), 't2');
});

test('a connection that ended is forgotten; a server that does not answer is not that', async () => {
  const s = setup();
  for (const answer of [() => { throw new TypeError('offline'); }, () => new Response('', { status: 502 })]) {
    s.answer = answer;
    await s.check();
    assert.deepEqual([s.drive.connected, s.drive.problem, s.drive.busy], [true, 'unavailable', false]);
  }
  s.answer = () => Response.json({}, { status: 401 });
  await s.check();
  assert.deepEqual([s.drive.connected, s.drive.problem, s.store.size], [false, 'expired', 0]);
});

test('disconnecting: this device, every device, and when it cannot be done', async () => {
  const s = setup();
  await s.token();
  s.answer = () => new Response('', { status: 502 });
  await s.disconnect({ everywhere: true });
  assert.deepEqual([s.drive.connected, s.drive.problem], [true, 'unavailable']);
  s.answer = () => Response.json({});
  await s.disconnect({ everywhere: true });
  assert.deepEqual([s.drive.connected, s.drive.problem, s.store.size], [false, null, 0]);
  assert.match(s.calls.at(-1), /\/disconnect\/google\?everywhere=1$/);
  await assert.rejects(s.token(), is('disconnected')); // the one in memory is gone too
  s.arrive('connected');
  await s.disconnect();
  assert.match(s.calls.at(-1), /\/disconnect\/google$/);
});
