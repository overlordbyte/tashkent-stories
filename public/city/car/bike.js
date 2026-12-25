import { BikePhysics, CALM, CHIGIRTKA, JAWA } from './bike-physics.js';
import { CATALOG } from './catalog.js';
import { Blow, WEAK } from './physics.js';
import { CarAudio } from './audio.js';
import { createEffects } from './effects.js';
import { postsOf } from './posts.js';
import { lightRig } from './lights.js';
import { createPedalSounds, pedalsAt } from './pedal.js';
import { createWeld, geometry, join, plain, shadowFrom, solidMaterial, unpack } from './weld.js';

const HERE = new URL('.', import.meta.url).href, clamp = (v, a, b) => (v < a ? a : v > b ? b : v), R = (a = 1) => (Math.random() * 2 - 1) * a;
export const BIKES = {
  jawa: { files: ['jawa.lod0.glb', 'jawa.lod1.glb'], spec: JAWA, bike: true, seat: [0, .80, -.26], eye: [0, 1.47, -.24], hood: [0, 1.16, .30], grips: { L: [.29, 1.04, .243], R: [-.29, 1.04, .243] }, pegs: { L: [.21, .30, -.15], R: [-.21, .30, -.15] }, head: [0, .855, .368], pivots: { body: [0, 0, 0], steer: [0, .855, .368], fork: [0, .855, .368], swing: [0, .375, -.302], wheelF: [0, .312, .686], wheelR: [0, .312, -.687] }, exhaust: [[.15, .23, -.34], [-.15, .23, -.34]],
    cylinders: 2, voice: { stroke: 2, tone: 1.35, rough: 1.7, horn: [440, 440] }, name: 'JAWA', credit: 'Motorcycle Custom Bike "JAWA", kreems (Sketchfab), CC BY 4.0' },
  // a bicycle, drawn by scripts/velosiped.mjs. crank: the axle of the pedals, the length of the arms and how far out the feet stand
  chigirtka: { type: 'velosiped', files: ['chigirtka.lod0.glb', 'chigirtka.lod1.glb'], spec: CHIGIRTKA, bike: true, pedal: true, seat: [0, .90, -.29], eye: [0, 1.60, -.10], hood: [0, 1.22, .28], grips: { L: [.275, .985, .149], R: [-.275, .985, .149] }, pegs: { L: [.14, .29, -.09], R: [-.14, .29, -.09] }, crank: { at: [0, .29, -.09], arm: .17, x: .14 }, head: [0, .72, .335], pivots: { body: [0, 0, 0], steer: [0, .72, .335], fork: [0, .72, .335], swing: [0, .34, -.09], wheelF: [0, .34, .53], wheelR: [0, .34, -.53], crank: [0, .29, -.09] }, exhaust: [],
    cylinders: 1, voice: {}, name: 'Chigirtka 28', credit: 'Velosiped „Chigirtka“, oʻzimizniki' },
};

/** A motorcycle, or a bicycle (pedal: true, with pedalsNow() and tiring, how hard the legs work), with the same calls as createCar, plus rider, lean, grips, pegs, gripsNow(), standing, down, pickUp() and onThrow(velocity). */
export function createBike({ THREE, scene, city, world = city, model = 'jawa', GLTFLoader, carBase = HERE, sound = true, camera = null, color = null, effects = null, light = false }) {
  const cfg = BIKES[model] || CATALOG[model], V3 = THREE.Vector3, vec = (a) => new V3(...a);
  const roadKind = (x, z, y) => { const r = world.roadAt?.(x, z, y); return !r || (r.rank >= 0 && r.dist < r.width / 2 + .4) ? 'asphalt' : r.rank >= 0 && r.dist < r.width / 2 + 5 ? 'paving' : 'grass'; };
  const posts = postsOf(world, THREE, scene);
  const phys = new BikePhysics({ heightAt: (x, z, y) => world.heightAt(x, z, y), collide: world.collide && ((x, z, r, y) => posts?.hit(x, z, r, y) || world.collide(x, z, r, y)), surfaceAt: world.surfaceAt ? (x, z, y) => world.surfaceAt(x, z, y) : roadKind }, cfg.spec), spec = phys.spec, S = spec.size;
  const audio = sound ? new CarAudio({ base: carBase, cylinders: cfg.cylinders, voice: { top: cfg.spec.engine.redline, ...cfg.voice }, weight: spec.mass }) : null, fx = effects || createEffects({ THREE, scene }), rig = lightRig(THREE, scene), chain = cfg.pedal && audio ? createPedalSounds(audio) : null;
  const object = new THREE.Group(); object.name = model; scene.add(object);
  let parts = {}, mats = {}, clock = 0, crashT = -9, lastBig = 0, lamps = false, burn = 0, bent = 0, lift = null, weld = null, posed = null, rest = 0;
  const prevHit = [0, 0], acc = {}, every = (k, rate, dt, f) => { acc[k] = (acc[k] || 0) + rate * dt; while (acc[k] >= 1) { acc[k]--; f(); } };
  const grips = { L: vec(cfg.grips.L), R: vec(cfg.grips.R) }, pegs = { L: vec(cfg.pegs.L), R: vec(cfg.pegs.R) }, HEAD = vec(cfg.head), AXIS = new V3(0, Math.cos(spec.rake), -Math.sin(spec.rake)), now = { L: new V3(), R: new V3() }, feet = { L: new V3(), R: new V3() };

  const me = {
    bike: true, pedal: !!cfg.pedal, object, physics: phys, audio, effects: fx, position: object.position, velocity: new V3(), heading: 0, speed: 0, steer: 0, throttle: 0, size: S, seat: vec(cfg.seat), eye: vec(cfg.eye), hood: vec(cfg.hood), wheel: null, centre: 0, grips, pegs, name: cfg.name, credit: cfg.credit, electric: false, redline: spec.engine.redline, cabin: true, tiring: 0,
    model, armor: 0, health: 100, burning: false, wrecked: false, camera, onCrash: null, onThrow: null, onExplode: null, step, reset, repair, pickUp, applyImpulse, explode, dispose, shot,
    launch: (v) => { phys.launch(v); me.velocity.set(...phys.v); me.speed = phys.speed; }, puncture: (i, s) => phys.puncture(i > 1 ? 1 : i, s), damage: (sev) => hurt(sev), lights: (on) => { lamps = !!on; }, start: () => audio?.start(),
    get mass() { return phys.spec.mass; }, get rider() { return phys.rider; }, set rider(v) { if (v && lift) { lift.t = 1; hoist(0); } phys.rider = v; }, get lean() { return phys.lean; }, get standing() { return phys.foot; }, get down() { return phys.fallen || !!lift; }, get lifting() { return lift ? lift.t : 0; }, get flipped() { return phys.fallen; }, get flats() { return phys.wheels.map((w) => w.flat); },
    pedalsNow: cfg.pedal ? () => pedalsAt(cfg.crank, phys.crank, feet) : null,
    gripsNow() { for (const k of ['L', 'R']) now[k].copy(grips[k]).sub(HEAD).applyAxisAngle(AXIS, phys.steerAngle).add(HEAD); return now; },
  };

  // Plain materials become one mesh per part; a motorcycle that stands is drawn as one piece (weld.js).
  const CASTS = (k) => !/red|yellow|tailL|head|x_/.test(k);
  function build(root) {
    weld?.dispose(); object.traverse((o) => { if (o.isMesh && o.parent.name === 'loose') o.geometry.dispose(); }); for (const g of [...object.children]) object.remove(g); parts = {}; mats = {}; posed = null; const all = [], M = new THREE.Matrix4(); root.updateMatrixWorld(true);
    for (const name of ['body', 'steer', 'fork', 'swing', 'wheelF', 'wheelR', ...(cfg.pedal ? ['crank'] : [])]) {
      const g = parts[name] = new THREE.Group(), loose = new THREE.Group(), by = new Map(), home = g.userData.home = vec(cfg.pivots[name]); g.name = name; loose.name = 'loose'; g.position.copy(home); g.add(loose); M.makeTranslation(-home.x, -home.y, -home.z);
      root.getObjectByName(name)?.traverse((o) => { if (!o.isMesh) return; const q = unpack(THREE, o, o.matrixWorld.clone().premultiply(M)), k = plain(o.material) ? 'solid' : q.k; if (!by.has(k)) by.set(k, []); by.get(k).push(q); });
      for (const [k, l] of by) {
        const solid = k === 'solid', j = join(THREE, l, { solid, casts: CASTS }), m = mats[k] ??= solid ? solidMaterial(THREE) : l[0].material.clone(), o = new THREE.Mesh(geometry(THREE, j), m); if (k === 'tailL') m.emissive = new THREE.Color('#ff1503'), m.emissiveIntensity = 0; if (k === 'head') m.emissive = new THREE.Color('#fff2d8'), m.emissiveIntensity = 0;
        m.userData.base ??= m.color.clone(); m.userData.rough ??= m.roughness; shadowFrom(o, j.cast); o.receiveShadow = true; o.userData.k = k; loose.add(o); all.push([o, k, j.cast < j.ix.length ? j.cast : Infinity]);
      }
    }
    object.add(parts.body, parts.steer, parts.swing, parts.wheelR); if (parts.crank) object.add(parts.crank); parts.steer.add(parts.fork, parts.wheelF); parts.fork.position.set(0, 0, 0); parts.wheelF.userData.at = parts.wheelF.position.clone().sub(HEAD); parts.wheelF.position.copy(parts.wheelF.userData.at);
    weld = createWeld(THREE, object, mats, [0, S.height / 2, 0, S.length / 2 + .6]); for (const w of all) weld.add('all', ...w); weld.build(); weld.live('all', true); weld.step(); if (color) { mats.paint?.color.set(color); mats.paint?.userData.base.set(color); } wreck();
  }
  function park(dt) { // one piece only while nothing turns; one that has just been put down is taken as standing
    if (!weld) return; const now = pose(), like = posed && now.every((v, i) => Math.abs(v - posed[i]) < .002);
    if (!like) { posed = now; rest = 0; weld.live('all', true); } else if (weld.isLive('all') && (rest += dt) > 1.5) weld.bake('all'); weld.step();
  }
  const pose = () => [phys.wheels[0].y, phys.wheels[1].y, phys.wheels[0].angle * .5, phys.wheels[1].angle * .5, (phys.steerAngle || 0) * .08, bent, phys.crank];
  me.ready = (async () => {
    const L = GLTFLoader || (await import('three/addons/loaders/GLTFLoader.js')).GLTFLoader, loader = new L(); build((await loader.loadAsync(carBase + cfg.files[1])).scene); place();
    me.full = () => (me.detail ??= loader.loadAsync(carBase + cfg.files[0]).then((g) => { build(g.scene); place(); me.onBuild?.(); }).catch((e) => console.warn('bike detail', e.message))); if (!light) me.full(); // light: only the small model, until full() is called
  })();

  // ---- damage: scratches and a twisted front end, then smoke, fire and a small explosion
  const blow = new Blow(); let fierce = 0;
  const FRAME = 40; // nothing on a bicycle burns: a bent one still goes
  function hurt(sev, dv = .6 + 11 * sev) { if (sev < .05) return; if (cfg.pedal) { me.health = Math.max(FRAME, me.health - blow.hit(dv, clock)); bent = clamp(bent + R(.08) * sev, -.1, .1); return; } const was = me.health; me.health = Math.max(me.wrecked ? 0 : 1, was - blow.hit(dv, clock) * 1.5 * (1 - me.armor)); if (blow.dv > 42 || (was < WEAK.fire && blow.dv > 20)) ignite(clamp((blow.dv - 20) / 30, 0, 1)); bent = clamp(bent + R(.08) * sev, -.1, .1); if (sev > .7) phys.wheels[0].drag = Math.min(.3, phys.wheels[0].drag + sev * .08); tire(); }
  function tire() { phys.enginePower = clamp(.7 + me.health / 100, .7, 1); phys.misfire = me.health < WEAK.misfire ? (WEAK.misfire - me.health) / 130 : 0; }
  function ignite(f) { if (cfg.pedal || me.burning || me.wrecked) return; me.burning = true; burn = 0; fierce = f; }
  function wreck() { for (const [k, m] of Object.entries(mats)) { if (me.wrecked) { m.color.set(k === 'chrome' || k === 'metal' ? '#2a2521' : '#0c0b0b'); m.roughness = .95; } else { m.color.copy(m.userData.base); m.roughness = m.userData.rough; } if ('clearcoat' in m) m.clearcoat = me.wrecked ? 0 : k.startsWith('paint') ? m.userData.coat ?? 1 : 0; } }
  function explode() { if (me.wrecked) return; if (cfg.pedal) { throwRider(4); lift = null; me.health = FRAME; phys.kick([R(30), spec.mass * 5, R(30)], phys.dir(R(.2), 0, R(.4))); return; } lift = null; throwRider(4); me.wrecked = me.burning = true; me.health = 0; burn = 0; phys.engineOn = false; phys.kick([R(200), spec.mass * 4.5, R(200)], phys.dir(R(.2), 0, R(.4))); audio?.play('boom', 1.1, { rate: 1.2 }); const p = object.position; for (let i = 0; i < 30; i++) { fx.emit('fire', [p.x + R(.6), p.y + .4 + Math.random(), p.z + R(.6)], [R(6), 0, R(6)], 2.2); if (i % 2) fx.emit('smoke', [p.x + R(.7), p.y + .8, p.z + R(.7)], [R(5), 0, R(5)], 1); } wreck(); me.onExplode?.(object.position); }
  /** A bullet: point and direction in world space, hit mesh if known. Returns what it did. */
  function shot({ point, joules = 500 }) { for (let i = 0; i < 2; i++) { const w = phys.wheels[i]; if (Math.hypot(point.x - w.px, point.y - w.py - spec.wheel.radius, point.z - w.pz) < spec.wheel.radius + .05) { phys.puncture(i, .8); return 'tyre'; } } me.health = Math.max(cfg.pedal ? FRAME : me.burning ? 1 : 0, me.health - 1.8 * (1 - me.armor) * joules / 500); audio?.play('soft', .25, { rate: 1.8 }); tire(); if (me.health <= 0) ignite(.4); return 'body'; }
  function throwRider(extra = 0) { if (!phys.rider) return; const v = new V3(...phys.v), up = phys.dir(0, 1, 0); v.addScaledVector(new V3(...up), extra * .5); v.y += extra * .35; phys.rider = false; phys.park = 0; me.onThrow?.(v); }
  function applyImpulse(j, at) { lift = null; const r = at ? [at.x - phys.p[0], at.y - phys.p[1], at.z - phys.p[2]] : [0, 0, 0], l = j.length(); phys.kick([j.x, j.y, j.z], r); if (l > 60) audio?.play('thump', Math.min(1, l / 400)); if (l > 700) { hurt(Math.min(.8, l / 2200), l / spec.mass); throwRider(1); } }
  // Raise the bike over some seconds, turning about its tyres. Damage and flat tyres stay as they are.
  function pickUp(seconds = 0) {
    if (lift || me.wrecked) return; const from = new THREE.Quaternion(...phys.q), [x, y, z] = phys.origin(), keep = phys.wheels.map(({ flat, rim, leak, wear, toe, drag }) => ({ flat, rim, leak, wear, toe, drag })), bars = phys.steerAngle;
    phys.reset(x, z, phys.heading, y + .4); phys.wheels.forEach((w, i) => Object.assign(w, keep[i])); tire();
    if (seconds > 0) { lift = { t: 0, seconds, from, to: new THREE.Quaternion(...phys.q), y0: y, y1: phys.origin()[1], x, z, bars }; hoist(0); } place();
  }
  function hoist(dt) {
    lift.t = Math.min(1, lift.t + dt / lift.seconds); const k = lift.t * lift.t * (3 - 2 * lift.t), q = new THREE.Quaternion().slerpQuaternions(lift.from, lift.to, k), y = lift.y0 + (lift.y1 - lift.y0) * k;
    phys.q = q.toArray(); phys.toMatrix(); phys.v = [0, 0, 0]; phys.w = [0, 0, 0]; phys.steerAngle = lift.bars * (1 - k); const c = phys.dir(...phys.cg); phys.p = [lift.x + c[0], y + c[1], lift.z + c[2]]; phys.sample(); if (lift.t >= 1) lift = null;
  }
  function repair() { me.health = 100; me.burning = me.wrecked = false; bent = 0; phys.enginePower = 1; phys.misfire = 0; phys.engineOn = true; for (const w of phys.wheels) Object.assign(w, { flat: 0, rim: 0, leak: 0, wear: 0, toe: 0, drag: 0 }); wreck(); }
  function reset(x, z, heading = 0, y) { lift = null; repair(); phys.reset(x, z, heading, y); me.velocity.set(0, 0, 0); me.speed = 0; me.heading = heading; posed = pose(); rest = 2; place(); }

  // ---- frame
  let before = [0, 0, 0];
  function events() {
    for (const e of phys.events) {
      if (e.type === 'impact') {
        const sev = e.ground ? clamp((e.speed - 2) / 12, 0, 1) : clamp((e.dv - .6) / 11, 0, 1.3), w = vec(e.point).applyMatrix4(object.matrixWorld), v = me.velocity.toArray();
        if (e.speed > 1 && clock - crashT > .09) { crashT = clock; audio?.crash(clamp(e.speed / 20, .03, .8)); } if (sev > .02) { hurt(sev * (e.ground ? .5 : 1), e.ground ? e.speed * .4 : e.dv); for (let i = 0; i < Math.min(24, sev * 50); i++) { fx.emit('spark', w.toArray(), v, phys.dir(...e.dir)); if (i % 3 === 0) fx.emit('chip', w.toArray(), v, .03); } }
        if (sev > .05) me.onCrash?.(e.ground ? e.speed * .5 : e.dv, vec(e.dir)); lastBig = Math.max(lastBig, sev);
        if (!e.ground && e.dv > 5.5) { const keep = [...phys.v]; phys.v = before.map((b, i) => b * .75 + keep[i] * .25); const f = me.onThrow || phys.rider; if (f) throwRider(2.2); phys.v = keep; } // the bike stops, the rider does not
      } else if (e.type === 'down') { throwRider(.4); audio?.play('soft', .5); } else if (e.type === 'puncture') { if (e.burst) audio?.play('thump', 1, { rate: 2.1 }); } else if (e.type === 'pinch') phys.puncture(e.wheel, 5);
    }
    phys.events.length = 0;
  }
  me.wheelAt = (i, out = new V3()) => { const w = phys.wheels[i]; const c = phys.dir(0, w.rest + w.y, w.z); return out.set(phys.p[0] + c[0], phys.p[1] + c[1], phys.p[2] + c[2]); }; me.wheelRadius = spec.wheel.radius;
  const o3 = [0, 0, 0], M4 = new THREE.Matrix4();
  function place(dt = 0) {
    const Q = phys.R; phys.origin(o3); object.position.set(...o3); M4.set(Q[0], Q[1], Q[2], 0, Q[3], Q[4], Q[5], 0, Q[6], Q[7], Q[8], 0, 0, 0, 0, 1); object.quaternion.setFromRotationMatrix(M4);
    if (parts.steer) {
      const [F, B] = phys.wheels, f = clamp(F.y, -.06, .10), b = clamp(B.y, -.06, .10); parts.steer.quaternion.setFromAxisAngle(AXIS, phys.steerAngle + bent);
      parts.fork.position.copy(AXIS).multiplyScalar(f * .9); parts.wheelF.position.copy(parts.wheelF.userData.at).addScaledVector(AXIS, f * .9); parts.wheelF.rotation.x = F.angle;
      const sw = parts.swing.userData.home, a = b / Math.abs(parts.wheelR.userData.home.z - sw.z); parts.swing.rotation.x = a; parts.wheelR.position.copy(parts.wheelR.userData.home); parts.wheelR.position.y += b; parts.wheelR.rotation.x = B.angle; if (parts.crank) parts.crank.rotation.x = phys.crank;
    } object.updateMatrixWorld(); park(dt);
  }
  const CP = new V3();
  function step(dt, input = {}) {
    dt = Math.min(dt, .1); clock += dt; posts?.step(dt, me); before = [...phys.v]; const dead = me.wrecked || !phys.rider || phys.fallen, quietEngine = phys.fallen || !phys.rider && Math.abs(phys.speed) < .5; if (lift) hoist(dt); else phys.step(dt, dead ? {} : cfg.pedal ? { ...input, throttle: (input.throttle || 0) * (input.sprint ? 1 : CALM) } : input); me.tiring = !cfg.pedal || dead ? 0 : clamp((phys.throttle - CALM - .03) / .3, 0, 1); phys.engineOn = !me.wrecked && !quietEngine && !cfg.pedal; place(dt); events();
    const v = phys.speed, av = Math.abs(v), W = phys.wheels, vel = me.velocity.set(...phys.v), va = vel.toArray(), sp = vel.length(); me.speed = v; me.heading = phys.heading; me.steer = phys.steerAngle / spec.steerLock; me.throttle = phys.throttle;
    W.forEach((w, i) => { if (w.hit > .12 && w.hit > prevHit[i] + .1) audio?.play('thump', clamp(w.hit, .1, .8), { rate: 1.3 }); prevHit[i] = w.hit; });
    if (mats.tailL) mats.tailL.emissiveIntensity = me.wrecked ? 0 : phys.brake > .03 ? 3 : lamps ? .8 : 0; if (mats.head) mats.head.emissiveIntensity = lamps && !me.wrecked ? cfg.pedal ? 1.6 : 3 : 0;
    const near = me.camera ? me.camera.getWorldPosition(CP).distanceTo(object.position) : 6; if (!cfg.pedal) rig.beam(me, lamps && !me.wrecked, near, object, cfg.lamp || [0, .87, .70], [0, .1, 16], 130);
    let rim = 0, leak = 0; const skid = [0, 0], slide = [0, 0], loose = W.reduce((n, w) => n + (w.contact && /dirt|grass/.test(w.surface) ? .5 : 0), 0);
    W.forEach((w, i) => {
      const dirt = /dirt|grass/.test(w.surface), s = w.contact ? clamp((w.slip - .95) * 1.4, 0, 1) * clamp((w.slipSpeed - .7) / 3, 0, 1) : 0, p = [w.px, w.py, w.pz]; skid[i] = s; slide[i] = w.slipSpeed; if (w.leak && w.flat < .97) leak = Math.max(leak, (1 - w.flat) * Math.min(1, w.leak * 3));
      fx.mark(i + object.id * 8, w.px, w.py, w.pz, phys.R[0], phys.R[6], w.rim ? .02 : .045, dirt ? Math.min(.45, av * .05) * (w.contact ? 1 : 0) : s * .7, dirt);
      if (!dirt && s > .25) every('t' + i, s * 22, dt, () => fx.emit('tyre', p, va, s * .7)); if (dirt && w.contact && av > 4) every('d' + i, Math.min(20, av), dt, () => fx.emit('dust', p, va, clamp(av / 22 + w.slipSpeed / 10, 0, 1))); if (w.rim && w.contact && av > 2) { rim = Math.max(rim, clamp(av / 14, 0, .8)); every('r' + i, av * 3, dt, () => fx.emit('spark', p, va, [R(.5), 1, R(.5)])); }
    });
    // blue two-stroke haze
    if (cfg.voice?.stroke === 2 && phys.engineOn && phys.rpm > 300) cfg.exhaust.forEach((q, i) => every('x' + i, 3 + 11 * phys.throttle, dt, () => fx.emit('haze', vec(q).applyMatrix4(object.matrixWorld).toArray(), phys.dir(0, .05, -1.6).map((a, j) => a + va[j] * .75), .35 + phys.throttle * .65)));
    const hot = vec([0, .5, .05]).applyMatrix4(object.matrixWorld).toArray(); if (!me.wrecked && me.health < WEAK.smoke) every('k', 3 + (WEAK.smoke - me.health) * .7, dt, () => fx.emit('smoke', hot, va, clamp((WEAK.smoke + 2 - me.health) / 17, .1, 1)));
    let fire = 0; if (me.burning) { burn += dt * (me.wrecked ? 1 : .4 + fierce * .6); fire = me.wrecked ? clamp(1 - (burn - 11) / 7, 0, 1) : clamp(.12 + burn / 12, .12, 1); every('f', fire * 34, dt, () => fx.emit('fire', [hot[0] + R(.3), hot[1] + R(.2), hot[2] + R(.4)], va, .5 + fire * .4)); every('fs', 5 + fire * 6, dt, () => fx.emit('smoke', [hot[0], hot[1] + .4, hot[2]], va, 1)); if (!me.wrecked) { me.health = Math.max(0, me.health - dt * .8 * (1 - me.armor)); if (burn > 14) explode(); } else if (fire === 0) me.burning = false; }
    rig.fire(me, fire * .7, near, object.position, 1.1, clock);
    if (phys.scrape > .12) every('sc', phys.scrape * 50, dt, () => fx.emit('spark', vec([phys.lean > 0 ? .25 : -.25, .3, R(.5)]).applyMatrix4(object.matrixWorld).toArray(), va, [R(1), .3, R(1)]));
    if (!effects) fx.update(dt);
    if (audio?.ready) audio.update({ rpm: phys.engineOn ? phys.rpm : 0, load: phys.engineLoad, throttle: phys.throttle, on: phys.engineOn ? 1 : 0, speed: sp, gearHz: av * 30, skidF: skid[0] * .8, skidR: skid[1] * .8, slideF: slide[0], slideR: slide[1], loose, roll: phys.grounded / 4 * (cfg.pedal ? .16 : .6), scrape: phys.scrape > .05 ? phys.scrape : 0, inside: 0, fire: fire * .7, steam: 0, horn: input.horn && !dead && !cfg.pedal ? 1 : 0, misfire: phys.misfire || 0, flat: Math.max(...W.map((w) => (w.rim ? 0 : w.flat * w.flat))) * Math.min(1, av / 8), wheelHz: av / (Math.PI * 2 * spec.wheel.radius), rim, hissAir: leak, wind: cfg.pedal ? .7 : me.inside ? 1.8 : 1.2 }, near, 0); chain?.step({ speed: phys.grounded ? av : 0, turns: phys.throttle > .02, ring: input.horn && !dead });
    lastBig *= Math.exp(-dt * 4); me.jolt = lastBig; me.shake = lastBig + phys.scrape * .1 + (av > 5 ? W.reduce((n, w) => n + w.hit, 0) * .06 : 0);
  }
  function dispose() { rig.drop(me); audio?.dispose(); scene.remove(object); weld?.dispose(); object.traverse((o) => o.geometry?.dispose()); if (!effects) fx.dispose(); }
  return me;
}
