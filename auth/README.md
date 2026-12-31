# Token server

Keeps the launcher's connection with Google Drive (`src/lib/drive.service.js`), and gives it access tokens that last an hour.
No database, and no file of the player goes through it: the refresh token is in the browser's cookie, encrypted with a key that
only this server has.

| Route | What it does |
| --- | --- |
| `GET /connect/google?return=/path` | to Google's consent, and back to that page with `?drive=connected`, `denied` or `failed` |
| `GET /callback/google` | where Google returns to |
| `POST /token/google` | an access token; 401 when there is no connection, 502 when Google does not answer |
| `POST /disconnect/google` | forgets this device; with `?everywhere=1`, ends the permission at Google, for every device |

| Variable | |
| --- | --- |
| `PUBLIC_URL` | `https://auth.play.germade.dev` |
| `APP_ORIGIN` | `https://play.germade.dev`: the only site that gets tokens |
| `GOOGLE_CLIENT_ID` | the OAuth client's id (public) |
| `GOOGLE_CLIENT_SECRET` | **secret** |
| `COOKIE_KEY` | **secret**: 32 random bytes in base64. Changing it disconnects everyone |

It must be under the launcher's domain (`*.germade.dev`): on another site its cookie would be a third party's, which browsers block.

## Putting it on Google Cloud

The two secrets are typed in the owner's own terminal or in the console: never in the repository, an issue or a chat.

1. **Project**: one at <https://console.cloud.google.com>, with billing, and then

   ```bash
   gcloud config set project PROJECT_ID
   ```

   ```bash
   gcloud services enable drive.googleapis.com run.googleapis.com secretmanager.googleapis.com cloudbuild.googleapis.com artifactregistry.googleapis.com
   ```

2. **Consent screen** (console, "Google Auth Platform"): external, scope `https://www.googleapis.com/auth/drive.file`, which Google
   lists as non-sensitive. **Publish it** ("In production"): in "Testing" the connections end after 7 days.

3. **Client** (same place, "Clients"): type *Web application*, with the authorized redirect URI
   `https://auth.play.germade.dev/callback/google`. It gives the id and the secret.

4. **Secrets**. The first command waits for the client secret: paste it, Enter, Ctrl+D.

   ```bash
   gcloud secrets create play-auth-google-secret --data-file=-
   ```

   ```bash
   openssl rand -base64 32 | gcloud secrets create play-auth-cookie-key --data-file=-
   ```

5. **An account for the server**, that can read those two secrets and nothing else:

   ```bash
   gcloud iam service-accounts create play-auth
   ```

   ```bash
   for secret in play-auth-google-secret play-auth-cookie-key; do
     gcloud secrets add-iam-policy-binding $secret --role=roles/secretmanager.secretAccessor \
       --member="serviceAccount:play-auth@$(gcloud config get-value project).iam.gserviceaccount.com"
   done
   ```

6. **Deploy**, from the repository's root (again after each change here):

   ```bash
   gcloud run deploy play-auth --source auth --region europe-west1 --allow-unauthenticated \
     --service-account "play-auth@$(gcloud config get-value project).iam.gserviceaccount.com" \
     --memory 256Mi --min-instances 0 --max-instances 2 \
     --set-env-vars PUBLIC_URL=https://auth.play.germade.dev,APP_ORIGIN=https://play.germade.dev,GOOGLE_CLIENT_ID=CLIENT_ID \
     --set-secrets GOOGLE_CLIENT_SECRET=play-auth-google-secret:latest,COOKIE_KEY=play-auth-cookie-key:latest
   ```

7. **Domain**. Verify `germade.dev`, map the subdomain, and add in Cloud DNS the record that the last command shows
   (`resourceRecords`). The certificate takes from 15 minutes to a day.

   ```bash
   gcloud domains verify germade.dev
   ```

   ```bash
   gcloud beta run domain-mappings create --service play-auth --domain auth.play.germade.dev --region europe-west1
   ```

   ```bash
   gcloud beta run domain-mappings describe --domain auth.play.germade.dev --region europe-west1
   ```

   Google offers this mapping as a preview and does not recommend it for production, because of its latency. Its alternative is a
   load balancer, which is paid for by the hour. Here a request an hour goes through it, and without it the launcher still plays.

8. **Check**: this has to answer `401`.

   ```bash
   curl -s -o /dev/null -w '%{http_code}\n' -X POST -H 'Origin: https://play.germade.dev' https://auth.play.germade.dev/token/google
   ```

9. **Turn it on in the launcher**: in the repository, Settings → Secrets and variables → Actions → Variables, `AUTH_URL` =
   `https://auth.play.germade.dev`. The next release has the button.

## Working on it

`npm test` at the root runs its tests, against a fake Google. For the real one from a computer, a second OAuth client with the
redirect `http://localhost:8787/callback/google`, the variables above with `PUBLIC_URL=http://localhost:8787`,
`APP_ORIGIN=http://localhost:5173` and `PORT=8787` for `node auth/main.mjs`, and `VITE_AUTH_URL=http://localhost:8787 npm run dev`.
