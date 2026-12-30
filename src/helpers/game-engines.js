// A game that more than one engine can play (Sonic 1 and 2: the RSDKv4 remake, or the Mega Drive
// original on nativemd-hedge).
//
// The catalog entry is the default engine's; `engines` lists all of them, and what another one
// changes (description, files to install, on-screen pad) goes in its own item.

/** The engines to choose from: `[{ id, label, … }]`, or none when there is nothing to choose. */
export const enginesOf = (game) => ((game?.engines?.length ?? 0) > 1 ? game.engines : []);

/** The entry as `engineId` plays it; as the default engine does when it is not one of the game's. */
export function withEngine(game, engineId) {
  const chosen = enginesOf(game).find((engine) => engine.id === engineId) ?? enginesOf(game).find((engine) => engine.id === game.engine);
  if (!chosen) return game;
  const { id, label, ...changes } = chosen;
  return { ...game, ...changes, engine: id, engineLabel: label };
}
