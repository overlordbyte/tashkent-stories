// Motorcycle dynamics on top of the car core: a 6-DOF body on two sprung wheels with round tyres.
// Nothing holds it up but its rider, who steers into the fall, leans it into a bend by counter-steering,
// and puts a foot down when it stops. Ordinary steering, braking and kerbs never drop it (maxLean is 24 degrees);
// a hard hit, a push from a car or losing the rider does.
import { CarPhysics, SURFACES, COBALT, G, H, SAMPLE, clamp, approach, table, noise, grip } from './physics.js';

export const JAWA = {
  mass: 245, ownMass: 165, // with and without a rider of 80 kg
  cgHeight: .66, frontWeight: .46, wheelbase: 1.374, halfTrack: 0, rake: .464, trail: .09,
  inertia: [34, 30, 15], // pitch, yaw, roll
  size: { length: 2.0, width: .74, height: 1.07 },
  wheel: { radius: .312, mass: 15, inertia: .62, stiffness: 145000, damping: 420, crown: .052 },
  spring: [10500, 15500], bump: [620, 700], rebound: [980, 1150], antiRoll: [0, 0], travel: [-.07, .075],
  tyre: { ...COBALT.tyre, mu: 1.02, loadSens: .04, peakSlip: .12, peakAngle: .13, relaxX: .16, relaxY: .16 },
  steerLock: .62, maxLean: .42, tyreDrop: .06, brakeTorque: 850, brakeFront: .66, handbrakeTorque: 330, burstLoad: 9000,
  dragArea: .62, rolling: .016, efficiency: .93, peakTorque: 36, converter: .00062,
  engine: { inertia: .03, idle: 1150, redline: 5900, cut: 6300, curve: [[0, 12], [1000, 20], [2000, 27], [3000, 32], [4000, 35], [4750, 36], [5250, 34.5], [5800, 29], [6300, 18]] },
  gears: [3.16, 1.92, 1.33, 1], reverse: 3.2, finalDrive: 5.1, drive: 'rear',
};

// A bicycle: the same two wheels, light, without springs to speak of and without an engine. legs: how hard the rider pushes (N) and the speed (m/s) at which
// the legs can no longer follow, pedalling calmly and standing on the pedals; ratio: turns of the wheel for one of the pedals. The gas goes from 0 to CALM for calm
// pedalling and on to 1 for a sprint.
export const CALM = .6;
export const CHIGIRTKA = {
  ...JAWA, mass: 95, ownMass: 15, cgHeight: .80, frontWeight: .42, wheelbase: 1.06, rake: .314, trail: .06, inertia: [15, 10, 9],
  size: { length: 1.80, width: .60, height: 1.05 }, wheel: { radius: .34, mass: 3, inertia: .16, stiffness: 70000, damping: 260, crown: .017 },
  spring: [42000, 48000], bump: [620, 700], rebound: [700, 800], travel: [-.02, .02], tyre: { ...JAWA.tyre, mu: .95 },
  steerLock: .85, maxLean: .40, tyreDrop: .02, brakeTorque: 260, brakeFront: .6, handbrakeTorque: 60, burstLoad: 1e9, dragArea: .55, rolling: .011,
  legs: { push: [130, 200], end: [7.8, 13.75], ratio: 2.7 }, peakTorque: 0, converter: 0, engine: { inertia: .03, idle: 0, redline: 100, cut: 100, curve: [[0, 0], [100, 0]] }, gears: [1], reverse: 1, finalDrive: 1,
};

export class BikePhysics extends CarPhysics {
  constructor(world, spec = JAWA) {
    super(world, { ...spec }); this.full = spec; const s = this.spec, cz = this.cg[2], w0 = this.wheels[0], w2 = this.wheels[2];
    this.wheels = [w0, w2]; for (const w of this.wheels) { w.side = 1; w.x = 0; }
    // what touches the road when it lies down: grips, pegs, tank, tail, lamp, engine, saddle and mudguard
    // written for the JAWA, stretched to the size of this one
    const kx = s.size.width / JAWA.size.width, ky = s.size.height / JAWA.size.height, kz = s.size.length / JAWA.size.length; this.end = .78 * kz;
    this.points = [[.36, 1.04, .24], [-.36, 1.04, .24], [.25, .30, -.15], [-.25, .30, -.15], [.17, .82, .2], [-.17, .82, .2], [.10, .74, -.60], [-.10, .74, -.60], [.09, .88, .62], [-.09, .88, .62], [.16, .22, -.05], [-.16, .22, -.05], [0, .82, -.3], [0, 1.06, .33]]
      .map(([x, y, z]) => ({ x: x * kx, y: y * ky - s.cgHeight, z: z * kz - cz, h: 0, was: false }));
    this.crank = 0; this.touch = Math.min(1, s.mass / 100) /* a light one is not thrown up by the road it lies on */; this.rider = true; this.reset(0, 0, 0);
  }

  set rider(on) { on = !!on; if (this.on === on) return; this.on = on; this.park = !on && !this.fallen && Math.abs(this.speed) < 3 && Math.abs(this.lean) < .5 ? 2.5 : 0; // getting off while it still rolls: brake and put the side stand down
    const s = this.spec; const S = this.full; s.mass = on ? S.mass : S.ownMass || S.mass - 80; const k = on ? 1 : .72; s.inertia = S.inertia.map((v) => v * k); for (const w of this.wheels) { const f = w.front ? s.frontWeight : 1 - s.frontWeight; w.preload = s.mass * f * G - s.wheel.mass * G; } }
  get rider() { return this.on; }
  // lean to the left of upright, radians, seen along the bike
  get lean() { const R = this.R; return Math.atan2(-R[3], Math.hypot(R[4], 1e-6) * Math.sign(R[4] || 1)); }

  reset(x, z, heading = 0, y) { super.reset(x, z, heading, y); this.air2 = 0; this.fallen = false; this.foot = 1; this.steerAngle = 0; this.want = 0; this.park = 0; this.brace = 0; if (this.on === false) this.tip(.17); }
  tip(a) { const s = Math.sin(a / 2), c = Math.cos(a / 2), [x, y, z, w] = this.q; this.q = [x * c - y * s, y * c + x * s, z * c - w * s, w * c + z * s]; this.toMatrix(); const u = this.dir(0, this.cg[1], this.cg[2]), o = this.world.heightAt(this.p[0], this.p[2], this.p[1]) || 0; this.p[1] = o + u[1] + .015; this.sample(); }

  settle(h) {
    const W = this.wheels, pitch = clamp(-(W[0].h - W[W.length > 2 ? 2 : 1].h) / this.spec.wheelbase, -.6, .6), a = Math.atan(pitch) / 2, [, y, , w] = this.q;
    this.q = [w * Math.sin(a), y * Math.cos(a), -y * Math.sin(a), w * Math.cos(a)]; this.toMatrix(); const u = this.dir(0, this.cg[1], this.cg[2]); this.p[1] = (W[0].h + W[W.length > 2 ? 2 : 1].h) / 2 + u[1] + .01; this.sample();
  }

  sample() {
    if (this.wheels.length > 2) return super.sample();
    const world = this.world, E = .11, l = Math.hypot(this.R[2], this.R[8]) || 1, hx = this.R[2] / l, hz = this.R[8] / l;
    for (const w of this.wheels) {
      const a = this.dir(0, w.rest + w.y, w.z), x = this.p[0] + a[0], y = this.p[1] + a[1], z = this.p[2] + a[2], at = (u, v) => world.heightAt(x + hx * u + hz * v, z + hz * u - hx * v, y) || 0;
      const h = at(0, 0), f = at(E, 0), b = at(-E, 0), g0 = clamp((f - b) / (2 * E), -.7, .7), g = Math.abs(g0) > .4 && g0 * this.speed < 0 ? 0 : g0 /* a tyre rolls off an edge, it is not thrown forward by it */, c = clamp((at(0, E) - h) / E, -.7, .7);
      w.gx = g * hx + c * hz; w.gz = g * hz - c * hx; w.h = Math.max(h, (f + b) / 2 * .5 + h * .5); w.sx = x; w.sz = z;
      if ((this.tick / SAMPLE + (w.front ? 0 : 6)) % 12 < 1) w.surface = world.surfaceAt ? world.surfaceAt(x, z, y) : 'asphalt';
    }
    for (const k of this.points) { const a = this.dir(k.x, k.y, k.z); k.h = this.R[4] < .85 || this.fallen ? world.heightAt(this.p[0] + a[0], this.p[2] + a[2], this.p[1] + a[1] + .25) || 0 : Math.min(this.wheels[0].h, this.wheels[1].h) - .02; }
  }

  // A brush against a tree, a wall or a car: the rider takes it with knees and arms, so it slows and turns the bike but does not tip it.
  // Harder knocks keep their full leverage.
  kick(j, r) {
    const dv = Math.hypot(...j) / this.spec.mass, up = this.on && !this.fallen && this.grounded; if (!up || dv < .05) return super.kick(j, r);
    const f = clamp((dv - 4) / 3, .12, 1); if (dv < 6) this.brace = 1.2; super.kick(j, [r[0] * f, r[1] * f, r[2] * f]);
  }

  walls() { // narrow body: three small circles low down, plus the bars when leaning
    const col = this.world.collide; if (!col) return; const r = .2;
    for (const z of [this.end, -this.end, 0]) {
      const a = this.dir(0, (z ? -.3 : -.1), z - this.cg[2]), x = this.p[0] + a[0], zz = this.p[2] + a[2], c = col.call(this.world, x, zz, r, this.p[1] - this.cg[1]); if (!c) continue;
      const d = Math.hypot(c.x - x, c.z - zz), l = Math.hypot(c.nx, c.nz) || 1, nx = c.nx / l, nz = c.nz / l; this.p[0] += c.x - x; this.p[2] += c.z - zz; this.bounce([nx, 0, nz], [a[0] - nx * (r - d), a[1], a[2] - nz * (r - d)], .35);
    }
  }

  substep(ctl) {
    const s = this.spec, W = this.wheels, R = this.R, h = H, p = this.p, v = this.speed, av = Math.abs(v), on = this.on && !this.fallen;
    this.throttle = approach(this.throttle, on ? clamp(ctl.throttle || 0, 0, 1) : 0, h * 6); this.brake = approach(this.brake, on ? s.legs ? Math.max(.6 * clamp(ctl.brake || 0, 0, 1), clamp(ctl.handbrake || 0, 0, 1)) /* both levers */ : clamp(ctl.brake || 0, 0, 1) : 0, h * 5); this.handbrake = approach(this.handbrake, clamp(ctl.handbrake || 0, 0, 1), h * 9);
    this.steer = approach(this.steer, on ? clamp(ctl.steer || 0, -1, 1) : 0, h * (Math.abs(ctl.steer || 0) < .05 ? 3.6 : 2.6));

    // ---- the rider's balance
    const phi = this.lean, w = this.w, roll = -(w[0] * R[2] + w[1] * R[5] + w[2] * R[8]); // + is leaning further left
    const v2 = Math.max(v * v, .01), road = Math.min(SURFACES[W[0].surface]?.mu ?? 1, SURFACES[W[1].surface]?.mu ?? 1), limit = Math.min(s.maxLean, Math.atan(s.tyre.mu * road * .5)) * (1 - .35 * this.brake), k = this.steer * Math.min(Math.tan(s.steerLock * .92) / s.wheelbase, G * Math.tan(limit) / v2);
    const goal = clamp(Math.atan(v2 * k / G), -limit, limit); this.want = approach(this.want, goal, h * (goal * this.want < 0 || Math.abs(goal) < Math.abs(this.want) ? 1.3 : .75)); // eases into a bend, comes upright a little quicker
    const err = phi - this.want, vs2 = Math.max(v * v, 12), quick = clamp((av - 1.2) / 3.5, 0, 1), dirv = v < -.3 ? -1 : 1;
    let d; if (on) { const turn = s.wheelbase / vs2 * (G * Math.tan(clamp(phi, -1.1, 1.1)) * Math.min(1, v * v / 12) + (34 * err + 8.5 * roll)) * quick, slow = Math.atan(k * s.wheelbase) * (1 - quick); d = clamp(turn * dirv + slow, -s.steerLock, s.steerLock); } else d = clamp(phi * .32, -.5, .5) * Math.min(1, av / 3) + noise(this.time * 2.3, 7.7) * .02; // riderless: caster alone, steady at speed, then it wobbles and falls
    this.steerAngle = approach(this.steerAngle, d, h * (on ? 9 : 4)); this.foot = on ? clamp(1 - (av - .5) / 1.6, 0, 1) : 0;

    // ---- engine, or the legs of the rider: their push fades as the pedals run away from the feet
    const L = s.legs, dA = 1; let axle = L ? 0 : this.engineTorque(W[1].omega, h) * (on ? 1 : 0);
    if (L) { const u = clamp((this.throttle - CALM) / (1 - CALM), 0, 1), end = L.end[0] + (L.end[1] - L.end[0]) * u, turns = on && this.gear > 0 && this.throttle > .02; this.we = this.rpm = 0; axle = turns ? (L.push[0] + (L.push[1] - L.push[0]) * u) * Math.min(1, this.throttle / CALM) * clamp(1 - (Math.max(v, 0) / end) ** 2, 0, 1) * s.wheel.radius : 0; if (turns) this.crank = (this.crank + Math.max(v, 1.2) / s.wheel.radius / L.ratio * h) % (Math.PI * 2); else if (on && av > 1) { const u = this.crank % Math.PI; if (u) this.crank = Math.PI - u < h * 3 ? 0 : this.crank + h * 3; } } // freewheeling: the pedals come level
    if (this.gear < 0) axle = on && this.throttle > .05 ? clamp((-1.3 - v) * 260, L ? -40 : -90, L ? 40 : 90) : 0; // no reverse gear: the rider paddles back with the feet

    const coast = on && this.throttle < .02 && this.gear > 0 ? L ? .25 * clamp(1.6 - av, 0, 1) : clamp((6.5 - av) / 2.5, 0, 1) : 0; if (axle > 0 && on && this.throttle < .02) axle = 0; // clutch in: it rolls out and stops, a motorcycle does not creep
    if (this.park > 0) this.park = this.fallen || av > 3.6 ? 0 : this.park - h;

    const share = on ? Math.sqrt(Math.max(.12, 1 - (Math.tan(Math.min(1, Math.abs(phi))) / (s.tyre.mu * road)) ** 2)) : 1; // what the bend leaves of the grip: a rider brakes and opens the gas less while leaning
    if (s.tc && axle > 0) { // strong engines: never more pull than the weight can hold down, less while the front wheel is already up or the rear one spins
      const slope = (W[0].h - W[1].h) / s.wheelbase, nose = Math.asin(clamp(R[5], -1, 1)) - slope, rate = -(w[0] * R[0] + w[1] * R[3] + w[2] * R[6]), most = s.mass * G * s.frontWeight * s.wheelbase / s.cgHeight * s.wheel.radius * clamp(1.05 - .25 * s.tc - Math.max(0, nose - .05) * 6 - Math.max(0, rate) * .5, .05, 1), spin = clamp(1 - (W[1].slip - .8) * 1.2, .2, 1);
      axle = Math.min(axle * (1 - s.tc * (1 - spin)), most);
    }
    const bite = (i, q) => q * s.tyre.mu * road * W[i].load * s.wheel.radius * share + 6; axle = clamp(axle, -bite(1, .35), bite(1, s.tc ? 1 : .85));
    let fx = 0, fy = -s.mass * G, fz = 0, tx = 0, ty = 0, tz = 0;
    const add = (ax, ay, az, rx, ry, rz) => { fx += ax; fy += ay; fz += az; tx += ry * az - rz * ay; ty += rz * ax - rx * az; tz += rx * ay - ry * ax; };
    const sp = Math.hypot(...this.v), drag = .6 * s.dragArea * sp; add(-drag * this.v[0], -drag * this.v[1], -drag * this.v[2], R[1] * .12, R[4] * .12, R[7] * .12);
    const ux = R[1], uy = R[4], uz = R[7], cr = s.wheel.crown, kc = Math.cos(s.rake), ks = Math.sin(s.rake); let grounded = 0;
    for (let i = 0; i < 2; i++) {
      const w = W[i], a = i, rx = ux * (w.rest + w.y) + R[2] * w.z, ry = uy * (w.rest + w.y) + R[5] * w.z, rz = uz * (w.rest + w.y) + R[8] * w.z, cx = p[0] + rx, cy = p[1] + ry, cz = p[2] + rz, sf = SURFACES[w.surface] || SURFACES.asphalt;
      const nl = 1 / Math.sqrt(1 + w.gx * w.gx + w.gz * w.gz), nx = -w.gx * nl, ny = nl, nz = -w.gz * nl;
      if (w.leak > 0 && w.flat < 1) w.flat = Math.min(1, w.flat + w.leak * h);
      if (w.flat > .9 && w.rim < 1) { w.wear += (Math.abs(w.omega) * .02 + w.slipSpeed * .05) * h; if (w.wear > 6) { w.rim = 1; this.events.push({ type: 'rim', wheel: i }); } }
      const soft = w.flat * w.flat, rad = s.wheel.radius - soft * s.tyreDrop - w.rim * .018, st = i ? 0 : this.steerAngle; w.steer = st;
      // axle direction, turned about the raked steering head
      const cs = Math.cos(st), sn = Math.sin(st), lx0 = cs, ly0 = -sn * ks * 1, lz0 = -sn * kc; // left vector turned about (0, cos, -sin)
      let lx = R[0] * lx0 + R[1] * ly0 + R[2] * lz0, ly = R[3] * lx0 + R[4] * ly0 + R[5] * lz0, lz = R[6] * lx0 + R[7] * ly0 + R[8] * lz0;
      const nl2 = nx * lx + ny * ly + nz * lz; // sine of the camber
      let dx = nl2 * lx - nx, dy = nl2 * ly - ny, dz = nl2 * lz - nz; const dl = Math.hypot(dx, dy, dz) || 1; dx /= dl; dy /= dl; dz /= dl; // from the hub down to the road, in the wheel plane
      const ax = rx + dx * (rad - cr) - nx * cr, ay = ry + dy * (rad - cr) - ny * cr, az = rz + dz * (rad - cr) - nz * cr, qx = p[0] + ax, qy = p[1] + ay, qz = p[2] + az;
      const ground = w.h + w.gx * (qx - w.sx) + w.gz * (qz - w.sz) + sf.rough * .7 * (noise(qx / sf.wave, qz / sf.wave) + .45 * noise(qx * 3.1 / sf.wave, qz * 3.1 / sf.wave)), pen = (ground - qy) * ny + .008;
      const V = this.v, O = this.w, px = V[0] + O[1] * az - O[2] * ay, py = V[1] + O[2] * ax - O[0] * az, pz = V[2] + O[0] * ay - O[1] * ax, up = nx * ux + ny * uy + nz * uz;
      const rise = px * nx + py * ny + pz * nz + w.vy * up; let load = 0; if (pen > 0) load = clamp(s.wheel.stiffness * (rise > .3 && this.landed < .6 ? Math.min(pen, .015) : pen) - s.wheel.damping * rise, 0, 9000); // a tyre pressed deep by a landing does not give all of it back
      let hx = ly * nz - lz * ny, hy = lz * nx - lx * nz, hz = lx * ny - ly * nx; const hl = 1 / (Math.hypot(hx, hy, hz) || 1); hx *= hl; hy *= hl; hz *= hl; // rolling direction
      const gx = ny * hz - nz * hy, gy = nz * hx - nx * hz, gz = nx * hy - ny * hx, vx = px * hx + py * hy + pz * hz, vy = px * gx + py * gy + pz * gz, T = s.tyre, ang = T.peakAngle * (1 + 1.4 * soft), avx = Math.abs(vx), re = rad - cr * (1 - Math.sqrt(Math.max(0, 1 - nl2 * nl2)));
      const sx = w.omega * re - vx, sy = -vy; let Fx = 0, Fy = 0; w.contact = load > 0;
      if (load > 0) {
        grounded++; const rl = Math.max(avx, .3 * Math.abs(w.omega * re)); w.ux = (w.ux + sx * h) / (1 + rl * h / T.relaxX); w.uy = (w.uy + sy * h) / (1 + avx * h / T.relaxY);
        const mu = T.mu * sf.mu * Math.max(.7, 1 - T.loadSens * (load / 1200 - 1)) * (1 - soft * .35 - w.rim * .3), camber = Math.tan(Math.asin(clamp(nl2, -.9, .9))) * -.85 / (2.64 * mu) * Math.min(1, avx / 1.5); // a round tyre laid over pushes towards the lean
        let a1 = w.ux / T.relaxX / T.peakSlip, a2 = w.uy / T.relaxY / ang; const most = 1 + 8 * Math.min(1, Math.hypot(avx, w.omega * re, vy) / 2.5), q0 = Math.hypot(a1, a2); if (q0 > most) { const q = most / q0; w.ux *= q; w.uy *= q; a1 *= q; a2 *= q; }
        a2 += camber; const sl = Math.hypot(a1, a2), F = mu * load * grip(sl), q = sl > 1e-6 ? F / sl : 0; Fx = a1 * q; Fy = a2 * q;
        const still = Math.max(0, 1 - avx / 2.5); if (still > 0) { Fx += sx * 180 * still; Fy += sy * 300 * still; const t = Math.hypot(Fx, Fy), m = mu * load; if (t > m) { Fx *= m / t; Fy *= m / t; } }
        w.slip = sl; w.slipSpeed = Math.hypot(sx, vy); w.power = Math.hypot(Fx, Fy) * w.slipSpeed;
      } else { w.ux *= .98; w.uy *= .98; w.slip = w.slipSpeed = w.power = 0; }
      // total force at the contact; the part along the strut goes through the spring, the rest straight into the frame
      const CX = nx * load + hx * Fx + gx * Fy, CY = ny * load + hy * Fx + gy * Fy, CZ = nz * load + hz * Fx + gz * Fy, along = CX * ux + CY * uy + CZ * uz;
      const x = w.y, damp = w.vy > 0 ? s.bump[a] : s.rebound[a]; let f = w.preload + s.spring[a] * x + damp * w.vy; if (x > s.travel[1]) { const b = x - s.travel[1]; f += 30000 * b + 1.2e6 * b * b + (w.vy > 0 ? 900 * w.vy : 0); } f = Math.max(f, x < s.travel[0] + .015 ? 0 : -400);
      w.vy += ((along - f) / s.wheel.mass - G * uy) * h; w.y += w.vy * h; if (w.y < s.travel[0]) { w.y = s.travel[0]; if (w.vy < 0) w.vy = 0; } else if (w.y > .11) { w.y = .11; if (w.vy > 0) w.vy = 0; }
      if (load > s.burstLoad * .97 && w.flat === 0 && !w.leak && this.landed > 1 && Math.abs(w.gx) + Math.abs(w.gz) < .03 && !(this.airTime >= .25 && this.airTime < 4) && av > 9) this.events.push({ type: 'pinch', wheel: i, load });
      w.hit = Math.max(w.hit * .996, load > 3200 ? (load - 3200) / 5000 : 0); w.load += (load - w.load) * .35;
      const fs = f + s.wheel.mass * G * uy; add(ux * fs + CX - ux * along, uy * fs + CY - uy * along, uz * fs + CZ - uz * along, ax, ay, az);
      w.ride = rad; w.px = qx; w.py = qy; w.pz = qz; w.nx = nx; w.ny = ny; w.nz = nz;
      const I = s.wheel.inertia + (i === dA && !L ? .12 : 0); w.omega += ((i === dA ? axle : 0) - Fx * re) / I * h;
      const slipR = (w.omega * re - vx) / Math.max(avx, 1); if (this.brake > .05 && avx > 1.8) w.abs = slipR < -.10 * share ? Math.max(.1, w.abs - h * 16) : Math.min(1, w.abs + h * 5); else w.abs = 1; // a rider who does not lock the front
      let tb = this.brake * Math.min(share * s.brakeTorque * (i ? 1 - s.brakeFront : s.brakeFront), on ? bite(i, i ? .5 : .7) : 1e4) * w.abs + (i ? this.handbrake * share * share * s.handbrakeTorque : 0); if (this.hold) tb += 160; tb += coast * 26 + (this.park > 0 ? 70 : 0); tb += (s.rolling * (L ? .6 + .4 * sf.rolling : sf.rolling) + soft * .05) * load * re + w.drag * 40;
      const stop = tb / I * h; w.omega = Math.abs(w.omega) <= stop ? 0 : w.omega - Math.sign(w.omega) * stop; w.angle = (w.angle + w.omega * h) % (Math.PI * 2);
    }
    this.absActive = false; this.grounded = grounded * 2; this.landed = grounded && this.airTime >= .25 && this.airTime < 4 ? 0 : this.landed + h; this.airTime = grounded ? 0 : this.airTime + h;

    // ---- feet, side stand and body weight: a couple about the length of the bike, never more than a person can give
    let hold = 0; if (on && grounded) { const g = 1 - quick, lean0 = Math.atan(v2 * k / G) * g; hold = clamp(-(2600 * (phi - lean0) + 420 * roll), -760, 760) * g - 26 * roll * quick; }
    else if (on && !grounded) hold = clamp(-(260 * phi + 70 * roll), -160, 160); // body English in the air
    else if (L && this.fallen && Math.abs(phi) > 1.9) hold = phi > 0 ? -70 : 70; // a bicycle does not stay on its saddle and bars
    else if (!this.on && !this.fallen && (this.park > 0 ? Math.abs(phi) < .6 : av < 1.2 && phi > -.05 && phi < .40)) hold = clamp(-(6500 * (phi - .17) + 500 * roll), -900, 900);
    // body weight, knees and bars: catches a slide or a kerb that the steering alone would lose; only a real blow takes the rider off
    if (on && (quick > 0 || this.brace > 0) && grounded) { const c = this.brace > 0 ? 1900 : 620; hold += clamp(-(2400 * err + 260 * roll), -c, c) * (this.brace > 0 ? 1 : quick); } if (this.brace > 0) this.brace -= h;
    // a tail that steps out is caught with the bars and hips before it comes round
    if (on && grounded && av > 1.5) { const side = this.v[0] * R[0] + this.v[1] * R[3] + this.v[2] * R[6], yaw = w[0] * ux + w[1] * uy + w[2] * uz, bend = G * Math.tan(clamp(phi, -.8, .8)) / Math.max(av, 4) * dirv, m = clamp(8000 * Math.atan2(side, av) * dirv - 500 * (yaw - bend), -1200, 1200) * quick; tx += ux * m; ty += uy * m; tz += uz * m; }
    if (hold) { fx += 0; tx -= R[2] * hold; ty -= R[5] * hold; tz -= R[8] * hold; }
    // the rider's weight moves back and forth to keep both wheels down
    if (on) { const pr = w[0] * R[0] + w[1] * R[3] + w[2] * R[6], lift = W[0].load < 60 && W[1].load > 200 ? 1 : W[1].load < 60 && W[0].load > 200 ? -1 : 0, m = grounded && this.landed < .6 ? clamp(-(3200 * (Math.asin(-clamp(R[5], -1, 1)) + Math.atan((W[0].h - W[1].h) / s.wheelbase)) + 700 * pr), -2600, 2600) /* arms and legs take the landing, with gas or without */ : grounded ? lift * 130 - pr * 30 : clamp(-(900 * (Math.asin(-clamp(R[5], -1, 1)) + clamp(Math.atan2(this.v[1] * .6, Math.max(3, Math.hypot(this.v[0], this.v[2]))), -.35, .35)) + 260 * pr), -420, 420); /* off a ramp the nose follows the way of flight, so that it comes down on its wheels */ tx += R[0] * m; ty += R[3] * m; tz += R[6] * m; if (lift === 1 && R[5] > .22) this.throttle = Math.max(0, this.throttle - h * 9); if (lift === -1 && R[5] < -.10) this.brake = Math.max(.25, this.brake - h * 9); }

    // ---- lying down: metal on the road
    for (const k of this.points) {
      const rx = R[0] * k.x + R[1] * k.y + R[2] * k.z, ry = R[3] * k.x + R[4] * k.y + R[5] * k.z, rz = R[6] * k.x + R[7] * k.y + R[8] * k.z, pen = k.h - (p[1] + ry); if (pen <= 0) { k.was = false; continue; }
      const u = this.pointVelocity([rx, ry, rz]); if (!k.was && u[1] < -1.2) this.events.push({ type: 'impact', ground: true, speed: -u[1], dv: -u[1] * .4, impulse: -u[1] * s.mass * .3, point: [k.x, k.y + this.cg[1], k.z + this.cg[2]], dir: this.local([0, 1, 0]), slide: Math.hypot(u[0], u[2]) }); k.was = true;
      const N = clamp(26000 * pen - (u[1] < 0 ? 1500 : 500) * u[1], 0, 9000) * this.touch, t = Math.hypot(u[0], u[2]), m = Math.min(.46 * N, t * 700 * this.touch) / Math.max(t, .01); add(-u[0] * m, N, -u[2] * m, rx, ry, rz); this.scrape = Math.max(this.scrape, Math.min(1, t / 8) * Math.min(1, N / 900));
    }
    if (!this.fallen && Math.abs(phi) > 1.12 || uy < .3) { if (!this.fallen) { this.fallen = true; this.hold = false; this.events.push({ type: 'down', speed: sp }); } }

    // ---- integrate
    const m = s.mass, I = s.inertia, V = this.v;
    this.G[0] += ((R[0] * fx + R[3] * fy + R[6] * fz) / m - this.G[0]) * h * 12; this.G[2] += ((R[2] * fx + R[5] * fy + R[8] * fz) / m - this.G[2]) * h * 12;
    V[0] += fx / m * h; V[1] += fy / m * h; V[2] += fz / m * h; const lw = this.local(w), lt = this.local([tx, ty, tz]);
    lw[0] += (lt[0] - (I[2] - I[1]) * lw[1] * lw[2]) / I[0] * h; lw[1] += (lt[1] - (I[0] - I[2]) * lw[2] * lw[0]) / I[1] * h; lw[2] += (lt[2] - (I[1] - I[0]) * lw[0] * lw[1]) / I[2] * h; for (let i = 0; i < 3; i++) lw[i] = clamp(lw[i], -14, 14);
    this.w = this.dir(lw[0], lw[1], lw[2]); const O = this.w; p[0] += V[0] * h; p[1] += V[1] * h; p[2] += V[2] * h;
    const Q = this.q, [x, y, z, q] = Q, e = h / 2; Q[0] = x + e * (O[0] * q + O[1] * z - O[2] * y); Q[1] = y + e * (O[1] * q + O[2] * x - O[0] * z); Q[2] = z + e * (O[2] * q + O[0] * y - O[1] * x); Q[3] = q - e * (O[0] * x + O[1] * y + O[2] * z);
    const ql = 1 / Math.hypot(...Q); for (let i = 0; i < 4; i++) Q[i] *= ql; this.toMatrix();
  }
}
