import { CarPhysics, COBALT, TICO, NEXIA, CHAZOR, BUS, Blow, FIRE_BLOW, WEAK } from './physics.js';
import { CarAudio } from './audio.js';
import { postsOf } from './posts.js';
import { createEffects } from './effects.js';
import { createBike, BIKES } from './bike.js';
import { lightRig } from './lights.js';
import { Trailer } from './trailer.js';
import { CATALOG } from './catalog.js';
import { follow } from './door.js';
import { createWeld, geometry, join, plain, shadowFrom, solidMaterial, unpack } from './weld.js';

const HERE = new URL('.', import.meta.url).href;
export const CARS = {
  cobalt: { files: ['cobalt.lod0.glb', 'cobalt.lod1.glb'], spec: COBALT, seat: [.33, .47, -.12], eye: [.33, 1.13, -.02], steerTilt: .42, wheel: { x: .286, y: .797, z: .657, r: .188 }, hood: [0, 1.24, .92], bay: true, cylinders: 4, name: 'Chevrolet Cobalt', credit: 'Chevrolet Cobalt LTZ, uzb_rx7 (Sketchfab), CC BY 4.0' },
  tico: { files: ['tico.lod0.glb', 'tico.lod1.glb'], spec: TICO, seat: [.30, .41, -.14], eye: [.30, 1.03, -.08], steerTilt: .42, wheel: { x: .30, y: .75, z: .36, r: .175 }, hood: [0, 1.10, .72], fit: { floor: [.24, 1.12, -.95, .72], seats: [[.30, .41, -.14], [-.30, .41, -.14], [.27, .43, -.80], [-.27, .43, -.80]], dash: [1.10, .80, .62] }, cylinders: 3, voice: { tone: 1.28, rough: 1.25, horn: [455, 455] }, name: 'Daewoo Tico', credit: 'Daewoo Tico, Jamshidbek (Sketchfab), CC BY 4.0' },
  nexia: { files: ['nexia.lod0.glb', 'nexia.lod1.glb'], spec: NEXIA, seat: [.34, .44, -.12], eye: [.34, 1.08, -.04], steerTilt: .42, wheel: { x: .34, y: .76, z: .55, r: .19 }, hood: [0, 1.16, .80], cylinders: 4, voice: { tone: .93, rough: 1.35, horn: [398, 500] }, name: 'Daewoo Nexia 2', credit: 'Daewoo Nexia 2, Q.SARDOR (Sketchfab), CC BY 4.0' },
  // Non-commercial licence: delete this line and chazor.*.glb if the game ever earns money.
  chazor: { files: ['chazor.lod0.glb', 'chazor.lod1.glb'], spec: CHAZOR, seat: [.37, .57, .06], eye: [.37, 1.19, .08], steerTilt: .42, wheel: { x: .37, y: .91, z: .56, r: .17 }, hood: [0, 1.32, 1.02], cylinders: 0, voice: { whine: 1, horn: [430, 540] }, name: 'BYD Chazor', credit: 'BYD Seal 5, Ddiaz Design (Sketchfab), CC BY-NC-SA 4.0' },
  bus: { files: ['bus.lod0.glb', 'bus.lod1.glb'], spec: BUS, seat: [.62, 1.17, 4.92], eye: [.62, 1.86, 5.0], steerTilt: .95, wheel: { x: .62, y: 1.44, z: 5.50, r: .23 }, fit: { seats: [[.62, 1.17, 4.92, .69]] }, hood: [0, 2.0, 6.5], fire: [0, 1.5, -6.3], lampY: .8, cylinders: 0, voice: { whine: .62, horn: [310, 392], air: 1 }, name: 'BYD avtobus', credit: 'Ônibus elétrico Torino BYD, lael.eugenio (Sketchfab), CC BY 4.0' },
  ...BIKES, ...CATALOG,
};
const TAILS = ['tailL', 'tailR', 'lampsR'];
const clamp = (v, a, b) => (v < a ? a : v > b ? b : v), R = (a = 1) => (Math.random() * 2 - 1) * a;

/**
 * A drivable car. world needs heightAt, collide and (optional) roadAt or surfaceAt, as in the city module.
 * step(dt, {throttle, brake, steer, handbrake, horn}); position, heading, speed, object as agreed with the map.
 */
export function createCar({ THREE, scene, city, world = city, model = 'cobalt', GLTFLoader, carBase = HERE, sound = true, camera = null, color = null, effects = null, light = false }) {
  if (CARS[model].bike) return createBike(arguments[0]);
  const cfg = CARS[model], spec = cfg.spec, S = spec.size, V3 = THREE.Vector3, mid = spec.bodyCentre || 0, half = S.length / 2, lk = spec.mass / 1180, tall = S.height / 1.52, fireAt = cfg.fire || [0, .88 * Math.min(1.1, tall), mid + half - .665];
  const roadKind = (x, z, y) => { const r = world.roadAt?.(x, z, y); return !r || (r.rank >= 0 && r.dist < r.width / 2 + .4) ? 'asphalt' : r.rank >= 0 && r.dist < r.width / 2 + 5 ? 'paving' : 'grass'; };
  const posts = postsOf(world, THREE, scene);
  const phys = new CarPhysics({ kerbAt: world.kerbAt && ((x, z, y) => world.kerbAt(x, z, y)), posts: posts && posts.near, heightAt: (x, z, y) => world.heightAt(x, z, y), collide: world.collide && ((x, z, r, y) => world.collide(x, z, r, y)), surfaceAt: world.surfaceAt ? (x, z, y) => world.surfaceAt(x, z, y) : roadKind }, spec);
  const tow = cfg.trailer && new Trailer(phys.world, { hitch: cfg.trailer.hitch, length: cfg.trailer.length, mass: cfg.trailer.mass, ...cfg.trailer.shape }); if (tow) tow.attach(phys);
  const audio = sound ? new CarAudio({ base: carBase, cylinders: cfg.cylinders, voice: { top: spec.engine?.redline, ...cfg.voice }, weight: spec.mass }) : null, fx = effects || createEffects({ THREE, scene });
  const object = new THREE.Group(), body = new THREE.Group(), hub = [], drawn = []; object.add(body); scene.add(object); object.name = model;
  const rig = lightRig(THREE, scene);
  const shade = new THREE.Mesh(new THREE.PlaneGeometry(S.width * 1.5, S.length * 1.2).rotateX(-Math.PI / 2), new THREE.MeshBasicMaterial({ map: blob(THREE), transparent: true, depthWrite: false, color: 0, polygonOffset: true, polygonOffsetFactor: -4, polygonOffsetUnits: -4 })); shade.renderOrder = 2; scene.add(shade);

  let puffT = 0, puffP = 0, mats = {}, parts = {}, panes = [], weld = null, rest = 0, posed = null, parted = false, meshes = [], dents = [], debris = [], lod = -1, clock = 0, crashT = -9, lastBig = 0, ignition = 0, door = { at: 0, speed: 0 }, doorTo = 0, braking = false, lamps = false;
  const me = {
    object, physics: phys, audio, effects: fx, position: object.position, velocity: new V3(), heading: 0, speed: 0, steer: 0, size: S, mass: spec.mass, seat: new V3(...cfg.seat), eye: new V3(...cfg.eye), wheel: cfg.wheel, hood: new V3(...cfg.hood), seats: cfg.seats, centre: mid, cabin: cfg.cabin !== false, name: cfg.name, credit: cfg.credit, electric: !!spec.electric, redline: spec.engine?.redline || spec.electric.topRpm,
    model, tough: cfg.tough || 1, // how many times more it takes than an ordinary car
    armor: 0, // 0..0.5: share of every loss that better bodywork takes away
    health: 100, burning: false, wrecked: false, camera, onCrash: null, onExplode: null,
    step, reset, repair, launch: (v) => { phys.launch(v); me.velocity.set(...phys.v); me.speed = phys.speed; }, puncture: (i, s) => phys.puncture(i, s), applyImpulse, key: null, get door() { return door.at; }, setDoor: (v) => { if (!me.key && v !== doorTo && (v === 0 || v === 1)) setTimeout(() => audio?.play('clunk', .5, { rate: v ? 1.25 : .92 }), v ? 0 : 260); doorTo = clamp(v, 0, 1); },
    lights: (on) => { lamps = !!on; }, start: () => audio?.start(), damage: (sev, p = [0, .6, mid + half - .115], d = [0, 0, -1]) => hurt(sev, p, d), explode, dispose,
    get flats() { return phys.wheels.map((w) => w.flat); },
  };

  // ------------------------------------------------------------------ trailer
  // Origin of its model: on the ground under the king pin, +Z forward. It is a child of the car, so it shows, hides and leaves with it.
  let van = null, vanMats = {}, vanWheels = [];
  if (tow) { van = new THREE.Group(); van.name = 'trailer'; object.add(van); me.trailer = { object: van, position: new V3(), heading: 0, fold: 0, size: { length: tow.length + tow.front + tow.rear, width: tow.width, height: tow.height } }; }
  function buildTrailer(root) {
    for (const o of [...van.children]) { van.remove(o); o.geometry.dispose(); o.dispose?.(); } vanMats = {}; vanWheels = []; const mats = {}; root.updateMatrixWorld(true);
    const list = [], turning = [], bb = new THREE.Box3(), c = new V3(), axles = cfg.trailer.axles || []; root.traverse((o) => { if (!o.isMesh) return; const wheel = topName(o, root) === 'wheelR', q = unpack(THREE, o, o.matrixWorld); if (wheel) for (let i = 0; i < q.p.length; i += 3) bb.expandByPoint(c.fromArray(q.p, i)); (wheel ? turning : list).push(q); });
    if (!bb.isEmpty()) bb.getCenter(c); const r = bb.isEmpty() ? .5 : (bb.max.y - bb.min.y) / 2; for (const q of turning) for (let i = 0; i < q.p.length; i += 3) { q.p[i] -= c.x; q.p[i + 1] -= c.y; q.p[i + 2] -= c.z; }
    const mat = (k, m) => mats[k] ??= k === 'solid' ? tune(solidMaterial(THREE), k) : tune(m.clone(), k);
    for (const [k, l] of sorted(list)) { const j = join(THREE, l, { solid: k === 'solid', casts: CASTS }), m = new THREE.Mesh(geometry(THREE, j), mat(k, l[0].material)); if (k === 'paint' && color && cfg.trailer.painted) m.material.color.set(color); shadowFrom(m, j.cast); m.receiveShadow = true; van.add(m); }
    for (const [k, l] of sorted(turning)) { const j = join(THREE, l, { solid: k === 'solid', casts: CASTS }), m = new THREE.InstancedMesh(geometry(THREE, j), mat(k, l[0].material), axles.length * 2); shadowFrom(m, j.cast); m.receiveShadow = true; m.frustumCulled = false; m.userData.r = r; vanWheels.push(m); van.add(m); }
    vanMats = mats; if (me.wrecked) applyWreck();
  }
  const pinAt = new V3(), vq = new THREE.Quaternion(), ve = new THREE.Euler(), vm = new THREE.Matrix4();
  function placeTrailer() {
    ve.set(-tow.pitch, tow.yaw, 0, 'YXZ'); van.quaternion.copy(object.quaternion).invert().multiply(vq.setFromEuler(ve)); van.position.set(...tow.hitch).sub(pinAt.set(0, tow.hitch[1], 0).applyQuaternion(van.quaternion));
    for (const m of vanWheels) { let i = 0; const a = tow.travel / m.userData.r; for (const x of cfg.trailer.axles) for (const s of [1, -1]) { ve.set(s > 0 ? -a : a, s > 0 ? Math.PI : 0, 0, 'YXZ'); vm.makeRotationFromEuler(ve).setPosition(x.x * s, m.userData.r, x.z); m.setMatrixAt(i++, vm); } m.instanceMatrix.needsUpdate = true; }
    van.updateMatrixWorld(true); const T = me.trailer, d = (tow.length + tow.rear - tow.front) / 2; T.heading = tow.yaw; T.fold = tow.fold; T.position.set(0, 0, -d).applyMatrix4(van.matrixWorld);
  }

  // ------------------------------------------------------------------ model
  // Geometry is unpacked to plain floats in car space so it can bend; hinged parts get their own pivot.
  // Its plain materials become one mesh per part, and parts at rest are drawn together (weld.js).
  const CASTS = (k) => /paint|black|body|rubber/.test(k), SOFT = (k) => (k === 'seat' || k === 'trim' ? .45 : 1);
  const sorted = (list) => { const by = new Map(); for (const q of list) { const k = plain(q.material) ? 'solid' : q.k; if (!by.has(k)) by.set(k, []); by.get(k).push(q); } return by; }; // material key -> pieces
  function build(root) {
    weld?.dispose(); for (const m of meshes) m.geometry.dispose(); for (const h of [...hub, ...drawn]) h.steer.traverse((o) => { if (o.isMesh && !o.userData.own) o.geometry.dispose(); }); body.clear(); meshes = []; panes = []; parts = {}; mats = {}; hub.length = drawn.length = 0; posed = null; parted = false;
    for (const o of [...object.children]) if (o.userData.hub) object.remove(o);
    root.updateMatrixWorld(true); const by = {}, own = {}; root.traverse((o) => { if (o.isMesh) (by[topName(o, root)] ??= []).push(unpack(THREE, o, o.matrixWorld)); });
    if (by.bonnet && cfg.bay) (by.body ??= []).push(...engineBay()); if (cfg.fit) fitOut(cfg.fit, by, own);
    const wheels = {}, hung = [];
    for (const [name, list] of Object.entries(by)) {
      const bb = new THREE.Box3(), v = new V3(), pv = new V3(); for (const { p } of list) for (let i = 0; i < p.length; i += 3) bb.expandByPoint(v.fromArray(p, i));
      if (own[name]) pv.copy(own[name]); else if (name === 'bonnet') pv.set(0, bb.max.y, bb.min.z); else if (name === 'boot') pv.set(0, bb.max.y, bb.max.z); else if (name === 'doorFL') pv.set(bb.min.x + .12, 0, bb.max.z); else if (name !== 'body') bb.getCenter(pv); // hinge
      for (const { p } of list) for (let i = 0; i < p.length; i += 3) { p[i] -= pv.x; p[i + 1] -= pv.y; p[i + 2] -= pv.z; }
      if (/^wheel/.test(name)) { wheels[name] = list; continue; }
      const group = parts[name] = new THREE.Group(), loose = new THREE.Group(); group.name = name; group.position.copy(pv); group.userData.home = pv.clone(); body.add(group); group.userData.loose = loose; group.add(loose);
      const plate = list.find((q) => q.k === 'plate'); if (plate) { const o = new THREE.Object3D(); o.visible = false; o.material = plate.material; group.add(o); } // the garage looks here for the part that carries the number plate
      const put = (k, l, solid = false) => { const j = join(THREE, l, { solid, casts: CASTS, soft: SOFT }), m = new THREE.Mesh(geometry(THREE, j), mats[k] ??= solid ? tune(solidMaterial(THREE), k) : tune(l[0].material.clone(), k)); if (k === 'glass') { m.renderOrder = 3; m.castShadow = false; } else { shadowFrom(m, j.cast); m.receiveShadow = true; } m.userData = { k, rest: j.p.slice(), rn: j.n.slice(), pv, give: solid ? j.give : null }; meshes.push(m); loose.add(m); hung.push([name, m, k, j.cast < j.ix.length ? j.cast : Infinity]); return m; };
      for (const [k, l] of sorted(list)) { if (k === 'lamps') splitLamps(l, pv, put); else if (k === 'glass') splitGlass(put(k, l), pv); else put(k, l, k === 'solid'); }
    }
    const wheelMeshes = [], more = (cfg.axles || []).flatMap((a) => [[a, 1], [a, -1]]); // axles that are only drawn come after the four real wheels
    for (let i = 0; i < 4 + more.length; i++) { // the tyre itself does not spin visibly, so it can be squashed on the road
      const steer = new THREE.Group(), spin = new THREE.Group(), side = i % 2 ? -1 : 1, list = (i > 3 ? more[i - 4][0].rear !== false : i > 1) && wheels.wheelR || wheels.wheel, pieces = list.filter((q) => q.k !== 'rubber'); steer.userData.hub = true; steer.add(spin); object.add(steer); let tyre = null;
      const hang = (to, l, solid, k) => { const j = join(THREE, l, { solid: solid || (k === 'rubber' && l.every((q) => plain(q.material))), casts: CASTS }), m = new THREE.Mesh(geometry(THREE, j), mats[k] ??= solid ? tune(solidMaterial(THREE), k) : tune(l[0].material.clone(), k)); shadowFrom(m, k === 'rubber' ? 0 : Infinity); m.userData.cast = j.cast; m.rotation.y = side > 0 ? Math.PI : 0; to.add(m); return m; };
      const rubber = list.filter((q) => q.k === 'rubber'); if (rubber.length) { tyre = hang(steer, rubber, false, 'rubber'); tyre.userData.rest = tyre.geometry.attributes.position.array.slice(); }
      const rolls = [...sorted(pieces)].map(([k, l]) => { const f = new THREE.Group(); spin.add(f); return [hang(f, l, k === 'solid', k), k, l]; }), h = { steer, spin, pieces, hang, rolls };
      for (const [m, k, l] of rolls) wheelMeshes.push([m, k, l.some((q) => CASTS(q.k)) ? m.userData.cast : Infinity]); if (tyre) wheelMeshes.push([tyre, rubber.every((q) => plain(q.material)) ? 'solid' : 'rubber', 0]);
      if (i > 3) { const [a] = more[i - 4]; drawn.push({ ...h, a, side, like: (a.rear === false ? 0 : 2) + i % 2 }); } else hub.push({ ...h, tyre, squash: -1 });
    }
    const long = half + 1.2; weld = createWeld(THREE, body, mats, [0, S.height / 2, mid, Math.hypot(long, S.width / 2, S.height / 2)]);
    for (const [name, m, k, cast] of hung) weld.add(name, m, k, cast); for (const w of wheelMeshes) weld.add('wheels', ...w); weld.build(); weld.live('wheels', true); weld.live('steer', true); rest = 0;
    if (color) { mats.paint?.color.set(color); mats.paint?.userData.base.set(color); }
    for (const d of dents) bend(d, false); finishBend(); applyWreck(); hinges();
  }
  // something to see under a torn bonnet
  function engineBay() {
    const at = new THREE.Matrix4(), box = (w, h, d, x, y, z, c, metal = .3) => unpack(THREE, new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshStandardMaterial({ name: 'black', color: c, roughness: .6, metalness: metal })), at.makeTranslation(x, y, z));
    return [box(.62, .34, .40, .06, .60, 1.36, '#54575a', .7), box(.50, .07, .30, .06, .80, 1.36, '#17181a'), box(1.08, .36, .05, 0, .55, 1.68, '#2a2d30', .5), box(.24, .19, .17, .45, .72, 1.42, '#101113'), box(.20, .15, .16, -.46, .74, 1.40, '#d8dad6', 0), box(1.2, .08, .06, 0, .34, 1.72, '#3b3e42', .6)];
  }
  // Plain seats, floor, dashboard and a turning steering wheel for models that came without them
  function fitOut({ floor, seats, dash }, by, own) {
    const M = (k, c, rough) => new THREE.MeshStandardMaterial({ name: k, color: c, roughness: rough }), cloth = M('fitSeat', '#2b3138', .9), dark = M('fitDark', '#15171a', .7), o = new THREE.Object3D(), to = (name, geo, m) => { o.updateMatrix(); (by[name] ??= []).push(unpack(THREE, new THREE.Mesh(geo, m), o.matrix)); };
    const box = (w, h, d, x, y, z, m, tilt = 0) => { o.position.set(x, y, z); o.rotation.set(tilt, 0, 0); to('body', new THREE.BoxGeometry(w, h, d), m); };
    if (floor) { const [y, w, a, b] = floor; box(w, .04, b - a, 0, y, (a + b) / 2, dark); }
    for (const [x, y, z, base] of seats) { box(.46, .12, .46, x, y - .04, z + .10, cloth, -.10); box(.44, .54, .11, x, y + .24, z - .20, cloth, -.20); box(.24, .15, .08, x, y + .60, z - .27, cloth, -.12); if (base) box(.34, y - .1 - base, .34, x, (y - .1 + base) / 2, z + .08, dark); }
    if (dash) { const [w, y, z] = dash; box(w, .17, .30, 0, y - .06, z, dark, .12); box(.36, .10, .05, cfg.wheel.x, y + .04, z - .13, dark, -.35); }
    const s = cfg.wheel; own.steer = new V3(s.x, s.y, s.z); o.position.copy(own.steer); o.rotation.set(0, 0, 0); by.steer = []; const add = (geo) => to('steer', geo.rotateX(cfg.steerTilt), dark);
    add(new THREE.TorusGeometry(s.r, .014, 8, 28)); add(new THREE.BoxGeometry(s.r * 1.95, .03, .014)); add(new THREE.BoxGeometry(.03, s.r, .014).translate(0, -s.r / 2, 0)); add(new THREE.CylinderGeometry(.045, .045, .03, 14).rotateX(Math.PI / 2)); to('body', new THREE.CylinderGeometry(.022, .022, .34, 8).translate(0, .18, 0).rotateX(Math.PI / 2 + cfg.steerTilt), dark);
  }
  const topName = (o, root) => { let p = o; while (p && p !== root) { if (/^(body|bonnet|boot|bumpF|bumpR|doorFL|steer|wheel|wheelR)$/.test(p.name)) return p.name; p = p.parent; } return 'body'; };
  function tune(m, k) {
    if (k === 'glass') { m.transparent = true; m.depthWrite = false; m.envMapIntensity = 1.6; m.side = THREE.DoubleSide; }
    if (/lens/.test(k)) { m.transparent = true; m.depthWrite = false; }
    if (k === 'paint') m.envMapIntensity = 1.1; if (/tail|brake|lampsR/.test(k)) m.emissive = new THREE.Color('#ff1503'), m.emissiveIntensity = 0; if (k === 'head') m.emissive = new THREE.Color('#fff2d8'), m.emissiveIntensity = 0;
    m.userData.base = m.color.clone(); m.userData.rough = m.roughness; return m;
  }
  // The windows of a part are one mesh; each pane knows its triangles, and a broken one is taken out of the list.
  function splitGlass(m, pv) {
    const { rest: p, rn: n } = m.userData, ix = m.geometry.index.array, sets = {}; m.userData.whole = ix.slice();
    for (let i = 0; i < ix.length; i += 3) {
      let x = 0, z = 0, nx = 0, nz = 0; for (let j = 0; j < 3; j++) { const a = ix[i + j] * 3; x += p[a] / 3; z += p[a + 2] / 3; nx += Math.abs(n[a]); nz += Math.abs(n[a + 2]); } x += pv.x; z += pv.z;
      const k = Math.abs(x) > S.width * .308 && nx > nz ? (x > 0 ? 'L' : 'R') + (S.length > 6 ? Math.floor(z / 1.9) : z > -.2 ? 'F' : 'B') : z > mid ? 'front' : 'rear'; // long vehicles have a row of windows
      (sets[k] ??= []).push(i);
    }
    for (const [name, list] of Object.entries(sets)) {
      const center = new V3(), box = new THREE.Box3(), v = new V3(); for (const i of list) for (let j = 0; j < 3; j++) { v.fromArray(p, ix[i + j] * 3).add(pv); center.add(v); box.expandByPoint(v); } panes.push({ name, center: center.divideScalar(list.length * 3), box, mesh: m, list });
    } glaze(m);
  }
  function glaze(m) { const ix = m.geometry.index, a = ix.array; a.set(m.userData.whole); for (const q of panes) if (q.mesh === m && broken.has(q.name)) for (const i of q.list) a[i] = a[i + 1] = a[i + 2] = 0; ix.needsUpdate = true; weld?.touch(m, true); }
  // One lamp material for the whole car: the back half becomes tail lights, the front half headlights
  function splitLamps(list, pv, put) {
    for (const k of ['lampsR', 'head']) { const l = list.map((q) => ({ ...q, k, ix: q.ix.filter((_, i, ix) => (q.p[ix[i - i % 3] * 3 + 2] + pv.z < mid) === (k === 'lampsR')) })).filter((q) => q.ix.length); if (!l.length) continue; mats[k] ??= lampMat(l[0].material, k); put(k, l); }
  }
  const lampMat = (mat, k) => { const m = mat.clone(); m.name = k; return tune(m, k); };
  const broken = new Set();

  me.ready = (async () => {
    const L = GLTFLoader || (await import('three/addons/loaders/GLTFLoader.js')).GLTFLoader, loader = new L();
    build((await loader.loadAsync(carBase + cfg.files[1])).scene); lod = 1; if (van) buildTrailer((await loader.loadAsync(carBase + cfg.trailer.files[1])).scene); place(1); // light copy first, then full detail
    me.full = () => (me.detail ??= loader.loadAsync(carBase + cfg.files[0]).then((g) => { build(g.scene); lod = 0; me.onBuild?.(); if (van) return loader.loadAsync(carBase + cfg.trailer.files[0]).then((t) => { buildTrailer(t.scene); place(1); }); place(1); }).catch((e) => console.warn('car detail', e.message))); if (!light) me.full();
  })();

  // ------------------------------------------------------------------ damage
  const hash = (x, y, z) => { const s = Math.sin(x * 12.9898 + y * 78.233 + z * 37.719) * 43758.5453; return s - Math.floor(s); };
  const wave = (x, y, z) => Math.sin(x * 9.1 + 1.3 * Math.sin(y * 7.3)) * Math.sin(y * 8.3 + 1.7 * Math.sin(z * 6.1)) * Math.sin(z * 9.7 + 1.1 * Math.sin(x * 5.9));
  let creased = false;
  function ball(u) { const q = new THREE.Box3().setFromArray(u.rest).getBoundingSphere(new THREE.Sphere()); return [q.center.x + u.pv.x, q.center.y + u.pv.y, q.center.z + u.pv.z, q.radius]; }
  function bend(d, live = true) { // push sheet metal in around the hit, with folds; glass and trim follow
    for (const m of meshes) {
      const B = m.userData.ball ??= ball(m.userData); if (Math.hypot(B[0] - d.p[0], B[1] - d.p[1], B[2] - d.p[2]) > B[3] + d.r * 1.34) continue; // out of reach (heights count for 3/4)
      const { rest, pv, k } = m.userData, a = m.geometry.attributes.position.array, give = m.userData.give, soft = k === 'glass' ? .8 : SOFT(k); let hit = false; const moved = m.userData.moved ??= new Uint8Array(a.length / 3);
      for (let i = 0; i < a.length; i += 3) {
        const x = rest[i] + pv.x, y = rest[i + 1] + pv.y, z = rest[i + 2] + pv.z, dx = x - d.p[0], dy = (y - d.p[1]) * .75, dz = z - d.p[2], q = 1 - (dx * dx + dy * dy + dz * dz) / (d.r * d.r); if (q <= 0) continue;
        const stiff = give ? give[i / 3] : soft, f = q * q * (3 - 2 * q), fold = wave(x + d.s, y, z - d.s), amt = d.depth * f * stiff * (.86 + .30 * fold), wr = d.depth * f * .13 * stiff;
        let ox = a[i] - rest[i] + d.d[0] * amt + wr * fold * (hash(Math.round(x * 14), 1, d.s) - .5), oy = a[i + 1] - rest[i + 1] + d.d[1] * amt + wr * wave(z, x + d.s, y), oz = a[i + 2] - rest[i + 2] + d.d[2] * amt + wr * fold * (hash(3, Math.round(y * 14), d.s) - .5);
        const l = Math.hypot(ox, oy, oz), most = Math.abs(z - mid) > half - .765 ? .46 : .24; if (l > most) { ox *= most / l; oy *= most / l; oz *= most / l; }
        a[i] = rest[i] + ox; a[i + 1] = rest[i + 1] + oy; a[i + 2] = rest[i + 2] + oz; moved[i / 3] = 1; hit = true;
      }
      if (hit) m.userData.dirty = true;
    }
    if (live) creased = true;
  }
  function finishBend(ms = 1e9) { // ms: stop after this long and go on in the next frame
    const t0 = performance.now(); creased = false;
    for (const m of meshes) {
      if (!m.userData.dirty) continue; if (performance.now() - t0 > ms) { creased = true; return; } m.userData.dirty = false; const g = m.geometry, a = g.attributes.position.array, { rest, rn, moved } = m.userData, N = g.attributes.normal.array, ix = g.index.array;
      // new normals only where the metal moved: doing the whole car took up to 100 ms, a visible stop at every knock
      for (let i = 0; i < moved.length; i++) if (moved[i]) N[i * 3] = N[i * 3 + 1] = N[i * 3 + 2] = 0;
      for (let t = 0; t < ix.length; t += 3) { const u = ix[t], v = ix[t + 1], w = ix[t + 2]; if (!moved[u] && !moved[v] && !moved[w]) continue; const A = u * 3, B = v * 3, C = w * 3, x1 = a[B] - a[A], y1 = a[B + 1] - a[A + 1], z1 = a[B + 2] - a[A + 2], x2 = a[C] - a[A], y2 = a[C + 1] - a[A + 1], z2 = a[C + 2] - a[A + 2], nx = y1 * z2 - z1 * y2, ny = z1 * x2 - x1 * z2, nz = x1 * y2 - y1 * x2;
        if (moved[u]) { N[A] += nx; N[A + 1] += ny; N[A + 2] += nz; } if (moved[v]) { N[B] += nx; N[B + 1] += ny; N[B + 2] += nz; } if (moved[w]) { N[C] += nx; N[C + 1] += ny; N[C + 2] += nz; } }
      for (let i = 0; i < a.length; i += 3) { if (!moved[i / 3]) continue; moved[i / 3] = 0; const l = Math.hypot(N[i], N[i + 1], N[i + 2]) || 1; N[i] /= l; N[i + 1] /= l; N[i + 2] /= l; const k = Math.min(1, Math.hypot(a[i] - rest[i], a[i + 1] - rest[i + 1], a[i + 2] - rest[i + 2]) * 30); for (let j = 0; j < 3; j++) N[i + j] = rn[i + j] * (1 - k) + N[i + j] * k; }
      g.attributes.position.needsUpdate = g.attributes.normal.needsUpdate = true; if (!m.userData.roomy) { g.computeBoundingSphere(); g.boundingSphere.radius += .5; m.userData.roomy = true; } weld?.touch(m);
    }
  }
  const toWorld = (p) => new V3(...p).applyMatrix4(object.matrixWorld);
  function smash(m) { if (!m || broken.has(m.name)) return; broken.add(m.name); for (const g of new Set(panes.filter((q) => q.name === m.name).map((q) => q.mesh))) glaze(g); const c = toWorld(m.center.toArray()); for (let i = 0; i < 45; i++) fx.emit('shard', c.toArray(), me.velocity.toArray()); return true; }
  const paneAt = (point) => { const p = object.worldToLocal(point.clone()); let best = null, d = 1e9; for (const q of panes) { if (broken.has(q.name)) continue; const l = q.box.distanceToPoint(p); if (l < d) { d = l; best = q; } } return best; };

  // Bodywork follows sev (0.15 a scratch, 0.5 about 30 km/h into a wall, 1 about 55 km/h); the engine follows dv, the change of speed.
  const blow = new Blow(); let fierce = 0;
  function hurt(sev, p, dir, dv = .7 + 13.5 * sev) {
    if (sev < .05) return; const front = p[2] - mid > half - 1, rear = p[2] - mid < 1 - half, d = { p: [clamp(p[0], -S.width / 2, S.width / 2), clamp(p[1], .35, 1.3 * tall), clamp(p[2], mid - half, mid + half)], d: dir, depth: (.03 + .33 * Math.min(1.15, sev)) * (front || rear ? 1 : .55), r: .42 + .85 * Math.min(1, sev), s: Math.random() * 9 };
    const near = dents.find((q) => Math.hypot(q.p[0] - d.p[0], q.p[2] - d.p[2]) < .4 && q.depth > d.depth * 1.6); if (!near || sev > .3) { dents.push(d); if (dents.length > 40) dents.shift(); bend(d); }
    const was = me.health, bay = front === (fireAt[2] > mid) ? 1.1 : .7, loss = blow.hit(dv, clock) * bay; me.health = Math.max(me.wrecked ? 0 : 1, was - loss * (1 - me.armor) / me.tough);
    // Fire takes one very hard blow, or a hard one on a car that is already finished. Small knocks never light it.
    const hard = blow.dv * Math.sqrt(bay); if (hard > FIRE_BLOW * me.tough || (was < WEAK.fire && hard > WEAK.fireBlow * Math.sqrt(me.tough))) ignite(clamp((hard - 24) / 40, 0, 1)); tire();
    if (sev > .42) { let any = false; for (const m of [...panes]) { const c = m.center, l = Math.hypot(c.x - d.p[0], (c.y - d.p[1]) * .6, c.z - d.p[2]); if (l < .35 + sev * 1.25) any = smash(m) || any; } if (any) audio?.play('glass', .5 + .4 * sev); }
    if (front) { loose.bonnet = Math.max(loose.bonnet, clamp((sev - .3) * 1.5, 0, 1)); loose.bumpF += sev * .8; } if (rear) { loose.boot = Math.max(loose.boot, clamp((sev - .3) * 1.4, 0, 1)); loose.bumpR += sev * .8; }
    for (const k of ['bumpF', 'bumpR']) if (loose[k] > .95 && parts[k]?.visible) shed(k);
    phys.wheels.forEach((w) => { const l = Math.hypot(w.x - d.p[0], w.z + phys.cg[2] - d.p[2]); if (l < 1.0 && sev > .7) { w.toe = clamp(w.toe + R(.03) * sev, -.03, .03); w.drag = Math.min(.3, w.drag + sev * .06); if (Math.random() < (sev - .8) * .6 / me.tough) phys.puncture(phys.wheels.indexOf(w), .2); } });
  }
  function tire() { phys.enginePower = clamp(.7 + me.health / 100, .7, 1); phys.misfire = me.health < WEAK.misfire ? (WEAK.misfire - me.health) / 130 : 0; }
  /** A bullet: { point (world), joules, object: the mesh the ray hit }. Returns 'tyre', 'glass' or 'body'. About 90 pistol rounds in the body stop a car. */
  function shot({ point, joules = 500, object: hit = null }) {
    for (let i = 0; i < 4; i++) { const c = me.wheelAt(i); if (c.distanceTo(point) < spec.wheel.radius + .03) { phys.puncture(i, .8); return 'tyre'; } }
    if (hit?.userData?.k === 'glass') { if (smash(paneAt(point))) audio?.play('glass', .7); return 'glass'; }
    const front = object.worldToLocal(point.clone()).z - mid > half - 1; me.health = Math.max(me.burning && !me.wrecked ? 1 : 0, me.health - 1.1 * (1 - me.armor) / me.tough * joules / 500 / Math.sqrt(lk) * (front ? 1.6 : 1)); audio?.play('soft', .3, { rate: 1.7 }); tire(); if (me.health <= 0) ignite(.4); return 'body';
  }
  me.shot = shot; me.wheelAt = (i, out = new V3()) => { const w = phys.wheels[i]; return out.set(w.x, w.rest + w.y + phys.cg[1], w.z + phys.cg[2]).applyMatrix4(object.matrixWorld); }; me.wheelRadius = spec.wheel.radius;
  const loose = { bonnet: 0, boot: 0, bumpF: 0, bumpR: 0, angleB: 0, velB: 0, angleT: 0, velT: 0 };
  function shed(k) { const g = parts[k]; const w = new THREE.Group(); g.updateWorldMatrix(true, false); g.matrixWorld.decompose(w.position, w.quaternion, w.scale); for (const m of [...g.userData.loose.children, ...g.children]) { if (!m.isMesh) continue; const c = new THREE.Mesh(m.geometry.clone(), m.material); c.castShadow = true; w.add(c); } g.visible = false; weld.live(k, true); scene.add(w); debris.push({ o: w, v: me.velocity.clone().multiplyScalar(.7).add(new V3(R(1.5), 2, R(1.5))), w: new V3(R(5), R(4), R(5)), k }); audio?.play('soft', .4, { delay: .5 }); }
  function ignite(f = 0) { if (me.wrecked || me.burning) return; me.burning = true; burn = 0; fierce = f; } let burn = 0; // f 0..1: how fast the fire grows
  function explode() {
    if (me.wrecked) return; me.wrecked = true; me.burning = true; me.health = 0; burn = 0; phys.engineOn = false; const p = object.position, at = [p.x, p.y + .8, p.z];
    const hop = lk ** -.5; phys.kick([R(900) * lk * hop, spec.mass * 5.2 * hop, R(900) * lk * hop], phys.dir(R(.06), 0, .09)); audio?.play('boom', 1.5); for (let i = 0; i < 60; i++) { const b = toWorld([R(S.width * .5), .5 + Math.random() * S.height, mid + R(half * .5)]); fx.emit('fire', b.toArray(), [R(9), 0, R(9)], 3.4); if (i % 2) fx.emit('smoke', [p.x + R(1.2), p.y + 1, p.z + R(1.2)], [R(7), 0, R(7)], 1); fx.emit('spark', at, [R(6), 0, R(6)], [R(2), 0, R(2)]); }
    for (const m of [...panes]) smash(m); for (const q of [[0, .8 * tall, mid + half - .5, 0, 1, 0], [0, .9 * tall, mid - half + .6, 0, 1, 0], [S.width * .47, .8 * tall, .2, 1, 0, 0], [-S.width * .47, .8 * tall, -.2, -1, 0, 0]]) { const d = { p: q.slice(0, 3), d: q.slice(3), depth: .22, r: 1, s: Math.random() * 9 }; dents.push(d); bend(d, false); } finishBend();
    loose.bonnet = loose.boot = 1; loose.velB = 9; loose.velT = 8; for (const k of ['bumpF', 'bumpR']) if (parts[k]?.visible) shed(k); applyWreck(); for (let i = 0; i < 4; i++) phys.puncture(i, .1); me.onExplode?.(object.position);
  }
  function applyWreck() { for (const [k, m] of [...Object.entries(mats), ...Object.entries(vanMats)]) { if (!m.userData.base) continue; if (me.wrecked) { m.color.set(k === 'chrome' || k === 'rim' ? '#2a2521' : '#0c0b0b'); m.roughness = .95; if (m.clearcoat) m.clearcoat = 0; m.envMapIntensity = .35; } else { m.color.copy(m.userData.base); m.roughness = m.userData.rough; if (k === 'paint' && 'clearcoat' in m) m.clearcoat = m.userData.coat ?? 1; m.envMapIntensity = 1.1; } } }
  function repair() {
    dents = []; broken.clear(); Object.assign(loose, { bonnet: 0, boot: 0, bumpF: 0, bumpR: 0, angleB: 0, velB: 0, angleT: 0, velT: 0 }); me.health = 100; me.burning = me.wrecked = false; phys.enginePower = 1; phys.misfire = 0; phys.engineOn = true;
    for (const w of phys.wheels) Object.assign(w, { flat: 0, rim: 0, leak: 0, wear: 0, toe: 0, drag: 0 }); for (const d of debris) scene.remove(d.o); debris = [];
    for (const m of meshes) { m.geometry.attributes.position.array.set(m.userData.rest); m.geometry.attributes.normal.array.set(m.userData.rn); m.geometry.attributes.position.needsUpdate = m.geometry.attributes.normal.needsUpdate = true; weld.touch(m); } for (const m of new Set(panes.map((q) => q.mesh))) glaze(m); for (const g of Object.values(parts)) g.visible = true; applyWreck(); if (weld) hinges();
  }
  function applyImpulse(j, at) { const r = at ? [at.x - phys.p[0], at.y - phys.p[1], at.z - phys.p[2]] : [0, 0, 0], l = j.length(); phys.kick([j.x, j.y, j.z], r); if (l > 60) { const p = phys.local(r).map((a, i) => a + phys.cg[i]), d = phys.local([j.x / l, j.y / l, j.z / l]); audio?.play('thump', Math.min(1, l / 500)); if (l > 250) hurt(Math.min(.35, l / 2600), p, d, l / spec.mass); } }

  // ------------------------------------------------------------------ drawn as one piece, or in parts
  // A hinged part is drawn by itself only while it hangs loose or stands open; wheels and steering wheel only while the car is not parked.
  function hinges() {
    const own = { doorFL: door.at > .002 || doorTo > 0, bonnet: loose.bonnet > .02 || loose.angleB > .003, boot: loose.boot > .02 || loose.angleT > .003, bumpF: loose.bumpF > .35, bumpR: loose.bumpR > .35 }; for (const k in own) if (parts[k]) weld.live(k, own[k] || !parts[k].visible);
    weld.step();
  }
  const pose = () => [...phys.wheels.flatMap((w) => [w.y, w.angle * .5, w.steer * .5]), phys.steerAngle || 0];
  function park(dt) { // dt: how long it has stood like this; a car that has just been put down is taken as standing
    if (!weld) return; const now = pose(), like = (q) => q && now.every((v, i) => Math.abs(v - q[i]) < .002);
    if (!weld.isLive('wheels')) { if (!like(posed)) { weld.live('wheels', true); weld.live('steer', true); posed = now; rest = 0; } return; }
    if (parted || !like(posed) || phys.wheels.some((w) => w.flat > 0 || w.rim)) { posed = now; rest = 0; return; } if ((rest += dt) < 1.5) return; posed = now; weld.bake('wheels'); weld.bake('steer');
  }
  /** For other rims: from now on every wheel shows its materials one by one, named as in the model (rim, disc, ...). */
  object.userData.partWheels = () => { if (parted || !weld) return; parted = true; weld.live('wheels', true); weld.live('steer', true); weld.step(); for (const { spin, pieces, hang, rolls } of [...hub, ...drawn]) { for (const [m] of rolls) { m.parent.removeFromParent(); m.geometry.dispose(); } const by = {}; for (const q of pieces) (by[q.k] ??= []).push(q); for (const [k, l] of Object.entries(by)) { const f = new THREE.Group(); spin.add(f); hang(f, l, false, k); } } applyWreck(); };

  // ------------------------------------------------------------------ frame
  const acc = {}; const every = (k, rate, dt, f) => { acc[k] = (acc[k] || 0) + rate * dt; while (acc[k] >= 1) { acc[k]--; f(); } };
  function events() {
    for (const e of phys.events) {
      if (e.type === 'impact') {
        const sev = e.ground ? clamp((e.speed - 4.5) / 13, 0, 1) : clamp((e.dv - .7) / 13.5, 0, 1.3), w = toWorld(e.point), v = me.velocity.toArray(), n = phys.dir(...e.dir);
        if (e.speed > 1 && clock - crashT > .09) { crashT = clock; audio?.crash(clamp(e.speed / 17, .03, 1), clamp(e.point[0], -1, 1) * .5); }
        if (sev > .02) { hurt(sev, e.point, e.dir, e.ground ? e.speed * .6 : e.dv); for (let i = 0; i < Math.min(40, sev * 60); i++) { fx.emit('spark', w.toArray(), v, n); if (i % 2) fx.emit('chip', w.toArray(), v, i % 3 ? .8 : .03); } if (sev > .2) for (let i = 0; i < 6; i++) fx.emit('dust', w.toArray(), v, sev); }
        if (sev > .05) me.onCrash?.(e.ground ? e.speed * .5 : e.dv, new V3(...e.dir)); lastBig = Math.max(lastBig, sev);
      } else if (e.type === 'puncture') { if (e.burst) { audio?.play('thump', 1.3, { rate: 1.9 }); audio?.play('soft', .5, { rate: 1.6 }); const q = phys.wheels[e.wheel]; for (let i = 0; i < 6; i++) fx.emit('dust', [q.px, q.py, q.pz], me.velocity.toArray(), 1); } }
      else if (e.type === 'fell') posts.fell(e, me);
      else if (e.type === 'pinch') phys.puncture(e.wheel, e.load > 25500 * lk ? .25 : 5);
    }
    phys.events.length = 0;
  }
  const o3 = [0, 0, 0], M4 = new THREE.Matrix4(), prevHit = [0, 0, 0, 0];
  function place(dt) {
    const Rm = phys.R; phys.origin(o3); object.position.set(o3[0], o3[1], o3[2]); M4.set(Rm[0], Rm[1], Rm[2], 0, Rm[3], Rm[4], Rm[5], 0, Rm[6], Rm[7], Rm[8], 0, 0, 0, 0, 1); object.quaternion.setFromRotationMatrix(M4); object.updateMatrixWorld();
    phys.wheels.forEach((w, i) => {
      const h = hub[i]; if (!h) return; h.steer.position.set(w.x, w.rest + w.y + phys.cg[1], w.z + phys.cg[2]); h.steer.rotation.set(0, w.steer, -w.side * (.012 + Math.max(0, w.y) * .35), 'YXZ'); h.spin.rotation.x = w.angle;
      if (h.tyre) { h.tyre.visible = w.rim < 1; const low = w.contact ? w.ride : spec.wheel.radius, key = Math.round(low * 700) + w.flat * 99; if (key !== h.squash) { h.squash = key; squash(h.tyre, low, w.flat); } }
    });
    placeDrawn(); if (van) placeTrailer(); park(dt);
  }
  function placeDrawn() { for (const { steer, spin, a, side, like } of drawn) { const w = phys.wheels[like]; steer.position.set(a.x * side, w.rest + w.y + phys.cg[1], a.z); steer.rotation.set(0, a.rear === false ? w.steer * (a.turn ?? 1) : 0, 0); spin.rotation.x = w.angle; } }
  function squash(t, low, flat) { // flat patch where the tyre meets the road, sidewalls bulging out over it
    const a = t.geometry.attributes.position.array, r = t.userData.rest, over = Math.max(0, spec.wheel.radius - low);
    for (let i = 0; i < a.length; i += 3) { const x = r[i], y = r[i + 1], z = r[i + 2], q = Math.hypot(y, z) * .318 / spec.wheel.radius, dn = clamp(-y / (Math.hypot(y, z) || 1), 0, 1) ** 6, side = clamp((q - .2) / .1, 0, 1); const mid = 1 - Math.abs(clamp((q - .25) / .07, -1, 1)); a[i] = x * (1 + dn * (over * 5.5) * (mid * .8 + .35 * side)); let Y = Math.max(y, -low + .001); if (flat > .3) Y -= 0; a[i + 1] = Y; a[i + 2] = z * (1 + (Y !== y ? over * .7 : 0)); }
    t.geometry.attributes.position.needsUpdate = true;
  }

  function step(dt, input = {}) {
    dt = Math.min(dt, .1); clock += dt; ignition += dt;
    const dead = me.wrecked, ctl = dead ? { throttle: 0, brake: 0, steer: 0, handbrake: .4 } : input; phys.step(dt, ctl); place(dt); events(); posts?.step(dt, me); if (creased) finishBend(3);
    const v = phys.speed, W = phys.wheels, vel = me.velocity.set(...phys.v), va = vel.toArray(), av = Math.abs(v); me.speed = v; me.heading = phys.heading; me.steer = phys.steerAngle / spec.steerLock;
    // soft hits: kerbs and potholes through the suspension
    W.forEach((w, i) => { if (w.hit > .12 && w.hit > prevHit[i] + .1) audio?.play('thump', clamp(w.hit * 1.1, .1, 1), { pan: w.side * -.3, rate: w.flat > .5 ? .8 : 1 }); prevHit[i] = w.hit; });
    // moving parts
    const lift = clamp(v / 32, 0, 1) ** 2, moveHinge = (a, w, amount, open) => { const goal = amount > .02 ? amount * open * (.35 + .65 * lift + .10 * Math.sin(clock * 23) * lift) + (amount > .75 ? .3 : 0) : 0; w += ((goal - a) * 60 - w * 7) * dt; a = clamp(a + w * dt, 0, open + .25); return [a, w]; };
    [loose.angleB, loose.velB] = moveHinge(loose.angleB, loose.velB, loose.bonnet, .95); [loose.angleT, loose.velT] = moveHinge(loose.angleT, loose.velT, loose.boot, .9);
    if (parts.bonnet) parts.bonnet.rotation.x = -loose.angleB; if (parts.boot) parts.boot.rotation.x = loose.angleT; for (const [k, s] of [['bumpF', 1], ['bumpR', -1]]) if (parts[k]) { const q = clamp(loose[k] - .35, 0, .6); parts[k].rotation.z = q * .22 * (1 + .12 * Math.sin(clock * 31) * lift); parts[k].position.y = (parts[k].userData.home?.y || 0) - q * .12; }
    follow(door, doorTo, dt); if (parts.doorFL) parts.doorFL.rotation.y = -door.at * 1.12;
    if (parts.steer) { parts.steer.rotation.order = 'XYZ'; parts.steer.rotation.set(0, 0, 0); parts.steer.rotateOnAxis(AX, -phys.steerAngle * 11); }
    const br = !dead && (phys.brake > .03 || (phys.hold && !input.throttle)), on = lamps ? .5 : 0; for (const k of TAILS) if (mats[k]) mats[k].emissiveIntensity = dead ? 0 : br ? 2.4 : on; if (mats.brake) mats.brake.emissiveIntensity = br ? 3 : 0; if (van) for (const k of ['tailL', 'tailR', 'brake']) if (vanMats[k]) vanMats[k].emissiveIntensity = dead ? 0 : k === 'brake' ? (br ? 3 : 0) : br ? 2.4 : on; if (mats.head) mats.head.emissiveIntensity = lamps && !dead ? 2.5 : 0;
    if (mats.glass) { const o = me.inside ? .07 : me.wrecked ? 1 : .52; if (mats.glass.opacity !== o) { mats.glass.opacity = o; mats.glass.envMapIntensity = me.inside ? .25 : 1.6; } }
    hinges(); me.flipped = phys.R[4] < .35 && vel.length() < 1.5;
    // tyres on the road
    let rimNoise = 0, leakNoise = 0; const skid = [0, 0], slide = [0, 0], dirtW = W.reduce((n, w) => n + (w.contact && (w.surface === 'dirt' || w.surface === 'grass') ? .25 : 0), 0);
    W.forEach((w, i) => {
      const a = w.front ? 0 : 1, s = w.contact ? clamp((w.slip - .92) * 1.5, 0, 1) * clamp((w.slipSpeed - .7) / 3.2, 0, 1) * clamp(w.load / (2200 * lk), 0, 1.2) : 0, dirt = w.surface === 'dirt' || w.surface === 'grass'; skid[a] = Math.max(skid[a], Math.min(1, s)); slide[a] = Math.max(slide[a], w.slipSpeed);
      if (w.leak && w.flat < .97) leakNoise = Math.max(leakNoise, (1 - w.flat) * Math.min(1, w.leak * 3)); const p = [w.px, w.py, w.pz], sx = Rm(0), sz = Rm(6);
      fx.mark(i + object.id * 8, w.px, w.py, w.pz, sx, sz, w.rim ? .05 : .085 + w.flat * .02, w.rim && av > 1 ? .7 : dirt ? Math.min(.55, av * .06) * (w.contact ? 1 : 0) : s * .72, dirt);
      if (!dirt && s > .25) every('t' + i, s * 34, dt, () => fx.emit('tyre', p, va, s)); if (dirt && w.contact && av > 4) every('d' + i, Math.min(26, av * 1.1 + w.slipSpeed * 3), dt, () => fx.emit('dust', p, va, clamp(av / 20 + w.slipSpeed / 10, 0, 1)));
      if (w.rim && w.contact && av > 2) { rimNoise = Math.max(rimNoise, clamp(av / 14, 0, .8)); if (!dirt) every('r' + i, av * 4, dt, () => fx.emit('spark', p, va, [R(.5), 1, R(.5)])); }
      if (!dirt && w.contact && !w.rim && !w.flat) { w.heat = Math.max(0, (w.heat || 0) + (w.power / lk * s - 9000) * dt); if (w.heat > 1.1e6) { w.heat = 0; phys.puncture(i, .3); } } // a tyre held in a long burnout lets go
    });
    // engine bay
    const spot = (dx, y, dz) => toWorld([fireAt[0] + R(dx), fireAt[1] + y, fireAt[2] + R(dz)]).toArray(), nose = spot(.3, 0, 0), hp = me.health; if (!dead && hp < WEAK.steam) every('s', hp > WEAK.smoke ? 2 + (WEAK.steam - hp) * .6 : 5, dt, () => fx.emit('steam', nose, va, clamp((WEAK.steam - hp) / 16, .25, 1))); if (!dead && hp < WEAK.smoke) every('k', 4 + (WEAK.smoke - hp) * .8, dt, () => fx.emit('smoke', nose, va, clamp((WEAK.smoke + 2 - hp) / 16, .1, 1)));
    let fire = 0; if (me.burning) {
      burn += dt * (dead ? 1 : (.4 + fierce * .6) / Math.sqrt(me.tough)); fire = dead ? clamp(1 - (burn - 16) / 9, 0, 1) : clamp(.12 + burn / 14, .12, 1); every('f', fire * 58, dt, () => { const a = dead ? toWorld([R(S.width * .36), (.5 + Math.random() * .26) * S.height, mid + R(half * .77)]).toArray() : spot(.5, 0, .4); fx.emit('fire', a, va, .75 + fire * .75); }); every('fs', 9 + fire * 9, dt, () => fx.emit('smoke', dead ? toWorld([R(S.width * .3), S.height * .92, mid + R(half * .6)]).toArray() : spot(.4, .32, .1), va, 1));
      if (!dead) { me.health = Math.max(0, me.health - dt * .8 * (1 - me.armor) / me.tough); phys.enginePower = .5; if (burn > 16) explode(); } else if (fire === 0) me.burning = false;
    }
const near = me.camera ? me.camera.getWorldPosition(CP).distanceTo(object.position) : 6; rig.beam(me, lamps && !dead, near, object, [0, cfg.lampY || .72, mid + half - .115], [0, -.1, mid + half + 13.8], 240);
    rig.fire(me, fire, near, toWorld(dead ? [0, 0, mid] : [fireAt[0], fireAt[1], fireAt[2]]), dead ? S.height + .3 : .42, clock);
    if (phys.scrape > .15) every('sc', phys.scrape * 60, dt, () => { const p = toWorld([R(S.width * .41), .3, mid + R(half * .86)]); fx.emit('spark', p.toArray(), va, [R(1), .3, R(1)]); });
    for (const d of debris) { d.v.y -= 9.8 * dt; d.o.position.addScaledVector(d.v, dt); d.o.rotateX(d.w.x * dt); d.o.rotateZ(d.w.z * dt); d.o.rotateY(d.w.y * dt); const g = (world.heightAt(d.o.position.x, d.o.position.z, d.o.position.y + .3) || 0) + .16; if (d.o.position.y < g) { d.o.position.y = g; if (d.v.y < -1.5) audio?.play('soft', .18); d.v.y *= -.28; const f = Math.exp(-dt * 7); d.v.x *= f; d.v.z *= f; d.w.multiplyScalar(f * .9); d.o.quaternion.slerp(flatQ(d.o), Math.min(1, dt * 5)); } }
    const s0 = phys.wheels[0], ground = (W[0].h + W[1].h + W[2].h + W[3].h) / 4; shade.position.set(object.position.x, ground + .02, object.position.z); shade.rotation.set(Math.atan2(W[2].h + W[3].h - W[0].h - W[1].h, spec.wheelbase * 2), me.heading, 0, 'YXZ'); shade.material.opacity = clamp(.75 - (object.position.y - ground) * .6, 0, .75);
    if (!effects) fx.update(dt);
    // air brakes sigh when the pedal comes up at a stop
    if (cfg.voice?.air) { const b = input.brake || 0; if (puffP > .3 && b < .1 && av < 2) puffT = 1; puffP = b; puffT *= Math.exp(-dt * 3.2); leakNoise = Math.max(leakNoise, puffT * .7); }
    if (audio?.ready) {
      const cam = me.camera, dist = cam ? cam.getWorldPosition(CP).distanceTo(object.position) : 6, inside = me.inside ? 1 : 0;
      audio.update({ rpm: phys.rpm, load: phys.engineLoad, throttle: phys.throttle, on: me.key ? me.key.on : phys.engineOn ? 1 : 0, crank: me.key?.crank || 0, speed: vel.length(), gearHz: av * 24 * (phys.gear < 0 ? 1.8 : 1), skidF: skid[0], skidR: skid[1], slideF: slide[0], slideR: slide[1], loose: dirtW, roll: phys.grounded / 4, scrape: phys.scrape > .05 ? phys.scrape : 0, inside, fire, steam: !dead && hp < WEAK.steam ? .5 : 0, horn: input.horn && !dead ? 1 : 0, misfire: phys.misfire || 0, flat: Math.max(...W.map((w) => (w.rim ? 0 : w.flat * w.flat))) * Math.min(1, av / 8), wheelHz: av / (Math.PI * 2 * spec.wheel.radius), rim: rimNoise, hissAir: leakNoise }, dist, inside);
    }
    lastBig *= Math.exp(-dt * 4); me.jolt = lastBig; me.shake = lastBig + phys.scrape * .1 + (av > 5 ? W.reduce((n, w) => n + w.hit, 0) * .05 : 0);
  }
  const Rm = (i) => phys.R[i], CP = new V3(), AX = new V3(0, Math.sin(cfg.steerTilt), -Math.cos(cfg.steerTilt)).negate(), flatQ = (o) => { const e = new THREE.Euler().setFromQuaternion(o.quaternion, 'YXZ'); e.x = 0; e.z = Math.abs(e.z) > 1.57 ? Math.PI : 0; return new THREE.Quaternion().setFromEuler(e); };

  function reset(x, z, heading = 0, y) { repair(); phys.reset(x, z, heading, y); me.velocity.set(0, 0, 0); me.speed = 0; me.heading = heading; posed = pose(); rest = 2; place(1); weld?.step(); }
  function dispose() { rig.drop(me); audio?.dispose(); scene.remove(object, shade); for (const d of debris) scene.remove(d.o); weld?.dispose(); for (const m of meshes) m.geometry.dispose(); for (const h of [...hub, ...drawn]) h.steer.traverse((o) => { if (o.isMesh && !o.userData.own) o.geometry.dispose(); }); if (van) for (const m of van.children) m.geometry.dispose(); if (!effects) fx.dispose(); }
  return me;
}

function blob(THREE) { const c = document.createElement('canvas'); c.width = 64; c.height = 128; const g = c.getContext('2d'), I = g.createImageData(64, 128); for (let y = 0; y < 128; y++) for (let x = 0; x < 64; x++) { const u = Math.max(0, Math.abs(x - 31.5) / 32 - .45) / .5, v = Math.max(0, Math.abs(y - 63.5) / 64 - .6) / .38, a = Math.max(0, 1 - Math.hypot(u, v)); I.data[(y * 64 + x) * 4 + 3] = 235 * a * a * (3 - 2 * a); } g.putImageData(I, 0, 0); return new THREE.CanvasTexture(c); }
