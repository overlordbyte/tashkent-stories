# Poyga (racing with friends)

Plugin `racing/racing.js`, after `games/games.js` in plugins.json. Registers the mode `poyga` in `game.modes` (see games/README.md).
Up to 8 players; somebody alone gets up to 3 rivals driven by missions/driver.js.

- `racing.js` the mode and its options (track, laps, class of cars, time of day, nitro, rivals)
- `race.js` one race: choose a car on the grid (30 s, arrows, Enter) → 3, 2, 1 → checkpoints and laps → table. Each browser times its own driver; the host only writes `go`, `limit`, `end`, so the race goes on when the host leaves
- `track.js`, `tracks.json` 8 tracks along real streets, baked by `tools/tracks.mjs <missions folder> <meta.json> <out>`
- `cars.js` classes. Every finished vehicle in car/catalog.js is taken by itself; Chazor is left out (non-commercial licence)
- `scene.js` arch, checkpoints, corner signs, nitro flames. `hud.js`, `racing.css` the screen. `bots.js` rivals

Keys: Shift nitro (fills faster in a slide or right behind somebody), R back to the track, F is shut. Prizes: match.end `rewards`, 60 000 soʻm at most, nothing alone.

Tests (site on 3000 with GUESTS=1; `LIVE=1` also needs live/server.mjs on 3001 with GUESTS=1): `tools/solo.mjs`, `tools/drive.mjs track from to`, `tools/clear.mjs` (solids on the tracks), `LIVE=1 tools/friends.mjs [leave]`.
