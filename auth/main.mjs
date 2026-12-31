// The token server as a program: its settings from the environment, and Node's HTTP around it.
import { createServer } from 'node:http';
import { createAuth } from './server.mjs';

const env = (name) => process.env[name]?.trim(); // a secret saved with a line end is still good
const publicUrl = env('PUBLIC_URL');

const handle = await createAuth({
  publicUrl,
  appOrigin: env('APP_ORIGIN'),
  clientId: env('GOOGLE_CLIENT_ID'),
  clientSecret: env('GOOGLE_CLIENT_SECRET'),
  cookieKey: env('COOKIE_KEY'),
});

const server = createServer(async (req, res) => {
  try {
    req.resume(); // no route reads a body
    const headers = new Headers();
    for (const name of ['origin', 'cookie']) if (req.headers[name]) headers.set(name, req.headers[name]);
    // Joined, not resolved: a path like //other.site must not change the origin.
    const response = await handle(new Request(publicUrl + req.url, { method: req.method, headers }));
    res.statusCode = response.status;
    for (const [name, value] of response.headers) if (name !== 'set-cookie') res.setHeader(name, value);
    if (response.headers.getSetCookie().length) res.setHeader('set-cookie', response.headers.getSetCookie());
    res.end(Buffer.from(await response.arrayBuffer()));
  } catch (error) {
    console.error(`auth: ${error.name}`);
    res.statusCode = 500;
    res.end();
  }
});
server.listen(Number(process.env.PORT ?? 8080), () => console.log(`auth: listening on ${server.address().port}`));
process.on('SIGTERM', () => server.close());
