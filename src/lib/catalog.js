// The launcher's catalog: data only. A new game is an entry here; a new engine is
// an entry in engines.json plus entries here — never a new page.
//
// `kind` decides what a card opens:
//   'game'     — a modern retro game on a decompiled/ported engine: install its data
//                once, then play. Storage is the engine's own `<engine>/<slug>/`.
// Art: `cover` (a poster image), else `art` (a system illustration), else the card
// draws a typographic poster from the title — never an emoji. Systems carry `boxart`,
// the shape of their games' boxes: the ROM tiles take it, cover or not.
//
//   'emulator' — a system: opens its ROM list (one entry per game, versions grouped,
//                optional ROM-hack patches applied while loading). See RECORD/.
//
// `install` lists the files a game needs, keyed by the engine's asset name. Each is
// staged once into OPFS `<engine>/<slug>/<file>` and handed to the engine as a thunk
// that reads it back, so the engine never downloads or copies it twice.
//
// A game may have `engines`, for the player to choose: `engine` is the default one, and what another
// changes (`description`, `install`, `touch`: the on-screen pad) goes in its item (helpers/game-engines.js).
// A file with a `sha256` is refused when it is another one.
//
// What a player reads (category titles, descriptions, kickers, file labels) is `{ en, es }`,
// shown through i18n.service.js `tx()`. Game and system names stay as they are called.

export const CATEGORIES = [
  {
    id: 'retro-moderno',
    title: { en: 'Modern retro', es: 'Retro moderno' },
    subtitle: {
      en: 'Classics rebuilt: decompilations and native ports to WebAssembly',
      es: 'Clásicos reconstruidos: decompilaciones y ports nativos a WebAssembly',
    },
  },
  {
    id: 'emuladores',
    title: { en: 'Emulators', es: 'Emuladores' },
    subtitle: { en: 'Whole systems, each with its own ROM library', es: 'Sistemas completos. Cada uno con su propia biblioteca de ROMs' },
  },
];

/** @typedef {'ready' | 'soon'} Status */

/** For nativemd-hedge's mod of Sonic's sprites, in either game: the hack by Inferno. */
const DEFINITIVE = {
  file: 'definitive.bin',
  accept: ['.bin', '.md', '.gen'],
  sha256: 'b79b1e1f5afe10116def2e0f931f9555c04dc578c8cdc3acc703275ce401cc41',
  label: { en: 'Sonic 1 Definitive’s ROM, for its sprites', es: 'ROM de Sonic 1 Definitive, para sus sprites' },
  optional: true,
};

export const GAMES = [
  {
    slug: 'celeste',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Celeste',
    year: 2018,
    description: {
      en: 'Celeste on the .NET WebAssembly runtime, with Everest. It comes after the RSDK engines.',
      es: 'Celeste sobre el runtime .NET WebAssembly, con Everest. Llega tras los motores RSDK.',
    },
    engine: 'celeste',
    status: 'soon',
    cover: '/assets/covers/celeste_cover.jpg',
    banner: '/assets/covers/celeste_bg.png',
    accent: '#be185d',
  },
  {
    slug: 'sonic1',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Sonic the Hedgehog',
    year: 1991,
    description: {
      en: 'The RSDKv4 decompilation of the 2013 release. One engine for Sonic 1 and Sonic 2: the Data.rsdk you bring picks the game.',
      es: 'La decompilación de RSDKv4 de la versión de 2013. Un único motor para Sonic 1 y Sonic 2: lo que elige el juego es el Data.rsdk que aportas.',
    },
    engine: 'rsdkv4',
    status: 'ready',
    cover: '/assets/covers/sonic_cover.jpg',
    accent: '#1d4ed8',
    install: {
      data: { file: 'Data.rsdk', accept: ['.rsdk'], label: { en: 'Sonic 1’s Data.rsdk', es: 'Data.rsdk de Sonic 1' } },
    },
    engines: [
      { id: 'rsdkv4', label: 'RSDKv4' },
      {
        id: 'hedge',
        label: 'nativemd-hedge',
        description: {
          en: 'The Mega Drive original as C, without an emulator: widescreen, mods, savestates and a menu of its own, in English. You bring the ROM.',
          es: 'El original de Mega Drive en C, sin emulador: pantalla ancha, mods, savestates y su propio menú, en inglés. La ROM la aportas tú.',
        },
        // Its games have no touch controls: the launcher's Mega Drive pad.
        touch: 'megadrive',
        install: {
          rom: {
            file: 'sonic1.bin',
            accept: ['.bin', '.md', '.gen'],
            sha256: '1b7f6635bd713f37f3c2f44f302b872c2e3c5f56e63637918dad4637146900fd',
            label: { en: 'Sonic 1’s Mega Drive ROM (revision 01)', es: 'ROM de Mega Drive de Sonic 1 (revisión 01)' },
          },
          definitive: DEFINITIVE,
        },
      },
    ],
  },
  {
    slug: 'sonic2',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Sonic the Hedgehog 2',
    year: 1992,
    description: {
      en: 'The same RSDKv4 engine as Sonic 1, another Data.rsdk. Saves are kept apart, in its own folder.',
      es: 'Mismo motor RSDKv4 que Sonic 1, otro Data.rsdk. Partidas guardadas por separado en su propia carpeta.',
    },
    engine: 'rsdkv4',
    status: 'ready',
    cover: '/assets/covers/sonic2_cover.jpg',
    accent: '#0e7490',
    install: {
      data: { file: 'Data.rsdk', accept: ['.rsdk'], label: { en: 'Sonic 2’s Data.rsdk', es: 'Data.rsdk de Sonic 2' } },
    },
    engines: [
      { id: 'rsdkv4', label: 'RSDKv4' },
      {
        id: 'hedge',
        label: 'nativemd-hedge',
        description: {
          en: 'The Mega Drive original as C, without an emulator: widescreen, two players, mods, savestates and a menu of its own, in English. You bring the ROM.',
          es: 'El original de Mega Drive en C, sin emulador: pantalla ancha, dos jugadores, mods, savestates y su propio menú, en inglés. La ROM la aportas tú.',
        },
        // Its games have no touch controls: the launcher's Mega Drive pad.
        touch: 'megadrive',
        install: {
          rom: {
            file: 'sonic2.bin',
            accept: ['.bin', '.md', '.gen'],
            sha256: '193bc4064ce0daf27ea9e908ed246d87ec576cc294833badebb590b6ad8e8f6b',
            label: { en: 'Sonic 2’s Mega Drive ROM (revision 01)', es: 'ROM de Mega Drive de Sonic 2 (revisión 01)' },
          },
          definitive: DEFINITIVE,
        },
      },
    ],
  },
  {
    slug: 'soniccd',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Sonic CD',
    year: 1993,
    description: {
      en: 'The RSDKv3 decompilation of the 2011 release, with its own menus and its Stage Select at hand from the pause menu. You bring the Data.rsdk.',
      es: 'La decompilación de RSDKv3 de la versión de 2011, con sus propios menús y su Stage Select a mano desde la pausa. El Data.rsdk lo aportas tú.',
    },
    engine: 'rsdkv3',
    status: 'ready',
    cover: '/assets/covers/soniccd_cover.jpg',
    accent: '#7c3aed',
    install: {
      data: { file: 'Data.rsdk', accept: ['.rsdk'], label: { en: 'Sonic CD’s Data.rsdk', es: 'Data.rsdk de Sonic CD' } },
    },
  },
  {
    slug: 'sonic3air',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Sonic 3 A.I.R.',
    year: 1994,
    description: {
      en: 'Sonic 3 & Knuckles in Angel Island Revisited, Eukaryot’s remaster: widescreen, every character and its mods. You bring the Sonic 3 & Knuckles ROM.',
      es: 'Sonic 3 & Knuckles en Angel Island Revisited, el remaster de Eukaryot: pantalla ancha, todos los personajes y sus mods. La ROM de Sonic 3 & Knuckles la aportas tú.',
    },
    engine: 'sonic3air',
    status: 'ready',
    // The ROM of the Steam release (or a Mega Drive dump of the lock-on), and optionally the
    // remastered soundtrack: the engine's `rom` and `audioremaster` assets.
    install: {
      rom: {
        file: 'Sonic_Knuckles_wSonic3.bin',
        accept: ['.bin'],
        label: { en: 'Sonic & Knuckles + Sonic 3 ROM', es: 'ROM de Sonic & Knuckles + Sonic 3' },
      },
      audioremaster: {
        file: 'audioremaster.bin',
        accept: ['.bin'],
        label: { en: 'Remastered soundtrack', es: 'Banda sonora remasterizada' },
        optional: true,
      },
    },
    cover: '/assets/covers/sonic3air_cover.jpg',
    accent: '#2563eb',
  },
  {
    slug: 'sonicmania',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Sonic Mania',
    year: 2017,
    description: {
      en: 'The RSDKv5U decompilation, with its own menus: saves, character and modes as always, and the Stage Select from the pause menu. You bring the Data.rsdk.',
      es: 'La decompilación de RSDKv5U, con sus propios menús: partidas, personaje y modos como siempre, y el Stage Select desde la pausa. El Data.rsdk lo aportas tú.',
    },
    engine: 'rsdkv5',
    status: 'ready',
    cover: '/assets/covers/sonicmania_cover.jpg',
    accent: '#db2777',
    install: {
      data: { file: 'Data.rsdk', accept: ['.rsdk'], label: { en: 'Sonic Mania’s Data.rsdk', es: 'Data.rsdk de Sonic Mania' } },
    },
  },
  {
    slug: 'quake',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Quake',
    year: 1996,
    description: {
      en: 'Quake’s original software renderer, in widescreen, with your saves, mouse and gamepad. You bring pak0.pak, and pak1.pak for the full game.',
      es: 'El renderizador por software original de Quake, en pantalla ancha, con tus partidas, ratón y mando. El pak0.pak lo aportas tú, y el pak1.pak si tienes el juego completo.',
    },
    engine: 'qwasm',
    status: 'ready',
    cover: '/assets/covers/quake_cover.jpg',
    accent: '#8f3f1d',
    install: {
      pak0: { file: 'pak0.pak', accept: ['.pak'], label: { en: 'Quake’s pak0.pak', es: 'pak0.pak de Quake' } },
      // The shareware episode is pak0.pak alone.
      pak1: { file: 'pak1.pak', accept: ['.pak'], label: { en: 'pak1.pak, the full game', es: 'pak1.pak, el juego completo' }, optional: true },
    },
  },
  {
    slug: 'quake2',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Quake II',
    year: 1997,
    description: {
      en: 'Yamagi Quake II, in widescreen, on your graphics card or with the original software renderer, with your saves, mouse, gamepad or touch. You bring pak0.pak, the demo’s or the full game’s.',
      es: 'Yamagi Quake II en pantalla ancha, con tu tarjeta gráfica o con el renderizador por software original, tus partidas y ratón, mando o táctil. El pak0.pak lo aportas tú, el de la demo o el del juego completo.',
    },
    engine: 'qwasm2',
    status: 'ready',
    cover: '/assets/covers/quake2_cover.jpg',
    accent: '#5c6b2f',
    install: {
      pak0: { file: 'pak0.pak', accept: ['.pak'], label: { en: 'Quake II’s pak0.pak', es: 'pak0.pak de Quake II' } },
      // The demo is pak0.pak alone; the 3.20 update added the other two.
      pak1: { file: 'pak1.pak', accept: ['.pak'], label: { en: 'pak1.pak, of the full game', es: 'pak1.pak, del juego completo' }, optional: true },
      pak2: { file: 'pak2.pak', accept: ['.pak'], label: { en: 'pak2.pak, of the full game', es: 'pak2.pak, del juego completo' }, optional: true },
    },
  },
  {
    slug: 'ghoulsnghosts',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Ghouls’n Ghosts',
    year: 1988,
    description: {
      en: 'The arcade game on a new engine written in Rust: widescreen, saved games, and keyboard, gamepad or touch. You bring the arcade ROM set, a .zip.',
      es: 'La recreativa con un motor nuevo escrito en Rust: pantalla ancha, partidas guardadas y teclado, mando o táctil. El set de ROMs de la recreativa, un .zip, lo aportas tú.',
    },
    engine: 'gng',
    status: 'ready',
    cover: '/assets/covers/gng_cover.jpg',
    accent: '#c2410c',
    install: {
      rom: { file: 'ghouls.zip', accept: ['.zip'], label: { en: 'Ghouls’n Ghosts’ ROM set (ghouls.zip)', es: 'Set de ROMs de Ghouls’n Ghosts (ghouls.zip)' } },
    },
  },
  {
    slug: 'sf2',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Street Fighter II',
    year: 1991,
    description: {
      en: 'The World Warrior and Champion Edition, with the logic of their arcade board rewritten in Rust. You bring the ROM sets.',
      es: 'The World Warrior y Champion Edition, con la lógica de su placa arcade reescrita en Rust. Los sets de ROMs los aportas tú.',
    },
    engine: 'fightnow',
    status: 'ready',
    cover: '/assets/covers/sf2_cover.jpg',
    accent: '#c2410c',
    install: {
      sf2: { file: 'sf2.zip', accept: ['.zip'], label: { en: 'The World Warrior’s ROM set (sf2.zip)', es: 'Set de ROMs de The World Warrior (sf2.zip)' } },
      sf2ce: { file: 'sf2ce.zip', accept: ['.zip'], label: { en: 'Champion Edition’s ROM set (sf2ce.zip)', es: 'Set de ROMs de Champion Edition (sf2ce.zip)' }, optional: true },
    },
  },
  {
    slug: 'ssf2',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Super Street Fighter II',
    year: 1993,
    description: {
      en: 'Sixteen fighters, on the CPS-2 board. You bring the ROM set.',
      es: 'Dieciséis luchadores, en la placa CPS-2. El set de ROMs lo aportas tú.',
    },
    engine: 'fightnow',
    status: 'ready',
    cover: '/assets/covers/ssf2_cover.jpg',
    accent: '#0e7490',
    install: {
      ssf2: { file: 'ssf2.zip', accept: ['.zip'], label: { en: 'Super Street Fighter II’s ROM set (ssf2.zip)', es: 'Set de ROMs de Super Street Fighter II (ssf2.zip)' } },
      key: { file: 'ssf2.key', accept: ['.key'], label: { en: 'Its key, if it is not inside the set (ssf2.key)', es: 'Su clave, si no va dentro del set (ssf2.key)' }, optional: true },
    },
  },
  {
    slug: 'sfa3',
    category: 'retro-moderno',
    kind: 'game',
    title: 'Street Fighter Alpha 3',
    year: 1998,
    description: {
      en: 'Three styles for each fighter, with the arcade, versus and survival modes. You bring the ROM set.',
      es: 'Tres estilos para cada luchador, con los modos arcade, versus y supervivencia. El set de ROMs lo aportas tú.',
    },
    engine: 'fightnow',
    status: 'ready',
    cover: '/assets/covers/sfa3_cover.jpg',
    accent: '#7e22ce',
    install: {
      sfa3: { file: 'sfa3.zip', accept: ['.zip'], label: { en: 'Street Fighter Alpha 3’s ROM set (sfa3.zip)', es: 'Set de ROMs de Street Fighter Alpha 3 (sfa3.zip)' } },
      key: { file: 'sfa3.key', accept: ['.key'], label: { en: 'Its key, if it is not inside the set (sfa3.key)', es: 'Su clave, si no va dentro del set (sfa3.key)' }, optional: true },
    },
  },
  {
    slug: 'neogeo',
    category: 'emuladores',
    kind: 'emulator',
    title: 'Neo Geo',
    description: {
      en: 'The Neo Geo AES, SNK’s home console, with FinalBurn Neo: your games as .zip (FBNeo sets) and the neogeo.zip BIOS. Saves on a memory card, one per game.',
      es: 'La Neo Geo AES, la consola doméstica de SNK, con FinalBurn Neo: tus juegos en .zip (sets de FBNeo) y la BIOS neogeo.zip. Partidas en tarjeta de memoria, una por juego.',
    },
    system: 'neogeo',
    engine: 'fbneo',
    // The AES, not the arcade board: the engine boots the console BIOS and a memory card.
    options: { neogeo: 'aes' },
    bios: { file: 'neogeo.zip', label: { en: 'Neo Geo BIOS (neogeo.zip)', es: 'BIOS de Neo Geo (neogeo.zip)' } },
    accept: ['.zip', '.neo'],
    status: 'ready',
    accent: '#b45309',
    art: '/art/systems/arcade.svg',
    tileArt: '/art/systems/tiles/arcade.svg',
    kicker: 'SNK · AES',
    boxart: '3 / 4', // the box's aspect ratio (width / height), as ROM Manager's systemAspectRatio()
  },
  {
    slug: 'megadrive',
    category: 'emuladores',
    kind: 'emulator',
    title: 'Mega Drive',
    description: {
      en: 'Sega Mega Drive / Genesis. Your ROM library, grouped by game and version.',
      es: 'Sega Mega Drive / Genesis. Tu biblioteca de ROMs, agrupada por juego y versión.',
    },
    system: 'megadrive',
    engine: 'blastem', // default core; the console and each game can choose another
    cores: [
      { id: 'blastem', label: 'BlastEm' },
      { id: 'jgenesis', label: 'jgenesis', needs: ['webgpu'] },
    ],
    accept: ['.bin', '.gen', '.md', '.smd', '.zip'],
    status: 'ready',
    accent: '#9f1239',
    art: '/art/systems/mega-drive.svg',
    tileArt: '/art/systems/tiles/mega-drive.svg',
    kicker: 'Sega · 16 bits',
    boxart: '3 / 4', // the box's aspect ratio (width / height), as ROM Manager's systemAspectRatio()
  },
  {
    slug: 'snes',
    category: 'emuladores',
    kind: 'emulator',
    title: 'Super Nintendo',
    description: {
      en: 'Super Nintendo / Super Famicom. Your ROM library, grouped by game and version.',
      es: 'Super Nintendo / Super Famicom. Tu biblioteca de ROMs, agrupada por juego y versión.',
    },
    system: 'snes',
    engine: 'snes9x', // default core; the console and each game can choose another
    cores: [
      { id: 'snes9x', label: 'Snes9x' },
      { id: 'jgenesis', label: 'jgenesis', needs: ['webgpu'] },
    ],
    accept: ['.sfc', '.smc', '.fig', '.swc', '.zip'],
    status: 'ready',
    accent: '#4c1d95',
    art: '/art/systems/snes.svg',
    tileArt: '/art/systems/tiles/snes.svg',
    kicker: 'Nintendo · 16 bits',
    boxart: '4 / 3', // the box's aspect ratio (width / height), as ROM Manager's systemAspectRatio()
  },
  {
    slug: 'gba',
    category: 'emuladores',
    kind: 'emulator',
    title: 'Game Boy Advance',
    description: {
      en: 'GBA, Game Boy Color and Game Boy with mGBA. Your ROM library, grouped by game and version.',
      es: 'GBA, Game Boy Color y Game Boy con mGBA. Tu biblioteca de ROMs, agrupada por juego y versión.',
    },
    system: 'gba', // one library for the three handhelds; each cart gets its own on-screen pad
    engine: 'mgba',
    cores: [{ id: 'mgba', label: 'mGBA' }],
    accept: ['.gba', '.agb', '.gb', '.gbc', '.sgb', '.cgb', '.zip'],
    status: 'ready',
    accent: '#3730a3',
    art: '/art/systems/gba.svg',
    tileArt: '/art/systems/tiles/gba.svg',
    kicker: { en: 'Handheld · 32 bits', es: 'Portátil · 32 bits' },
    boxart: '4 / 3', // the box's aspect ratio (width / height), as ROM Manager's systemAspectRatio()
  },
];

/** The page for an entry: `/<slug>/` (systems take `?game=…&version=…&patch=…`). */
export const routeOf = (entry) => `/${entry.slug}/`;

export const gameBySlug = (slug) => GAMES.find((game) => game.slug === slug) ?? null;

export const rows = () =>
  CATEGORIES.map((category) => ({
    ...category,
    games: GAMES.filter((game) => game.category === category.id),
  })).filter((row) => row.games.length > 0);
