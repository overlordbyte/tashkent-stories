# Street traffic

Cars and buses that drive themselves on Tashkent's real streets. Plain ES modules, metres, Y up, x east, z south, forward +Z. Serve the folder as is, next to `car/`.

**In the map game:** add `"traffic/plugin.js"` to `plugins.json`. The plugin puts itself in `game.traffic`:
- `vehicles`: array; each has position, heading, velocity, speed, size, mass, health, `traffic: true`, `locked: true`, `applyImpulse(vec, point)`, `damage(0..1)`. They are also in `game.cars`, so walkers and the hero react to them.
- `contact: true`: `collideCars` runs each frame for everything in `game.cars`, plus the `cars` array of any plugin.
- `onRedLight({ car, x, z })`, `onHit({ car, vehicle, speed })` (speed in m/s): set them if you need them.
- `credits`: must be shown in the game.
- `traffic`: the engine itself: `count`, `net`, `lights`, `take(vehicle)`, `give({ model, color, x, z, heading })`, `reset()`, `stats`.

Flags read from cars in `game.cars`: `siren: true` (traffic pulls right and slows down), `remote: true` (never moved or damaged here).

**Behaviour:** one lane per driver, distance keeping, speed limits and bends, lights, right of way (bigger road, then no left turn, then from the right), indicators, lane changes, bus stops, braking and horn for people and cars, going round obstacles. A hit vehicle slides as a loose body, then drives on, or stays with hazard lights if badly damaged. A stopped car beside the player on foot is swapped for a full `createCar()` that can be driven away.

**Load:** 34 vehicles (14 on phones) within 230 m. Each model is one instanced mesh plus glass and wheels, lod2 first, lod1 only within 36 m.

Files: `network.js` lanes and lights, `traffic.js` drivers, `fleet.js` drawing, `lights.js` poles and stop lines, `contact.js` collisions (`collideCars(cars, dt, onHit)`), `sound.js`.

## Lane data
`tools/build-nav.py <data> nav` reads the same Overture files as the map (`fetch.py` for transportation/segment, base/infrastructure, divisions/division_area). Rebuild it when the map's road widths or data release change. Dead-end side streets are left out on purpose.

`nav/<i>_<j>.json`: `e`: [id, node a, node b, rank, width, one-way, km/h, trim a, trim b, points x z h..., extras], decimetres from the block corner. Extras: `s0`/`s1` light at that end [light, group, stop line distance], `m` lights in between, `b` bus stops, `x` turn bans, `l` room left of the middle line. `c`: light id -> [x, z, green group 0, green group 1, has two groups].

Light positions, bus stops, speed limits and turn bans come from OpenStreetMap; green times are made up. Buses have no real routes.

## Models
In `fleet.js`, `TYPES`: remove a line to remove a vehicle. The Chazor (non-commercial licence) and the Matiz (licence not settled) are not used.
