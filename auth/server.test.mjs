// The token server against a fake Google: what the browser and Google would send, and what comes back.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash, randomBytes } from 'node:crypto';
import { createAuth } from './server.mjs';

const APP = 'https://play.example';
const AUTH = 'https://auth.play.example';
const SCOPE = 'https://www.googleapis.com/auth/drive.file';
const KEY = randomBytes(32).toString('base64');
console.error = () => {}; // the failures here are on purpose

async function setup({ cookieKey = KEY, answers = {} } = {}) {
  const asked = [];
  const fetch = async (url, { body }) => {
    const params = Object.fromEntries(body);
    asked.push({ path: new URL(url).pathname, params });
    const answer = answers[params.grant_type ?? 'revoke'] ?? {};
    if (answer.down) throw new TypeError('no network');
    const good = {
      authorization_code: { access_token: 'access-0', refresh_token: 'refresh-secret', scope: SCOPE, expires_in: 3599 },
      refresh_token: { access_token: 'access-1', expires_in: 3599, scope: SCOPE },
      revoke: {},
    }[params.grant_type ?? 'revoke'];
    return Response.json(answer.body ?? good, { status: answer.status ?? 200 });
  };
  const handle = await createAuth({ publicUrl: AUTH, appOrigin: APP, clientId: 'id', clientSecret: 'client-secret', cookieKey, fetch });
  const jar = new Map();
  const go = async (method, path, { origin, cookies = true } = {}) => {
    const headers = new Headers();
    if (origin) headers.set('origin', origin);
    if (cookies && jar.size) headers.set('cookie', [...jar].map(([k, v]) => `${k}=${v}`).join('; '));
    const response = await handle(new Request(AUTH + path, { method, headers }));
    for (const line of response.headers.getSetCookie()) {
      const [, name, value] = /^([^=]+)=([^;]*)/.exec(line);
      if (/Max-Age=0(;|$)/.test(line)) jar.delete(name);
      else jar.set(name, value);
    }
    return response;
  };
  const connect = async (path = '/connect/google', query = (state) => `code=c&state=${state}`) => {
    const to = new URL((await go('GET', path)).headers.get('location'));
    const back = await go('GET', `/callback/google?${query(to.searchParams.get('state'))}`);
    return { to, back, page: back.headers.get('location') };
  };
  return { go, jar, asked, connect, answers };
}
const post = { origin: APP };

test('connecting goes to Google with only drive.file, a state and a PKCE challenge, and comes back connected', async () => {
  const s = await setup();
  const { to, back, page } = await s.connect('/connect/google?return=/sonic1/%3Fa=1');
  const q = Object.fromEntries(to.searchParams);
  assert.equal(to.origin, 'https://accounts.google.com');
  assert.deepEqual([q.scope, q.access_type, q.redirect_uri], [SCOPE, 'offline', `${AUTH}/callback/google`]);
  assert.equal(page, `${APP}/sonic1/?a=1&drive=connected`);
  const { params } = s.asked[0];
  assert.equal(createHash('sha256').update(params.code_verifier).digest('base64url'), q.code_challenge);
  const line = back.headers.getSetCookie().find((c) => c.startsWith('__Host-drive='));
  for (const part of ['HttpOnly', 'Secure', 'SameSite=Strict', 'Path=/']) assert.ok(line.includes(part), part);
  assert.ok(!line.includes('Domain'));
  assert.deepEqual([...s.jar.keys()], ['__Host-drive']); // the pending one is gone
});

test('neither the refresh token nor the client secret can be read in what the browser gets', async () => {
  const s = await setup();
  const { to, back } = await s.connect();
  const token = await s.go('POST', '/token/google', post);
  const seen = [to, ...back.headers, ...token.headers, await token.text(), ...s.jar.values()].join('\n');
  const decoded = [...s.jar.values()].map((v) => Buffer.from(v, 'base64url').toString('latin1')).join('\n');
  for (const secret of ['refresh-secret', 'client-secret']) assert.ok(!(seen + decoded).includes(secret), secret);
});

test('a token for the launcher, never stored, and the cookie renewed', async () => {
  const s = await setup();
  await s.connect();
  const before = s.jar.get('__Host-drive');
  const response = await s.go('POST', '/token/google', post);
  assert.deepEqual(await response.json(), { token: 'access-1', expiresIn: 3599 });
  assert.equal(response.headers.get('access-control-allow-origin'), APP);
  assert.equal(response.headers.get('access-control-allow-credentials'), 'true');
  assert.equal(response.headers.get('cache-control'), 'no-store');
  assert.equal(s.asked.at(-1).params.refresh_token, 'refresh-secret');
  assert.notEqual(s.jar.get('__Host-drive'), before);
});

test('another site gets nothing, and changes nothing', async () => {
  const s = await setup();
  await s.connect();
  const calls = s.asked.length;
  for (const origin of ['https://evil.example', 'null', undefined, `${APP}.evil.example`]) {
    for (const path of ['/token/google', '/disconnect/google']) {
      const response = await s.go('POST', path, { origin });
      assert.equal(response.status, 403);
      assert.equal(response.headers.get('access-control-allow-origin'), null);
    }
  }
  assert.equal((await s.go('GET', '/token/google', post)).status, 404);
  assert.equal(s.asked.length, calls);
  assert.ok(s.jar.has('__Host-drive'));
});

test('a return that this browser did not start is refused', async () => {
  const s = await setup();
  assert.equal((await s.connect('/connect/google', () => 'code=c&state=other')).page, `${APP}/?drive=failed`);
  const cold = await setup();
  const response = await cold.go('GET', '/callback/google?code=c&state=x');
  assert.equal(response.headers.get('location'), `${APP}/?drive=failed`);
  assert.equal(s.asked.length + cold.asked.length, 0);
});

test('a return that comes too late is refused', async (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: Date.now() });
  const s = await setup();
  const to = new URL((await s.go('GET', '/connect/google')).headers.get('location'));
  t.mock.timers.tick(11 * 60 * 1000);
  const response = await s.go('GET', `/callback/google?code=c&state=${to.searchParams.get('state')}`);
  assert.equal(response.headers.get('location'), `${APP}/?drive=failed`);
});

test('one cookie cannot stand for the other', async () => {
  const s = await setup();
  await s.go('GET', '/connect/google');
  s.jar.set('__Host-drive', s.jar.get('__Host-drive-pending'));
  assert.equal((await s.go('POST', '/token/google', post)).status, 401);
  assert.equal(s.asked.length, 0);
});

test('the way back is always a page of the launcher', async () => {
  for (const path of ['https://evil.example/', '//evil.example', '/\\evil.example', 'javascript:alert(1)', 'http://[']) {
    const s = await setup();
    const { page } = await s.connect(`/connect/google?return=${encodeURIComponent(path)}`);
    assert.equal(new URL(page).origin, APP, path);
  }
});

test('refused by the player, without the permission, or without a refresh token: not connected', async () => {
  const s = await setup();
  assert.equal((await s.connect('/connect/google', (state) => `error=access_denied&state=${state}`)).page, `${APP}/?drive=denied`);
  const noScope = await setup({ answers: { authorization_code: { body: { access_token: 'a', refresh_token: 'r', scope: 'openid' } } } });
  assert.equal((await noScope.connect()).page, `${APP}/?drive=denied`);
  const noRefresh = await setup({ answers: { authorization_code: { body: { access_token: 'a', scope: SCOPE } } } });
  assert.equal((await noRefresh.connect()).page, `${APP}/?drive=failed`);
  for (const x of [s, noScope, noRefresh]) assert.equal(x.jar.size, 0);
});

test('a connection ended at Google is forgotten; Google being down is not that', async () => {
  const s = await setup();
  await s.connect();
  for (const answer of [{ down: true }, { status: 500, body: {} }, { status: 401, body: { error: 'invalid_client' } }]) {
    s.answers.refresh_token = answer;
    const response = await s.go('POST', '/token/google', post);
    assert.deepEqual([response.status, await response.json()], [502, { error: 'unavailable' }]);
    assert.ok(s.jar.has('__Host-drive'));
  }
  s.answers.refresh_token = { status: 400, body: { error: 'invalid_grant' } };
  assert.equal((await s.go('POST', '/token/google', post)).status, 401);
  assert.equal(s.jar.size, 0);
});

test('a cookie changed by someone, or of another key, is no connection', async () => {
  const s = await setup();
  await s.connect();
  const good = s.jar.get('__Host-drive');
  const other = await setup({ cookieKey: randomBytes(32).toString('base64') });
  other.jar.set('__Host-drive', good);
  assert.equal((await other.go('POST', '/token/google', post)).status, 401);
  s.jar.set('__Host-drive', (good[0] === 'A' ? 'B' : 'A') + good.slice(1));
  assert.equal((await s.go('POST', '/token/google', post)).status, 401);
});

test('disconnecting this device leaves the others; everywhere revokes at Google', async () => {
  const s = await setup();
  await s.connect();
  const calls = s.asked.length;
  assert.equal((await s.go('POST', '/disconnect/google', post)).status, 200);
  assert.equal(s.jar.size, 0);
  assert.equal(s.asked.length, calls);

  await s.connect();
  s.answers.revoke = { down: true };
  assert.equal((await s.go('POST', '/disconnect/google?everywhere=1', post)).status, 502);
  assert.ok(s.jar.has('__Host-drive')); // it can be tried again
  s.answers.revoke = { status: 400, body: { error: 'invalid_token' } }; // already revoked
  assert.equal((await s.go('POST', '/disconnect/google?everywhere=1', post)).status, 200);
  assert.equal(s.asked.at(-1).params.token, 'refresh-secret');
  assert.equal(s.jar.size, 0);
});

test('it does not start with settings missing or wrong', async () => {
  const good = { publicUrl: AUTH, appOrigin: APP, clientId: 'id', clientSecret: 's', cookieKey: KEY };
  for (const wrong of [{ clientSecret: '' }, { cookieKey: 'c2hvcnQ=' }, { appOrigin: `${APP}/` }, { publicUrl: undefined }]) {
    await assert.rejects(createAuth({ ...good, ...wrong }), /^Error: auth: /);
  }
});
