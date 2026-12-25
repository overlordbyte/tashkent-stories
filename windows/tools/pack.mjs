// Turns the browser game's city, people, vehicles, weapons, metro, police and medics into files for the Windows game: windows/assets/city.pak, people.pak, cars.pak, arms.pak, metro.pak, police.pak and medics.pak
// usage: npm install (in the repository), then: node windows/tools/pack.mjs [tiles from the centre]; or only one of them: node windows/tools/pack-city.mjs, pack-people.mjs, pack-metro.mjs
await import('./pack-city.mjs');
await import('./pack-people.mjs');
await import('./pack-cars.mjs');
await import('./pack-arms.mjs');
await import('./pack-metro.mjs');
await import('./pack-police.mjs');
await import('./pack-medics.mjs');
