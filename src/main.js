import '@fontsource-variable/inter';
import '@fontsource-variable/unbounded';
import { registerSW } from 'virtual:pwa-register';
import { $reactive } from 'jq79';

import App from './views/App.html';
import DriveDialog from './components/DriveDialog.html';
import Hero from './components/Hero.html';
import Notice from './components/Notice.html';
import RomDrawer from './views/RomDrawer.html';

import { enginesOf } from './helpers/game-engines.js';
import { rows } from './lib/catalog.js';
import { chooseEngine, chosen, isInstalled, refresh, uninstall } from './lib/library.service.js';
import { driveService } from './lib/drive.service.js';
import { onAction } from './lib/input.service.js';
import * as romLibrary from './lib/rom-library.service.js';
import { guardFileDrops } from './lib/drop-guard.js';
import { i18n, otherLanguage, plural, setLanguage, t, tx } from './lib/i18n.service.js';

guardFileDrops();

// What the page shows about the app itself: a new version waiting, isolation.
const shell = $reactive({ update: null, isolated: globalThis.crossOriginIsolated === true });

if ('serviceWorker' in navigator && import.meta.env.PROD) {
  const updateSW = registerSW({
    onNeedRefresh() {
      shell.update = () => updateSW(true);
    },
  });

  // On a static host the first visit is served before the worker exists, so it has
  // no isolation headers. Once the worker controls the page, one reload gets them.
  navigator.serviceWorker.ready.then(() => {
    if (!globalThis.crossOriginIsolated && !sessionStorage.getItem('coi-reloaded')) {
      sessionStorage.setItem('coi-reloaded', '1');
      location.reload();
    }
  });
}

// The language helpers, one object for the views and the components they pass it to.
const l10n = { i18n, t, tx, plural, setLanguage, otherLanguage };

// Back from Google (`?drive=…`): said once, so it does not stay in the address.
const address = new URL(location.href);
const backFromDrive = driveService.arrive(address.searchParams.get('drive'));
if (address.searchParams.has('drive')) {
  address.searchParams.delete('drive');
  history.replaceState(history.state, '', address);
}

App.mount('#app', {
  rows: rows(),
  l10n,
  chosen,
  isInstalled,
  chooseEngine,
  enginesOf,
  shell,
  refresh,
  uninstall,
  onAction,
  Hero,
  DriveDialog,
  driveService,
  drive: driveService.drive,
  backFromDrive,
  Notice,
  RomDrawer,
  roms: romLibrary.roms,
  romLibrary,
});
