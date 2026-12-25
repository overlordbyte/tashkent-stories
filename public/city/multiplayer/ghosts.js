// Other players in the city: their person, their car, the name above them.
// Their own browser decides where they are; here the way between two messages is filled in, a little in the past.
export const MODES = ['move', 'toCar', 'enter', 'seat', 'exit', 'ragdoll', 'getup', 'sit', 'ride'];
const DELAY = 140, GONE = 3500; // ms behind the newest message; ms without a message before somebody disappears
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), lerp = (a, b, t) => a + (b - a) * t, wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));

/** mine(): my own id, for others who sit in my car; look(id): who somebody chose to be, 'm7', or 'm7-' without the doppi */
export async function createGhosts({ THREE: T, GLTFLoader, clone, game, base, mine = () => null, look = () => null }) {
  const { scene, city } = game, root = new URL('../', new URL(base, document.baseURI)).href;
  const [{ CARS }, { CarAudio }, { createEffects }, { createCharacter }, { HEIGHT, farLods, gaitOf, known, wearOf }, { pedalsAt }] = await Promise.all(['car/car.js', 'car/audio.js', 'car/effects.js', 'character/character.js', 'character/roster.js', 'car/pedal.js'].map((f) => import(/* webpackIgnore: true */ /* turbopackIgnore: true */ root + f)));
  const people = []; // the characters alone, for other plugins
  const list = new Map(), files = new Map(), loader = new GLTFLoader(), eye = new T.Vector3(), tmp = new T.Vector3();
  let fx = null;
  const smoke = () => (fx ??= createEffects({ THREE: T, scene, max: 260 }));

  // ---------- a car: a light copy without physics, with the fields the rest of the game reads from a car
  const LEVELS = [[0, 0], [1, 16], [2, 70]]; // detail file, from this many metres
  const file = (model, i) => { const u = `${root}car/${model}.lod${i}.glb`; if (!files.has(u)) files.set(u, loader.loadAsync(u).then((g) => g.scene, (e) => { console.warn('multiplayer car', e.message); return null; })); return files.get(u); };
  function buildCar(from, cfg, color) {
    const view = new T.Group(), src = from.clone(true), mats = new Map(), wheels = [], S = cfg.spec, own = (m) => { let c = mats.get(m); if (!c) { c = m.clone(); mats.set(m, c);
      if (m.name === 'glass') Object.assign(c, { transparent: true, opacity: 0.52, depthWrite: false, envMapIntensity: 1.6 }); if (m.name === 'paint' && color && color !== '#ppx') c.color.set(color.slice(0, 7)); if (/^(tail|brake|lampsR)/.test(m.name)) { c.emissive = new T.Color('#ff1503'); c.emissiveIntensity = 0; } } return c; };
    src.updateMatrixWorld(true); src.traverse((o) => { if (o.isMesh) { o.material = own(o.material); o.castShadow = !/glass|lens/.test(o.material.name); o.receiveShadow = true; } });
    if (cfg.bike) { // the front fork and wheel turn with the bars
      const part = {}, H = new T.Vector3(...cfg.pivots.steer); for (const k of ['body', 'steer', 'fork', 'swing', 'wheelF', 'wheelR', ...(cfg.pedal ? ['crank'] : [])]) { const n = src.getObjectByName(k), g = (part[k] = new T.Group()); if (!n) continue; const at = new T.Vector3(...cfg.pivots[k]); n.removeFromParent(); n.position.sub(at); g.add(n); g.position.copy(at); }
      part.fork.position.set(0, 0, 0); part.wheelF.position.sub(H); part.steer.add(part.fork, part.wheelF); view.add(part.body, part.steer, part.swing, part.wheelR); if (part.crank) view.add(part.crank); wheels.push({ spin: part.wheelF }, { spin: part.wheelR });
      return { view, wheels, bars: part.steer, crank: part.crank, mats: [...mats.values()], free() { for (const m of mats.values()) m.dispose(); } };
    }
    const hub = (name) => { const n = src.getObjectByName(name); if (!n) return null; const g = new T.Group(), c = new T.Box3().setFromObject(n).getCenter(new T.Vector3()); n.removeFromParent(); n.position.sub(c); g.add(n); return g; };
    const front = hub('wheel'), rear = hub('wheelR') || front; view.add(src);
    if (front) for (let i = 0; i < 4; i++) { const steer = new T.Group(), spin = new T.Group(), side = i % 2 ? -1 : 1, w = (i > 1 ? rear : front).clone(true); w.rotation.y = side > 0 ? Math.PI : 0; spin.add(w); steer.add(spin); steer.position.set(side * (i > 1 ? S.halfTrackRear || S.halfTrack : S.halfTrack), S.wheel.radius, (i > 1 ? -1 : 1) * S.wheelbase / 2); view.add(steer); wheels.push({ steer, spin, front: i < 2 }); }
    for (const x of front ? cfg.axles || [] : []) for (const side of [1, -1]) { const steer = new T.Group(), spin = new T.Group(), w = (x.rear === false ? front : rear).clone(true); w.rotation.y = side > 0 ? Math.PI : 0; spin.add(w); steer.add(spin); steer.position.set(side * x.x, S.wheel.radius, x.z); view.add(steer); wheels.push({ steer, spin, front: x.rear === false }); } // lorries with more axles
    return { view, wheels, mats: [...mats.values()], free() { for (const m of mats.values()) m.dispose(); } }; // geometry is shared by all copies
  }
  /** What the owner changed in the garage: the plugin garage/ draws it on this copy. */
  function dressed(built, model, color, level) { if (built && color === '#ppx') { try { game.police.fleet.wear(built.view); } catch (e) { console.warn('multiplayer police', e); } return built; } if (!built || !color || color.length < 8 || !game.garage?.dress) return built; try { const undo = game.garage.dress({ view: built.view, wheels: built.wheels.map((w) => w.spin), model, code: color, level }), free = built.free; built.free = () => { undo?.(); free(); }; } catch (e) { console.warn('multiplayer garage', e); } return built; }
  /** The trailer of a lorry: nobody sends it, it follows the hitch here as it does in car/trailer.js. */
  function createTrailer(cfg, object) {
    const K = cfg.trailer, view = new T.Group(), free = [], spins = [], at = new T.Vector3(), pin = new T.Vector3(), q = new T.Quaternion(), e = new T.Euler(), W = K.shape; let x = 0, z = 0, set = false, roll = 0, r = 0.5; view.name = 'trailer'; view.visible = false; object.add(view);
    file(K.files[1].split('.')[0], 1).then((g) => {
      if (!g || !view.parent) return; const src = g.clone(true), mats = new Map(); src.traverse((o) => { if (o.isMesh) { let m = mats.get(o.material); if (!m) { mats.set(o.material, (m = o.material.clone())); free.push(m); } o.material = m; o.castShadow = o.receiveShadow = true; } });
      src.updateMatrixWorld(true); const n = src.getObjectByName('wheelR'); if (n) { const b = new T.Box3().setFromObject(n), c = b.getCenter(new T.Vector3()); r = (b.max.y - b.min.y) / 2; n.removeFromParent(); n.position.sub(c); for (const a of K.axles) for (const s of [1, -1]) { const h = new T.Group(), w = n.clone(true); h.add(w); w.rotation.y = s > 0 ? Math.PI : 0; h.position.set(a.x * s, r, a.z); spins.push(h); view.add(h); } }
      view.add(src); view.visible = true;
    });
    const me = { object: view, position: new T.Vector3(), heading: 0, fold: 0, size: { length: K.length + W.front + W.rear, width: W.width, height: W.height }, free() { for (const m of free) m.dispose(); },
      step(dt, heading, speed) {
        object.updateMatrixWorld(true); at.set(...K.hitch).applyMatrix4(object.matrixWorld); if (!set || Math.hypot(at.x - x, at.z - z) > K.length * 2) { set = true; x = at.x - Math.sin(heading) * K.length; z = at.z - Math.cos(heading) * K.length; }
        me.fold = clamp(wrap(Math.atan2(at.x - x, at.z - z) - heading), -1.4, 1.4); const yaw = (me.heading = heading + me.fold); x = at.x - Math.sin(yaw) * K.length; z = at.z - Math.cos(yaw) * K.length;
        const y = city.heightAt(x, z, at.y) || 0, pitch = clamp(Math.atan2(at.y - K.hitch[1] - y, K.length), -0.5, 0.5); e.set(-pitch, yaw, 0, 'YXZ'); view.quaternion.copy(object.quaternion).invert().multiply(q.setFromEuler(e)); view.position.set(...K.hitch).sub(pin.set(0, K.hitch[1], 0).applyQuaternion(view.quaternion));
        roll += speed * dt / r; for (const h of spins) h.rotation.x = roll; me.position.set(0, 0, -(K.length + W.rear - W.front) / 2).applyMatrix4(view.updateWorldMatrix(false, false) || view.matrixWorld);
      } }; return me;
  }
  function createGhostCar(id, model, color) {
    const cfg = CARS[model] || CARS.cobalt, S = cfg.spec, object = new T.Group(), views = [], asked = []; object.name = model; scene.add(object); let level = -1, roll = 0, pace = 0, dead = false, burnt = false, puff = 0, audio = null;
    const c = { object, position: object.position, velocity: new T.Vector3(), heading: 0, speed: 0, steer: 0, size: S.size, mass: S.mass, centre: S.bodyCentre || 0, seat: new T.Vector3(...cfg.seat), eye: new T.Vector3(...cfg.eye), wheel: cfg.wheel, health: 100, burning: false, wrecked: false, horn: false, braking: false, engine: false, remote: true, locked: true, onCrash: null, hitT: 0,
      setDoor() {}, applyImpulse() {}, shot: () => 'body', model, color, distance: 1e9 };
    if (cfg.bike) { // what character.js reads to sit a rider on it
      const v = (a) => new T.Vector3(...a), head = v(cfg.head), axis = new T.Vector3(0, Math.cos(S.rake), -Math.sin(S.rake)), now = { L: v([0, 0, 0]), R: v([0, 0, 0]) };
      Object.assign(c, { bike: true, rider: false, down: false, lifting: 0, standing: 1, lean: 0, axis, grips: { L: v(cfg.grips.L), R: v(cfg.grips.R) }, pegs: { L: v(cfg.pegs.L), R: v(cfg.pegs.R) }, pickUp() {}, gripsNow() { for (const k of ['L', 'R']) now[k].copy(c.grips[k]).sub(head).applyAxisAngle(axis, c.steer * S.steerLock).add(head); return now; } });
      if (cfg.pedal) { const feet = { L: v([0, 0, 0]), R: v([0, 0, 0]) }; Object.assign(c, { pedal: true, tiring: 0, crank: 0, pedalsNow: () => pedalsAt(cfg.crank, c.crank, feet) }); }
    }
    const tow = cfg.trailer && createTrailer(cfg, object); if (tow) c.trailer = tow;
    c.step = (dt) => {
      if (tow) tow.step(dt, c.heading, c.speed);
      const d = (c.distance = eye.distanceTo(object.position)); let want = LEVELS.length - 1; while (want > 0 && d < LEVELS[want][1] * (want <= level ? 1 : 0.9)) want--;
      if (!asked[want]) { asked[want] = true; file(CARS[model] ? model : 'cobalt', LEVELS[want][0]).then((g) => { if (g && !dead) { views[want] = dressed(buildCar(g, cfg, color), model, color, want); burnt = false; } }); if (want !== 1 && !views[1] && !asked[1]) { asked[1] = true; file(CARS[model] ? model : 'cobalt', 1).then((g) => { if (g && !dead) { views[1] = dressed(buildCar(g, cfg, color), model, color, 1); burnt = false; } }); } }
      const show = views[want] ? want : views[1] ? 1 : views.findIndex(Boolean); if (show >= 0 && show !== level) { if (views[level]) object.remove(views[level].view); object.add(views[show].view); level = show; }
      const v = views[level]; if (v) {
        if (v.bars) { v.bars.quaternion.setFromAxisAngle(c.axis, c.steer * S.steerLock); c.standing = clamp(1.6 - Math.abs(c.speed) / 1.5, 0, 1); c.lean = -Math.asin(clamp(tmp.set(1, 0, 0).applyQuaternion(object.quaternion).y, -1, 1)); }
        if (v.crank) { const u = Math.abs(c.speed); pace += (u - pace) * Math.min(1, dt * 3); if (u > 0.5 && u > pace - 0.4) c.crank = (c.crank + u * dt / S.wheel.radius / S.legs.ratio) % (Math.PI * 2); c.tiring = clamp((u - 7.4) / 2, 0, 1); v.crank.rotation.x = c.crank; } // nobody sends the pedals: they turn unless it slows down
        roll += c.speed * dt / S.wheel.radius; for (const w of v.wheels) { w.spin.rotation.x = roll; if (w.front) w.steer.rotation.y = c.steer * S.steerLock; }
        for (const m of v.mats) if (/^(tail|brake|lampsR)/.test(m.name)) m.emissiveIntensity = c.wrecked ? 0 : c.braking ? 2.4 : game.time === 'day' ? 0 : 0.5;
        if (c.wrecked !== burnt) { burnt = c.wrecked; if (burnt) for (const q of views) for (const m of q?.mats || []) { m.color.set('#0c0b0b'); m.roughness = 0.95; } else { for (const q of views) { if (q) object.remove(q.view); q?.free(); } views.length = asked.length = 0; level = -1; } } // repaired: start from clean copies
      }
      if (d < 180 && (c.burning || c.health < 40)) { puff += dt * (c.burning ? 34 : 7); while (puff > 1) { puff--; tmp.set(...cfg.hood).applyMatrix4(object.matrixWorld); const at = tmp.toArray(), vel = c.velocity.toArray(); if (c.burning && puff % 4 > 1) smoke().emit('fire', at, vel, 1); else smoke().emit('smoke', at, vel, c.burning ? 1 : 0.4); } }
      if (audio) sound();
    };
    // engine and horn of the closest cars; the engine speed is worked out from the road speed
    c.listen = (on) => { if (on === !!audio) return; if (on) { audio = new CarAudio({ base: root + 'car/', cylinders: cfg.cylinders, voice: cfg.voice, weight: S.mass, volume: 0.8 }); audio.mute(game.quiet); audio.start(); } else { audio.dispose(); audio = null; } };
    let rpm = 0, was = 0, muted = null; function sound() {
      if (muted !== game.quiet) { muted = game.quiet; audio.mute(muted); } if (!audio.ready) return; const v = Math.abs(c.speed), e = S.engine, cap = e ? e.redline : S.electric.topRpm, wheel = v / S.wheel.radius * 9.549 * S.finalDrive; let r = 0; for (const g of S.gears) { r = wheel * g; if (r < cap * 0.6) break; }
      const pull = clamp((v - was) * 6, 0, 1); was += (v - was) * 0.1; rpm += (Math.max(e ? e.idle : 0, r) - rpm) * 0.12; const run = c.engine && !c.wrecked;
      audio.update({ rpm: c.pedal ? 0 : rpm, load: run ? 0.15 + pull * 0.7 : 0, throttle: pull, on: run && !c.pedal ? 1 : 0, speed: v, gearHz: v * 24, skidF: 0, skidR: 0, slideF: 0, slideR: 0, loose: 0, roll: c.pedal ? 0.2 : 1, scrape: 0, inside: 0, fire: c.burning ? 0.6 : 0, steam: 0, horn: c.horn && !c.pedal ? 1 : 0, misfire: 0, flat: 0, wheelHz: v / (6.283 * S.wheel.radius), rim: 0, hissAir: 0 }, c.distance, 0);
    }
    c.dispose = () => { dead = true; c.listen(false); scene.remove(object); for (const v of views) v?.free(); tow?.free(); const i = game.cars.indexOf(c); if (i >= 0) game.cars.splice(i, 1); };
    game.cars.push(c); c.playerId = id; return c;
  }

  // ---------- the name above the head or the roof
  function tag(name) {
    const c = document.createElement('canvas'), g = c.getContext('2d'), font = '600 34px "Golos Text", system-ui, sans-serif'; g.font = font; c.width = Math.ceil(g.measureText(name).width) + 36; c.height = 54;
    g.font = font; g.fillStyle = 'rgba(18,60,140,.82)'; g.beginPath(); g.roundRect(0, 0, c.width, 54, 12); g.fill(); g.fillStyle = '#fff'; g.textBaseline = 'middle'; g.fillText(name, 18, 29);
    const map = new T.CanvasTexture(c); map.colorSpace = T.SRGBColorSpace; const s = new T.Sprite(new T.SpriteMaterial({ map, transparent: true, depthWrite: false, toneMapped: false })); s.renderOrder = 9; s.userData.ratio = c.width / 54; s.visible = false; scene.add(s); return s;
  }

  // ---------- one player
  function add(id, name) {
    const g = { id, name, look: look(id) || 'person', buf: [], offset: Infinity, heard: 0, person: null, car: null, sign: tag(name), x: 0, z: 0, ok: false, stuck: 0 };
    const who = known(g.look.replace('-', '')) ? g.look.replace('-', '') : 'person';
    const c = createCharacter({ THREE: T, GLTFLoader, clone, scene, city, base: root + 'character/', look: who, wear: wearOf(who, !g.look.endsWith('-')), gait: gaitOf(who), height: HEIGHT, lods: farLods(who, 40) });
    c.object.visible = false; c.remote = true; c.playerId = id; if (c.paces) Object.assign(c.paces, { run: 4.7, sprint: 8 }); // a player runs faster than street people
    g.person = c; people.push(c); c.ready.then(() => { g.ok = true; }, (e) => console.warn('multiplayer person', e)); list.set(id, g); return g;
  }
  function remove(id) { const g = list.get(id); if (!g) return; list.delete(id); people.splice(people.indexOf(g.person), 1); g.gone = true; g.person.ready.catch(() => {}).then(() => g.person.dispose()); g.car?.dispose(); scene.remove(g.sign); g.sign.material.map.dispose(); g.sign.material.dispose(); }
  function dress() { for (const g of [...list.values()]) if (g.look !== (look(g.id) || 'person')) remove(g.id); } // chose another person: comes back as them
  const rename = (id) => remove(id); // comes back with the next message, under the new name

  function receive([id, k, p, c, b, r], name, now) {
    const g = list.get(id) || add(id, name), last = g.buf.at(-1); if (last && k <= last.k) { if (last.k - k < 5000) return; g.buf.length = 0; g.offset = Infinity; } // a smaller clock: the page was reloaded
    g.heard = now; g.offset = Math.min(g.offset + 0.4, now - k); // follows the quickest messages, so uneven delivery does not show
    g.hand = b; g.ride = r ?? null; g.buf.push({ k, p, c }); if (g.buf.length > 24) g.buf.shift(); g.x = p[0]; g.z = p[2];
  }

  const qa = new T.Quaternion(), qb = new T.Quaternion();
  function sample(g, now) { // position between two messages; past the last one, go on for a moment
    const t = now - g.offset - DELAY, B = g.buf; let i = B.length - 1; while (i > 0 && B[i].k > t) i--; while (i > 0 && B.length > 2 && i > 1) { B.shift(); i--; }
    const a = B[i], b = B[i + 1]; if (!b) return { a, b: a, u: 0, on: clamp((t - a.k) / 1000, 0, 0.25), late: clamp((t - a.k) / 1000, 0, 60) }; const far = Math.hypot(b.p[0] - a.p[0], b.p[2] - a.p[2]) > 40; return { a: far ? b : a, b, u: far ? 1 : clamp((t - a.k) / (b.k - a.k), 0, 1), on: 0, late: far ? (t - b.k) / 1000 : 0 };
  }

  function stepCar(g, s, dt) {
    const A = s.a.c, B = s.b.c, lose = () => { const p = g.person; if (p.car === g.car && g.ok) p.revive(p.position.x, p.position.z, p.heading); g.car.unfit?.(); g.car.dispose(); g.car = null; }; if (!B) { if (g.car) lose(); return; }
    const police = B[1] === '#fbfbfa/ppx', color = police ? '#ppx' : B[1]; if (g.car && (g.car.model !== B[0] || g.car.color !== color)) lose(); if (!g.car) { g.car = createGhostCar(g.id, B[0], color); if (police) { g.car.police = true; game.police?.fleet?.fit(g.car); } }
    const c = g.car, from = A && A[0] === B[0] && Math.hypot(A[2] - B[2], A[4] - B[4]) < 40 ? A : B, u = s.u, o = c.object;
    qa.set(from[5], from[6], from[7], from[8]).normalize(); qb.set(B[5], B[6], B[7], B[8]).normalize(); o.quaternion.copy(qa).slerp(qb, u);
    c.velocity.set(lerp(from[9], B[9], u), lerp(from[10], B[10], u), lerp(from[11], B[11], u)); o.position.set(lerp(from[2], B[2], u) + c.velocity.x * s.on, lerp(from[3], B[3], u), lerp(from[4], B[4], u) + c.velocity.z * s.on); o.updateMatrixWorld();
    tmp.set(0, 0, 1).applyQuaternion(o.quaternion); c.heading = Math.atan2(tmp.x, tmp.z); c.speed = c.velocity.dot(tmp); c.steer = lerp(from[12], B[12], u); c.health = B[13]; const f = B[14]; c.burning = !!(f & 1); c.wrecked = !!(f & 2); c.horn = !!(f & 4); c.braking = !!(f & 8); c.engine = !!(f & 16); if (c.beacon) { c.siren = !!(f & 32); c.beacon(performance.now() / 1000, c.siren, game.time === 'day' ? 0 : game.time === 'evening' ? 0.5 : 1); }
    c.hitT = Math.max(0, c.hitT - dt); c.step(dt); if (c.size) game.city.knock?.(c); // lamps and trees its driver has broken fall here too
  }

  function stepPerson(g, s, dt) {
    const aims = g.hand?.length > 4; // somebody aiming walks
    const c = g.person, a = s.a.p, b = s.b.p, u = s.u, mode = MODES[b[5]], alive = !!(b[7] & 1), h = a[3] + wrap(b[3] - a[3]) * u, sp = lerp(a[4], b[4], u); if (!g.ok) return;
    const x0 = lerp(a[0], b[0], u) + Math.sin(h) * sp * s.on, y = lerp(a[1], b[1], u), z0 = lerp(a[2], b[2], u) + Math.cos(h) * sp * s.on, m = game.metro?.rider?.(c, x0, y, z0, DELAY / 1000 + 0.03 + s.late), x = m ? m.x : x0, z = m ? m.z : z0, set = () => { c.revive(x, z, h); c.position.y = y; };
    if (!c.object.visible) { c.object.visible = true; set(); }
    if (g.ride || c.riding) {
      const [owner, n] = g.ride || [], car = owner === undefined ? null : owner === mine() ? game.car : list.get(owner)?.car, r = c.riding, here = r && r.car === car && r.n === n - 1;
      if (alive && !c.alive) set(); if (r && (!here || (c.car && !game.cars.includes(c.car)))) { if (!g.ride && c.mode === 'ride' && mode === 'exit') c.leave(); else if (!(c.mode === 'exit' && !g.ride)) { if (!c.leave({ now: true })) set(); } }
      if (g.ride && car && c.alive) {
        if (c.car && !c.riding) { c.car = null; set(); } g.stuck = c.mode !== mode ? g.stuck + dt : 0;
        if (!c.riding && c.mode === 'move' && (mode === 'toCar' || mode === 'enter')) c.ride(car, n - 1);
        if (mode === 'ride' && c.mode !== 'ride' && (!c.riding || g.stuck > 3.2)) c.ride(car, n - 1, { now: true });
        if (mode === 'exit' && c.mode === 'ride' && !c.leave()) c.leave({ now: true });
      }
      if (c.riding) { if (!alive && c.alive) c.hurt(1000, 'torso'); else if (c.alive) c.health = Math.max(1, b[6]); if (g.hand) game.combat?.applyState?.(c, g.hand); c.step(dt, { x: 0, z: 0, gait: 'walk', jump: false }); c.updateDetail(game.camera); return; }
    }
    c.cars = g.car ? [g.car] : []; const inside = !g.ride && (mode === 'seat' || mode === 'enter' || mode === 'toCar'); g.stuck = inside && c.mode !== mode ? g.stuck + dt : 0;
    if (alive && !c.alive) set(); if (c.car && c.car !== g.car) { c.car = null; set(); }
    if (g.car && inside && c.alive) { if (c.mode === 'move' && mode !== 'seat') c.enter(g.car); else if (mode === 'seat' && c.mode !== 'seat' && (g.stuck > 3.2 || c.mode === 'move' || !g.car.engine)) { c.car = g.car; c.mode = 'seat'; } }
    else if (mode === 'exit') { if (c.mode === 'seat') c.exit(); }
    else if (!inside && c.car && c.mode !== 'exit') set();
    if (mode === 'ragdoll' && c.mode === 'move' && c.alive) c.knockDown(new T.Vector3(Math.sin(h) * sp, 0.5, Math.cos(h) * sp)); if (!alive && c.alive) c.hurt(1000, 'torso');
    if (mode === 'sit') { if (c.alive && !c.car && (c.mode !== 'sit' || Math.hypot(b[0] - c.position.x, b[2] - c.position.z) > 0.3)) c.sit?.({ x: b[0], y: b[1], z: b[2], heading: b[3], reach: 0.8 }); } // at the xontaxta after coming back to life
    else if (c.mode === 'sit') { if (Math.hypot(x - c.position.x, z - c.position.z) > 3) set(); else c.rise(); }
    if (c.alive) c.health = Math.max(1, b[6]); c.stamina = 100;
    const ex = x - c.position.x, ez = z - c.position.z, walk = c.mode === 'move';
    if (walk && Math.hypot(ex, ez) > 3) { c.position.x = x; c.position.z = z; c.position.y = y; }
    const vx = Math.sin(h) * sp + ex * 1.5, vz = Math.cos(h) * sp + ez * 1.5, v = Math.hypot(vx, vz), go = walk && v > 0.25 ? Math.min(1, v / (aims ? 1.4 : c.paces?.sprint || 6)) / v : 0;
    if (g.hand) game.combat?.applyState?.(c, g.hand);
    c.step(dt, { x: vx * go, z: vz * go, gait: aims ? 'walk' : 'sprint', jump: walk && !!(b[7] & 2) && c.grounded });
    if (c.mode === 'move') { if (y > (city.heightAt?.(x, z, y) ?? 0) + 3) { c.position.y = y; c.vy = 0; } // under a parachute, not simply falling
      const k = Math.min(1, dt * 7); c.position.x += (x - c.position.x) * k; c.position.z += (z - c.position.z) * k; if (c.grounded && Math.abs(y - c.position.y) > 0.6) c.position.y = y; if (!go && !aims) c.heading += wrap(h - c.heading) * k; }
    c.updateDetail(game.camera);
  }

  let before = 0;
  function step(dt, now) {
    if (now - before > 700 && before) for (const g of list.values()) g.heard += now - before; // this page stood still, not the others
    before = now;
    game.camera.getWorldPosition(eye);
    for (const g of [...list.values()]) {
      if (now - g.heard > GONE) { remove(g.id); continue; } g.now = sample(g, now); stepCar(g, g.now, dt); }
    for (const g of list.values()) { stepPerson(g, g.now, dt); // after all cars: some sit in another player's
      const p = g.person, at = g.car && p.car === g.car ? g.car.position : p.position, up = p.riding ? (p.car?.size?.height || 1.5) + 0.75 + p.riding.n * 0.35 : 2.05, d = eye.distanceTo(at), S = g.sign; S.visible = g.ok && d < 130 && game.modes?.shows?.(g.id) !== false; if (S.visible) { const size = clamp(d * 0.028, 0.16, 2.2); S.position.set(at.x, at.y + (at === p.position ? up : g.car.size.height + 0.45) + size / 2, at.z); S.scale.set(size * S.userData.ratio, size, 1); S.material.opacity = clamp((130 - d) / 30, 0, 1); }
    }
    const cars = [...list.values()].map((g) => g.car).filter(Boolean).sort((a, b) => a.distance - b.distance); cars.forEach((c, i) => c.listen(i < 2 && c.distance < 80 && (c.engine || c.burning)));
    fx?.update(dt);
  }
  return { list, people, makeCar: createGhostCar, step, receive, remove, rename, dress, dispose() { for (const id of [...list.keys()]) remove(id); fx?.dispose(); } };
}
