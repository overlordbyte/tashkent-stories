// Where the feet have no ground: swimming, falling from high up, hanging under a parachute, sitting in a boat or a helicopter (people/swim.rs of the Windows game).
// The movements are made here on the skeleton: hands and feet are led along paths, the rest follows. character.js calls `c.free` before a step on foot; true: the body has been moved here.
const SWIM = 1.3, PLUNGE = 8, TERMINAL = 52, NECK = 1.45, TAU = Math.PI * 2; // falls faster than PLUNGE m/s are more than a jump; NECK: height of the water on somebody of 1.78 m who treads it
const clamp = (v, a = 0, b = 1) => (v < a ? a : v > b ? b : v), lerp = (a, b, t) => a + (b - a) * t, ss = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); }, wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a)), S = ['L', 'R'];

export function createSwim({ THREE: T, game }) {
  const city = game.city, V = (x = 0, y = 0, z = 0) => new T.Vector3(x, y, z), X = V(1), Y = V(0, 1), qa = new T.Quaternion(), qb = new T.Quaternion(), qr = new T.Quaternion(), hq = new T.Quaternion(), at = V(), pole = V(), root = V(), rx = (a, q = qa) => q.setFromAxisAngle(X, a);
  const limb = () => [V(), V()], H = [limb(), limb()], F = [limb(), limb()], up = V(0, 1), way = [0, 0]; // where a hand or foot is from its shoulder or hip, and which way the elbow or knee points, in the body's own directions (left, head, chest)
  /** hips: height; q: how the body lies; bend: back; head: turn of the head; stretch: of the toes. Into `p` */
  function figure(K, p, hips, q, bend, head, stretch) {
    const { rig, mot } = K, I = rig.idx, k = rig.motion.scale; mot.sample(K.idle, 0, p, { loop: false }); p.hips.set(0, hips, 0); p.n[0].copy(q); rx(bend / 3); for (const b of ['spine', 'spine1', 'spine2']) p.n[I[b]].copy(qa); p.n[I.neck].identity().slerp(head, 0.5); p.n[I.head].copy(p.n[I.neck]); rig.fk(p);
    for (let i = 0; i < 2; i++) { const s = S[i], D = qb.copy(rig.D[I.spine2]); at.copy(H[i][0]).multiplyScalar(k).applyQuaternion(D).add(rig.P[I['upperArm' + s]]); rig.reach(I['upperArm' + s], I['foreArm' + s], I['hand' + s], at, pole.copy(H[i][1]).applyQuaternion(D), 1, p); p.n[I['hand' + s]].identity();
      at.copy(F[i][0]).multiplyScalar(k).applyQuaternion(q).add(rig.P[I['thigh' + s]]); rig.reach(I['thigh' + s], I['calf' + s], I['foot' + s], at, pole.copy(F[i][1]).applyQuaternion(q), 1, p); qb.copy(rig.D[I['calf' + s]]).multiply(rx(stretch)); rig.setD(I['foot' + s], qb, p); }
  }
  /** Upright: hands stroke the water before the chest, legs go round like an egg beater */
  function treading(K, p, ph) {
    const a = ph * TAU, s = Math.sin(a * 1.5); for (let i = 0; i < 2; i++) { const e = i ? -1 : 1, b = a * e + i * Math.PI; H[i][0].set(e * (0.24 + 0.17 * s), -0.2 + 0.03 * Math.cos(a * 3), 0.36 - 0.07 * s); H[i][1].set(e * 0.7, -0.6, -0.4); F[i][0].set(e * (0.17 + 0.1 * Math.sin(b)), -0.67 + 0.06 * Math.cos(b), 0.1 + 0.13 * Math.cos(b)); F[i][1].set(e * 0.6, 0, 1); }
    figure(K, p, K.rig.restP[0].y + 0.02, rx(0.16, qr), 0.06, rx(-0.16, hq), 0.7);
  }
  /** Freestyle: one arm pulls under the body while the other comes forward over the water, the body rolls along, the legs beat; the face comes up for air to one side */
  function crawl(K, p, ph, v) {
    const a = ph * TAU; for (let i = 0; i < 2; i++) { const e = i ? -1 : 1, b = a + i * Math.PI, sn = Math.sin(b), cs = Math.cos(b), over = Math.max(0, -sn), r = 0.56 - 0.1 * Math.max(0, sn) - 0.12 * over; // 0 stretched ahead, a quarter below the chest, half at the thigh, three quarters over the water
      H[i][0].set(e * (0.04 + 0.16 * over), cs * r, sn * r * (sn < 0 ? 0.85 : 1)); H[i][1].set(e * 0.9, 0.1, -0.2 - over); F[i][0].set(e * 0.05, -0.8, 0.02 + Math.sin(a * 3 + i * Math.PI) * 0.13); F[i][1].set(0, 0, 1); }
    figure(K, p, NECK - 0.13, rx(1.4 - 0.05 * v, qr).multiply(qa.setFromAxisAngle(Y, Math.sin(a) * 0.38)), -0.12, rx(-0.42, hq).multiply(qa.setFromAxisAngle(Y, 0.75 * ss(0.3, 0.9, Math.sin(a)))), 1.1);
  }
  const face = (w) => { for (let i = 0; i < 2; i++) { const e = i ? -1 : 1; H[i][0].set(e * 0.47, 0.24 + w * e, -0.12); H[i][1].set(e, -0.4, 0.3); F[i][0].set(e * 0.27, -0.63, -0.26 - w); F[i][1].set(e * 0.4, -0.2, 1); } }; // face down with arms and legs apart

  let spare = null;
  /** Gives a person the way to move without ground. player: the one at the keys */
  function attach(c, player = false, other = null) {
    if (c.free) return c.swim; const w = c.swim = { depth: 0, wind: 1, pack: false, chute: 0, splash: 0, seat: null, grips: null, mix: 0, soft: 1, phase: 0, lying: 0, tired: false, bank: 0, turn: 0, t: 0, vel: V(), fall: 0, other }; // depth: of the water around the legs; wind: breath for swimming fast; pack: a parachute on the back; chute: how far it is open
    function begin(K, m, soft) { K.snap.copy(K.rig.pose); w.mix = w.soft = soft; w.turn = 0; w.t = 0; w.vel.copy(K.st.vel).setY(0); K.st.drop = K.st.dropV = 0; if (m !== 'swim') w.lying = 0; c.grounded = m !== 'glide'; K.setMode(m); }
    function onFeet(K) { w.chute = 0; w.pack = false; K.snap.copy(K.rig.pose); K.lean.rotation.set(0, 0, 0); c.object.rotation.set(0, c.heading, 0); c.grounded = true; c.vy = 0; K.st.vel.copy(w.vel); K.setMode('move'); K.stands(0.12); }
    function settle(K, dt) { if (w.mix > 0) { w.mix -= dt; K.rig.pose.blend(K.snap, ss(0, 1, w.mix / w.soft)); } K.rig.fk(); }
    let kit = null; w.board = () => { begin(kit, 'craft', 0.35); c.speed = 0; w.vel.set(0, 0, 0); };
    /** Out of the seat: beside it on foot, into the water, or into the air with the speed it had */
    w.quit = (p, v, pack) => { if (c.mode !== 'craft') return; w.seat = w.grips = null; c.object.position.copy(p); w.vel.copy(v).setY(0); onFeet(kit); c.speed = 0; c.vy = v.y; c.grounded = false; w.pack = pack; w.dry = 0.2; };
    c.free = (dt, input, K) => {
      kit = K; const p = c.position, m = c.mode; w.splash = 0; spare ??= K.pose(); if (w.other) return mirror(dt, K);
      if (m === 'move' || m === 'getup') {
        if (player && (game.modes?.match || game.inMetro)) { w.depth = 0; return false; }
        w.depth = p.y < 1 && !city.water.empty ? Math.max(0, -city.heightAt(p.x, p.z, p.y)) : 0; const v = c.vy;
        if (w.depth > SWIM && p.y < (c.grounded ? -SWIM + 0.1 : -0.8)) { if (!c.grounded || m === 'getup') w.splash = clamp(-v / 9, 0.3, 1); if (c.grounded && p.y < -1.6) p.y = -1.5; begin(K, 'swim', 0.45); c.vy = c.grounded && m === 'move' ? Math.max(-6, v) : 0; } // out of a car on the bed: up at once
        else if (!c.grounded && (v < -PLUNGE || w.pack) && c.alive) { begin(K, 'glide', 0.5); c.vy = v; } else return false;
      }
      if (c.mode === 'swim') { swim(dt, input, K); return true; } if (c.mode === 'glide') { glide(dt, input, K); return true; } if (c.mode === 'craft') { aboard(dt, K); return true; } return false;
    };
    const deep = (x, z) => Math.max(0, -city.heightAt(x, z, -0.5));

    // ---------- in the water
    function swim(dt, input, K) {
      const p = c.position; w.t += dt; w.depth = deep(p.x, p.z); let gx = input.x || 0, gz = input.z || 0, gait = input.gait;
      if (!player) { gait = 'run'; const g = city.water.ashore(p.x, p.z, way); if (g) { gx = g[0]; gz = g[1]; } else { gx = Math.sin(c.heading); gz = Math.cos(c.heading); } } // who fell in wants out
      if (!c.alive) gx = gz = 0; const mag = Math.min(1, Math.hypot(gx, gz)), fast = gait === 'sprint' && mag > 0.1 && !w.tired; w.wind = clamp(w.wind + (fast ? -dt / 13 : dt / 9)); if (w.wind <= 0) w.tired = true; else if (w.wind > 0.4) w.tired = false;
      const diff = mag > 0.05 ? wrap(Math.atan2(gx, gz) - c.heading) : 0; w.turn += (clamp(diff * 3, -2.1, 2.1) - w.turn) * Math.min(1, dt * 4); c.heading = wrap(c.heading + w.turn * dt); // the water carries a body round slowly
      const to = mag * (fast ? 2.7 : gait === 'walk' ? 0.9 : w.tired ? 1.2 : 1.7) * (1 - 0.75 * ss(0.6, 2.2, Math.abs(diff))); c.speed += (to - c.speed) * Math.min(1, dt * (to > c.speed ? 1.7 : 1.1)); const k = Math.min(1, dt * 3); w.vel.x += (Math.sin(c.heading) * c.speed - w.vel.x) * k; w.vel.z += (Math.cos(c.heading) * c.speed - w.vel.z) * k; w.vel.y = 0; p.x += w.vel.x * dt; p.z += w.vel.z * dt;
      const h = city.collide(p.x, p.z, 0.35, 0); if (h) { p.x = h.x; p.z = h.z; c.speed *= 0.9; }
      c.vy = clamp(c.vy + ((-NECK - p.y) * 14 - c.vy * 4.5) * dt, -6, 2.5); p.y = Math.max(p.y + c.vy * dt, -w.depth - 0.4); // up from a dive, and floating; whoever falls in goes under first
      if (w.depth < SWIM - 0.12) { p.y = -w.depth; onFeet(K); return; } // ground under the feet again
      afloat(dt, K);
    }
    function afloat(dt, K) {
      const v = c.speed, was = w.phase; w.lying += ((c.alive ? ss(0.25, 1.1, v) : 1) - w.lying) * Math.min(1, dt * 2.6); if (c.alive) w.phase += dt * lerp(0.62, 0.42 + v * 0.23, w.lying); if (w.lying > 0.5) for (const o of [0, 0.5]) if (Math.floor(was - o) !== Math.floor(w.phase - o)) w.splash = 0.05 + 0.05 * v;
      const P = K.rig.pose, l = w.lying; if (l < 0.999) treading(K, P, w.phase); if (l > 0.001) { crawl(K, spare, w.phase, v); P.blend(spare, l); } P.hips.y += Math.sin(w.t * 1.9) * 0.025;
      c.object.rotation.set(0, c.heading, 0); K.lean.rotation.set(0, 0, -w.turn * 0.12 * l); settle(K, dt);
    }

    // ---------- in the air: falling, and hanging under the canopy once it is open
    function glide(dt, input, K) {
      const p = c.position, y = p.y; w.t += dt; let g = city.heightAt(p.x, p.z, y); const water = y < 60 ? Math.max(0, -city.heightAt(p.x, p.z, Math.min(y, 0.5))) : 0; if (water > 0) g = Math.max(0, g);
      if (input.jump && w.pack && c.alive && y - g > 6 && w.chute === 0) { w.pack = false; w.chute = 0.01; w.opened = true; } if (w.chute > 0) w.chute = Math.min(1, w.chute + dt * 1.3);
      const o = w.chute, gx = input.x || 0, gz = input.z || 0, mag = Math.min(1, Math.hypot(gx, gz)), diff = mag > 0.1 ? wrap(Math.atan2(gx, gz) - c.heading) : 0; w.turn += (clamp(diff, -1, 1) * lerp(1.5, 1.1, o) - w.turn) * Math.min(1, dt * 2.2); c.heading = wrap(c.heading + w.turn * dt); w.bank += (-w.turn * 0.42 * o - w.bank) * Math.min(1, dt * 2.5);
      const ahead = lerp(mag * 9, 3.4 + 3.4 * mag, o), k = Math.min(1, dt * lerp(0.35, 1.1, o)); w.vel.x += (Math.sin(c.heading) * ahead - w.vel.x) * k; w.vel.z += (Math.cos(c.heading) * ahead - w.vel.z) * k; w.vel.y = 0; // under the canopy it goes ahead by itself; without one a little can be steered
      const sink = lerp(TERMINAL, 4.4 + Math.abs(w.turn) * 1.3 - 2.2 * (1 - ss(1, 6, y - g)), ss(0.05, 0.9, o)); // pulls the lines just before the ground
      if (-c.vy < sink) c.vy = Math.max(-sink, c.vy - 9.81 * dt * Math.max(0, 1 - (c.vy / TERMINAL) ** 2)); else c.vy += (-sink - c.vy) * Math.min(1, dt * 2.6 * o);
      c.speed = Math.hypot(w.vel.x, w.vel.z); p.x += w.vel.x * dt; p.y += c.vy * dt; p.z += w.vel.z * dt;
      const h = p.y + 0.7 > 2.5 ? city.wallAt(p.x, p.z, 0.6, p.y + 0.7) : city.collide(p.x, p.z, 0.35, p.y + 0.9); if (h) { const n = Math.min(0, w.vel.x * h.nx + w.vel.z * h.nz) * 1.3; p.x = h.x; p.z = h.z; w.vel.x -= h.nx * n; w.vel.z -= h.nz * n; }
      if (water > 1.2 && p.y < -0.3) { const v = -c.vy; w.chute = 0; w.pack = false; begin(K, 'swim', 0.3); w.splash = 1; c.vy = -Math.min(6, v); if (v > 17) c.hurt((v - 17) * 4.5, 'torso', V(0, 1, 0), false); if (c.mode === 'swim') swim(dt, input, K); return; } // soft from the height of a house, hard from far up
      if (water <= 0) g = city.heightAt(p.x, p.z, Math.max(p.y, y - 0.5));
      if (p.y <= g && water <= 1.2) { const v = -c.vy; p.y = g; onFeet(K); K.st.dropV += Math.min(3.2, v * 0.62); c.sound?.step(3 + Math.min(9, v) * 0.5); if (v > 5.2) { c.sound?.thud(v); c.hurt((v - 4.8) ** 2 * 1.9, Math.random() < 0.5 ? 'legL' : 'legR', V(0, 1, 0)); if (c.mode === 'move') c.knockDown(V(0, -v * 0.4, 0)); } else c.speed = Math.min(3, c.speed); K.rig.fk(); return; }
      hang(dt, K);
    }
    function hang(dt, K) {
      const e = ss(0, 0.7, w.chute), b = Math.sin(w.t * 5) * 0.04, P = K.rig.pose; face(b); figure(K, P, K.rig.restP[0].y, rx(1.25, qr), -0.45, rx(-0.6, hq), 0.9);
      if (e > 0) { const swing = Math.sin(w.t * 1.3) * 0.05; for (let i = 0; i < 2; i++) { const s = i ? -1 : 1; H[i][0].set(s * 0.12, 0.42 - 0.16 * Math.max(0, w.turn * s), 0.16); H[i][1].set(s, -0.5, 0.2); F[i][0].set(s * 0.04, -0.76, 0.16 + swing * s); F[i][1].set(0, 0, 1); } figure(K, spare, K.rig.restP[0].y, rx(-0.08 + swing, qr), 0.05, rx(0.12, hq), 0.5); P.blend(spare, e); }
      c.object.rotation.set(0, c.heading, 0); K.lean.rotation.set(0, 0, w.bank); settle(K, dt);
    }

    // ---------- another player: is where their own browser says; only the pose is made here
    function mirror(dt, K) {
      const m = c.mode; if (m === 'craft') { aboard(dt, K); return true; } if (m !== 'move' && m !== 'swim' && m !== 'glide') return false; const a = c.alive && w.other(), p = c.position; let want = null;
      if (a && a.y < -0.8 && !city.water.empty && city.heightAt(a.x, a.z, a.y) < -1.1) want = 'swim'; else if (a && a.y > Math.max(0, city.heightAt(a.x, a.z, a.y)) + 3 && !game.inMetro) want = 'glide';
      if (!want) { if (m !== 'move') onFeet(K); return false; } if (m !== want) { begin(K, want, 0.4); w.fall = 0; } w.t += dt;
      const k = 1 - Math.exp(-dt * 8), y = p.y; p.x += (a.x - p.x) * k; p.y += (a.y - p.y) * k; p.z += (a.z - p.z) * k; const d = wrap(a.h - c.heading); w.turn += (clamp(d * 3, -1.5, 1.5) - w.turn) * k; c.heading = wrap(c.heading + d * k); c.speed = a.v; w.vel.set(0, 0, 0);
      if (want === 'swim') afloat(dt, K); else { w.fall += ((p.y - y) / dt - w.fall) * Math.min(1, dt * 3); w.chute = clamp(w.chute + (w.t > 0.6 && w.fall > -10 ? dt : -dt)); w.bank += (-w.turn * 0.3 * w.chute - w.bank) * Math.min(1, dt * 2.5); hang(dt, K); } return true;
    }

    // ---------- in the seat of a boat or a helicopter, which says where that is: seat { p, q }, grips: what the hands hold
    function aboard(dt, K) {
      w.t += dt; c.grounded = true; c.vy = 0; if (w.seat) { c.object.position.copy(w.seat.p); c.object.quaternion.copy(w.seat.q); root.set(0, 0, 1).applyQuaternion(w.seat.q); c.heading = Math.atan2(root.x, root.z); } K.lean.rotation.set(0, 0, 0);
      const { rig, mot } = K, I = rig.idx, P = rig.pose; mot.sample('sit', w.t % Math.max(0.1, mot.clips.sit.dur), P); settle(K, dt); if (!w.grips || !w.seat) return; qa.copy(w.seat.q).invert();
      for (let i = 0; i < 2; i++) { const s = S[i]; at.copy(w.grips[i]).sub(w.seat.p).applyQuaternion(qa); rig.reach(I['upperArm' + s], I['foreArm' + s], I['hand' + s], at, pole.set(i ? -0.5 : 0.5, -0.6, -0.6).applyQuaternion(rig.D[I.spine2]), 1, P); }
    }
    return w;
  }
  return { attach };
}
