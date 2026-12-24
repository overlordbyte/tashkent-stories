// Writes the missions of the browser game (story.js, rewards.json) as data for the Windows game: crates/game/src/missions/story.json
// Run it again when the missions on the site change. What differs on Windows is in centre.json beside it, written by hand.
// usage: node windows/tools/story.mjs
import { readFile, writeFile } from 'node:fs/promises';
const from = new URL('../../public/city/', import.meta.url), text = (f) => readFile(new URL(f, from), 'utf8');
const { MISSIONS, PLACE } = await import('data:text/javascript,' + encodeURIComponent(await text('missions/story.js')));
const { origin, k } = JSON.parse(await text('meta.json')), rewards = JSON.parse(await text('missions/rewards.json'));
const places = Object.fromEntries(Object.entries(PLACE).map(([n, [lon, lat]]) => [n, [Math.round((lon - origin[0]) * k[0]), Math.round((origin[1] - lat) * k[1])]]));
const plain = (l) => l.map((m) => '    ' + JSON.stringify(m)).join(',\n');
await writeFile(new URL('../crates/game/src/missions/story.json', import.meta.url), `{\n  "places": ${JSON.stringify(places)},\n  "missions": [\n${plain(MISSIONS.map((m) => ({ ...m, pay: [rewards[m.id].first, rewards[m.id].repeat] })))}\n  ]\n}\n`);
