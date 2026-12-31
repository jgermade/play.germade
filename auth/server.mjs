// The token server: it keeps the connection with Google Drive, and nothing else. It holds the
// client secret, and gives the launcher access tokens that last an hour. No database: the refresh
// token lives in the browser's cookie, encrypted with a key that only this server has. No file of
// the player goes through here: the launcher talks to Drive itself.

const GOOGLE = {
  authorize: 'https://accounts.google.com/o/oauth2/v2/auth',
  token: 'https://oauth2.googleapis.com/token',
  revoke: 'https://oauth2.googleapis.com/revoke',
};
/** Only the files that this app makes, or that the player opens with it. */
const SCOPE = 'https://www.googleapis.com/auth/drive.file';

const CONNECTION = '__Host-drive'; // the refresh token
const PENDING = '__Host-drive-pending'; // state and PKCE verifier, while the player is at Google
const PENDING_SECONDS = 10 * 60;
const CONNECTION_SECONDS = 400 * 24 * 3600; // the longest a browser keeps one; renewed on use

const encoder = new TextEncoder();
const base64url = (bytes) => Buffer.from(bytes).toString('base64url');
const random = () => base64url(crypto.getRandomValues(new Uint8Array(32)));

const cookieOf = (request, name) => {
  for (const pair of (request.headers.get('cookie') ?? '').split(';')) {
    const at = pair.indexOf('=');
    if (at > 0 && pair.slice(0, at).trim() === name) return pair.slice(at + 1).trim();
  }
  return null;
};
const cookie = (name, value, seconds, sameSite) =>
  `${name}=${value}; Path=/; Max-Age=${seconds}; HttpOnly; Secure; SameSite=${sameSite}`;
// Lax for the pending one: the way back is a navigation that starts at Google.
const pendingCookie = (value, seconds = PENDING_SECONDS) => cookie(PENDING, value, seconds, 'Lax');
const connectionCookie = (value, seconds = CONNECTION_SECONDS) => cookie(CONNECTION, value, seconds, 'Strict');

/**
 * @param {object} config
 * @param {string} config.publicUrl  this server's origin, as the browser sees it
 * @param {string} config.appOrigin  the launcher's origin: the only one that gets tokens
 * @param {string} config.clientId
 * @param {string} config.clientSecret
 * @param {string} config.cookieKey  32 random bytes in base64
 * @param {typeof GOOGLE} [config.google]
 * @param {typeof fetch} [config.fetch]
 * @returns {Promise<(request: Request) => Promise<Response>>}
 */
export async function createAuth({ publicUrl, appOrigin, clientId, clientSecret, cookieKey, google = GOOGLE, fetch = globalThis.fetch }) {
  for (const [name, value] of Object.entries({ publicUrl, appOrigin, clientId, clientSecret, cookieKey })) {
    if (!value) throw new Error(`auth: ${name} is missing`);
  }
  for (const [name, value] of Object.entries({ publicUrl, appOrigin })) {
    if (new URL(value).origin !== value) throw new Error(`auth: ${name} must be an origin, like https://example.com`);
  }
  const keyBytes = Buffer.from(cookieKey, 'base64');
  if (keyBytes.length !== 32) throw new Error('auth: cookieKey must be 32 bytes in base64');
  const key = await crypto.subtle.importKey('raw', keyBytes, 'AES-GCM', false, ['encrypt', 'decrypt']);
  const redirectUri = `${publicUrl}/callback/google`;

  // The cookie's name goes in as additional data, so that one cannot be passed off as the other.
  const seal = async (name, value) => {
    const iv = crypto.getRandomValues(new Uint8Array(12));
    const data = await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: encoder.encode(name) }, key, encoder.encode(JSON.stringify(value)));
    return base64url(Buffer.concat([iv, new Uint8Array(data)]));
  };
  const open = async (name, sealed) => {
    if (!sealed) return null;
    try {
      const bytes = Buffer.from(sealed, 'base64url');
      const data = await crypto.subtle.decrypt(
        { name: 'AES-GCM', iv: bytes.subarray(0, 12), additionalData: encoder.encode(name) }, key, bytes.subarray(12));
      return JSON.parse(new TextDecoder().decode(data));
    } catch {
      return null; // changed by someone, or of an older key
    }
  };

  /** Google's answer, or status 0 when there is none. Only its error's name is ever logged. */
  const ask = async (url, params) => {
    try {
      const response = await fetch(url, {
        method: 'POST',
        body: new URLSearchParams(params),
        signal: AbortSignal.timeout(10_000),
      });
      const body = await response.json().catch(() => ({}));
      if (!response.ok) console.error(`auth: ${new URL(url).pathname} answered ${response.status} ${body.error ?? ''}`);
      return { ok: response.ok, status: response.status, body };
    } catch (error) {
      console.error(`auth: ${new URL(url).pathname} did not answer: ${error.name}`);
      return { ok: false, status: 0, body: {} };
    }
  };

  const redirect = (to, cookies = []) => {
    const headers = new Headers({ location: String(to), 'cache-control': 'no-store', 'referrer-policy': 'no-referrer' });
    for (const value of cookies) headers.append('set-cookie', value);
    return new Response(null, { status: 302, headers });
  };
  const json = (status, body, cookies = []) => {
    const headers = new Headers({
      'content-type': 'application/json',
      'cache-control': 'no-store',
      'access-control-allow-origin': appOrigin,
      'access-control-allow-credentials': 'true',
      vary: 'Origin',
    });
    for (const value of cookies) headers.append('set-cookie', value);
    return new Response(JSON.stringify(body), { status, headers });
  };
  /** A page of the launcher, with how it went; anything that is not one of its paths, its home. */
  const pageOf = (path, result) => {
    let url = new URL('/', appOrigin);
    try {
      const asked = new URL(path ?? '/', appOrigin);
      if (asked.origin === appOrigin) url = asked;
    } catch {
      // Not an address: the home.
    }
    url.searchParams.set('drive', result);
    return url;
  };

  async function connect(url) {
    const pending = { state: random(), verifier: random(), back: url.searchParams.get('return'), until: Date.now() + PENDING_SECONDS * 1000 };
    const challenge = base64url(await crypto.subtle.digest('SHA-256', encoder.encode(pending.verifier)));
    const to = new URL(google.authorize);
    to.search = new URLSearchParams({
      client_id: clientId,
      redirect_uri: redirectUri,
      response_type: 'code',
      scope: SCOPE,
      state: pending.state,
      code_challenge: challenge,
      code_challenge_method: 'S256',
      // Google gives a refresh token only when it is asked for, and only on consent.
      access_type: 'offline',
      prompt: 'consent',
    });
    return redirect(to, [pendingCookie(await seal(PENDING, pending))]);
  }

  async function callback(request, url) {
    const pending = await open(PENDING, cookieOf(request, PENDING));
    const finish = (result, cookies = []) => redirect(pageOf(pending?.back, result), [pendingCookie('', 0), ...cookies]);
    if (!pending || pending.until < Date.now() || url.searchParams.get('state') !== pending.state) return finish('failed');
    if (url.searchParams.has('error')) return finish(url.searchParams.get('error') === 'access_denied' ? 'denied' : 'failed');
    const code = url.searchParams.get('code');
    if (!code) return finish('failed');
    const { ok, body } = await ask(google.token, {
      grant_type: 'authorization_code',
      code,
      code_verifier: pending.verifier,
      client_id: clientId,
      client_secret: clientSecret,
      redirect_uri: redirectUri,
    });
    if (!ok || !body.refresh_token) return finish('failed');
    if (!String(body.scope ?? '').split(' ').includes(SCOPE)) return finish('denied');
    return finish('connected', [connectionCookie(await seal(CONNECTION, { refresh: body.refresh_token }))]);
  }

  async function token(request) {
    const connection = await open(CONNECTION, cookieOf(request, CONNECTION));
    if (!connection) return json(401, { error: 'disconnected' }, [connectionCookie('', 0)]);
    const { ok, body } = await ask(google.token, {
      grant_type: 'refresh_token',
      refresh_token: connection.refresh,
      client_id: clientId,
      client_secret: clientSecret,
    });
    // Only this error means that the connection is over; with any other one it is kept.
    if (body.error === 'invalid_grant') return json(401, { error: 'disconnected' }, [connectionCookie('', 0)]);
    if (!ok || !body.access_token) return json(502, { error: 'unavailable' });
    const refresh = body.refresh_token ?? connection.refresh;
    return json(200, { token: body.access_token, expiresIn: body.expires_in }, [connectionCookie(await seal(CONNECTION, { refresh }))]);
  }

  // This device: its cookie goes. Every device: Google ends the permission, whoever holds a token.
  async function disconnect(request, url) {
    const connection = await open(CONNECTION, cookieOf(request, CONNECTION));
    if (connection && url.searchParams.get('everywhere') === '1') {
      const { ok, body } = await ask(google.revoke, { token: connection.refresh });
      if (!ok && body.error !== 'invalid_token') return json(502, { error: 'unavailable' });
    }
    return json(200, {}, [connectionCookie('', 0)]);
  }

  return async function handle(request) {
    const url = new URL(request.url);
    const route = `${request.method} ${url.pathname}`;
    if (route === 'GET /connect/google') return connect(url);
    if (route === 'GET /callback/google') return callback(request, url);
    if (route === 'POST /token/google' || route === 'POST /disconnect/google') {
      // The browser writes Origin, and a page cannot change it: no other site gets in.
      if (request.headers.get('origin') !== appOrigin) return new Response('Forbidden', { status: 403 });
      return url.pathname.startsWith('/token/') ? token(request) : disconnect(request, url);
    }
    return new Response('Not found', { status: 404 });
  };
}
