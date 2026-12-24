// A semi-trailer: it hangs on the hitch and its axles roll without slipping sideways, so its path follows from geometry.
// The tractor feels its weight: pulling, braking, slopes and the load on the hitch.
import { G, clamp } from './physics.js';

const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));

export class Trailer {
  // hitch: [x, y, z] in car space (origin on the ground between the tractor's axles); length: king pin to the middle of the axles
  constructor(world, { hitch, length, mass = 14000, onHitch = .32, fold = 80, front = 1.1, rear = 2.4, width = 2.5, height = 3.6 }) {
    Object.assign(this, { world, hitch, length, mass, front, rear, width, height }); this.weight = mass * G * onHitch; this.limit = fold * Math.PI / 180;
    this.x = 0; this.z = 0; this.yaw = 0; this.fold = 0; this.pitch = 0; this.y = 0; this.travel = 0; this.speed = 0; this.jam = false; this.arm = [0, 0, 0];
  }

  // The wheels that carry the hitch get springs set for the load
  attach(phys) {
    phys.tow = this; const W = phys.wheels, zf = W[0].z, zr = W[2].z, share = clamp((zf - (this.hitch[2] - phys.cg[2])) / (zf - zr), 0, 1.2);
    for (const w of W) w.preload += this.weight * (w.front ? 1 - share : share) / 2; this.reset(phys);
  }

  pin(phys) { const c = phys.cg, h = this.hitch, a = this.arm = phys.dir(h[0] - c[0], h[1] - c[1], h[2] - c[2]); return [phys.p[0] + a[0], phys.p[1] + a[1], phys.p[2] + a[2]]; }

  reset(phys) { this.yaw = phys.heading; const [x, , z] = this.pin(phys); this.x = x - Math.sin(this.yaw) * this.length; this.z = z - Math.cos(this.yaw) * this.length; this.jam = false; this.y = this.world.heightAt(this.x, this.z, phys.p[1] + 1) || 0; this.follow(phys, 0); }

  follow(phys, dt) {
    const [hx, hy, hz] = this.pin(phys), before = this.fold; this.aim(phys, hx, hz);
    if (dt) this.walls(phys, hx, hz);
    this.jam = phys.speed < -.03 && Math.abs(this.fold) > this.limit - .002 && Math.abs(this.fold) >= Math.abs(before) - 1e-5;
    const sx = Math.sin(this.yaw), sz = Math.cos(this.yaw), r = phys.pointVelocity(this.arm); this.speed = r[0] * sx + r[2] * sz; this.travel += this.speed * dt;
    const y = this.world.heightAt(this.x, this.z, this.y + 1) || 0; this.y += (y - this.y) * (dt ? Math.min(1, dt * 14) : 1); // the bogie's springs take the edge off a kerb
    this.pitch = clamp(Math.atan2(hy - this.hitch[1] - this.y, this.length), -.5, .5);
  }

  aim(phys, hx, hz) {
    this.yaw = Math.atan2(hx - this.x, hz - this.z); const h = phys.heading, f = wrap(this.yaw - h); this.fold = clamp(f, -this.limit, this.limit); this.yaw = h + this.fold;
    this.x = hx - Math.sin(this.yaw) * this.length; this.z = hz - Math.cos(this.yaw) * this.length; return f - this.fold;
  }

  walls(phys, hx, hz) {
    const col = this.world.collide; if (!col) return; const r = this.width / 2 - .03, a = -this.front + r, b = this.length + this.rear - r, n = Math.ceil((b - a) / 2.2) + 1;
    for (let i = 0; i < n; i++) {
      const d = a + (b - a) * i / (n - 1), sx = Math.sin(this.yaw), sz = Math.cos(this.yaw), x = hx - sx * d, z = hz - sz * d, c = col.call(this.world, x, z, r, this.y); if (!c) continue;
      const dx = c.x - x, dz = c.z - z, along = dx * sx + dz * sz, side = dx * sz - dz * sx, l = Math.hypot(c.nx, c.nz) || 1, nx = c.nx / l, nz = c.nz / l;
      let left = 0; if (d > 2) { const k = side * this.length / d; this.x += sz * k; this.z -= sx * k; left = Math.abs(this.aim(phys, hx, hz)); }
      // what the trailer cannot swing out of the way stops the whole rig
      const stuck = Math.abs(nx * sx + nz * sz) > .35 || left > 1e-4 || d <= 2; if (!stuck) { phys.scrape = Math.max(phys.scrape, Math.min(.5, Math.abs(this.speed) / 14)); continue; }
      const whole = left > 1e-4 || d <= 2; phys.p[0] += whole ? dx : sx * along; phys.p[2] += whole ? dz : sz * along; hx += whole ? dx : sx * along; hz += whole ? dz : sz * along; this.aim(phys, hx, hz);
      const v = phys.v, vn = v[0] * nx + v[2] * nz; if (vn >= 0) continue; v[0] -= nx * vn; v[2] -= nz * vn;
      if (vn < -1.2) phys.events.push({ type: 'impact', trailer: true, speed: -vn, dv: 0, impulse: -vn * phys.spec.mass, point: [this.hitch[0], this.hitch[1], this.hitch[2]], dir: phys.local([nx, 0, nz]), slide: 0 });
    }
  }

  // Force at the hitch that makes tractor and trailer speed up together along the trailer; fx, fz: everything else that pushes the tractor
  pull(phys, add, fx, fz) {
    const M = this.mass, m = phys.spec.mass, sx = Math.sin(this.yaw), sz = Math.cos(this.yaw), v = this.speed, grip = phys.wheels[2].surface === 'asphalt' ? 1 : .75;
    const hold = M * G * (.007 + grip * (.60 * phys.brake + .35 * +phys.hold + .25 * phys.handbrake)), own = -clamp(v * M * 12, -hold, hold) - .5 * 1.2 * 2.2 * v * Math.abs(v) - M * G * Math.sin(this.pitch);
    // the last part: the hitch swings round the tractor's centre and the trailer turns as it follows
    const a = this.arm, r = phys.pointVelocity(a), across = r[0] * sz - r[2] * sx, f = fx * sx + fz * sz, h = (m * own - M * f - m * M * (across * across / this.length - phys.w[1] ** 2 * (a[0] * sx + a[2] * sz))) / (m + M);
    // the load on the hitch pulls outwards in a bend like the rest of the tractor (level with its middle, so that it cannot spin it)
    const R = phys.R, out = -this.weight / G * phys.speed * phys.w[1], up = this.hitch[1] - phys.cg[1];
    // a pull across the tractor drags it sideways on its tyres instead of tipping it over
    const s2 = Math.sin(this.fold) ** 2, low = a[1] * (1 - s2) - phys.cg[1] * s2; add(0, -this.weight, 0, a[0], a[1], a[2]); add(sx * h, 0, sz * h, a[0], low, a[2]);
    // folded up against the cab, the whole rig has to be shoved along sideways
    if (this.jam) { const u = phys.v, k = -Math.min(M * G * .45, Math.hypot(u[0], u[2]) * M * 6) / Math.max(Math.hypot(u[0], u[2]), .01); add(u[0] * k, 0, u[2] * k, 0, -phys.cg[1], 0); }
    add(R[0] * out, 0, R[6] * out, R[1] * up, R[4] * up, R[7] * up);
  }
}
