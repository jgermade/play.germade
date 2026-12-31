// The connection with the player's Google Drive. The token server (auth/) keeps it: here there is
// only an access token, in memory, asked for when it is needed and good for an hour.
//
// Without VITE_AUTH_URL in the build there is no server, and the launcher shows nothing of this.

import { $reactive } from 'jq79';

const STORAGE_KEY = 'play.germade.drive';
const RESULTS = { connected: null, denied: 'denied', failed: 'failed' };

/** `code`: 'disconnected' (the player has to connect again) or 'unavailable' (try later). */
export class DriveError extends Error {
  constructor(code) {
    super(`Drive: ${code}`);
    this.name = 'DriveError';
    this.code = code;
  }
}

export function createDrive({
  server = '',
  fetch = (...args) => globalThis.fetch(...args),
  storage = globalThis.localStorage,
  leave = (url) => location.assign(url),
} = {}) {
  // Whether this device connected. The cookie that says so cannot be read from here, and who never
  // connected should not ask the server at every visit.
  const remembered = () => {
    try { return storage.getItem(STORAGE_KEY) === '1'; } catch { return false; }
  };
  const remember = (connected) => {
    drive.connected = connected;
    try {
      if (connected) storage.setItem(STORAGE_KEY, '1');
      else storage.removeItem(STORAGE_KEY);
    } catch {
      // It holds for this visit.
    }
  };

  /** `problem`: null | 'denied' | 'failed' | 'expired' | 'unavailable'. */
  const drive = $reactive({ enabled: Boolean(server), connected: Boolean(server) && remembered(), busy: false, problem: null });
  let access = null; // { token, until }
  let asking = null;

  const post = async (path) => {
    let response;
    try {
      response = await fetch(server + path, { method: 'POST', credentials: 'include' });
    } catch {
      throw new DriveError('unavailable');
    }
    if (response.status === 401) throw new DriveError('disconnected');
    if (!response.ok) throw new DriveError('unavailable');
    return response.json();
  };

  /** An access token for Drive. Throws a DriveError. */
  const token = () => {
    if (!drive.connected) return Promise.reject(new DriveError('disconnected'));
    if (access && access.until > Date.now()) return Promise.resolve(access.token);
    asking ??= (async () => {
      try {
        const answer = await post('/token/google');
        access = { token: answer.token, until: Date.now() + (answer.expiresIn - 60) * 1000 };
        drive.problem = null;
        return access.token;
      } catch (error) {
        access = null;
        if (error.code === 'disconnected') remember(false);
        drive.problem = error.code === 'disconnected' ? 'expired' : 'unavailable';
        throw error;
      } finally {
        asking = null;
      }
    })();
    return asking;
  };

  const working = async (fn) => {
    if (drive.busy) return;
    drive.busy = true;
    try {
      await fn();
    } catch (error) {
      if (!(error instanceof DriveError)) throw error;
      drive.problem ??= 'unavailable';
    } finally {
      drive.busy = false;
    }
  };

  return {
    drive,
    token,

    /** Off to Google, and back to `path` with `?drive=…` (`arrive()`). No pop-up: COOP cuts it off. */
    connect(path = '/') {
      leave(`${server}/connect/google?return=${encodeURIComponent(path)}`);
    },

    /** How it went at Google (the `drive` parameter of the page). Whether there was something to tell. */
    arrive(result) {
      if (!drive.enabled || !Object.hasOwn(RESULTS, result ?? '')) return false;
      drive.problem = RESULTS[result];
      if (result === 'connected') remember(true);
      return true;
    },

    /** Whether the connection still works, for the dialog. */
    check: () => working(async () => { if (drive.connected) await token(); }),

    /** Forget this device's connection, or every device's (`everywhere`). */
    disconnect: ({ everywhere = false } = {}) => working(async () => {
      drive.problem = null;
      await asking?.catch(() => {}); // its answer would bring the cookie back
      await post(`/disconnect/google${everywhere ? '?everywhere=1' : ''}`);
      access = null;
      drive.problem = null;
      remember(false);
    }),
  };
}

export const driveService = createDrive({ server: import.meta.env?.VITE_AUTH_URL });
