// The two red lamps on the roof of the ambulance: they flash by turns, shine on the road at night. No real lights: those make every material heavier.
//   const lamps = createLamps(T, camera);   lamps.fit(car);   car.lamps(clock, on, night)
const BAR = [0.4659, 2.562, 0.66, 0.5282, 0.115, 0.3]; // x of either lamp, y, z, and the size of one (tools/blender/cars/tezyordam.py)

export function createLamps(T, camera) {
  const map = glow(T), [X, Y, Z, W, H, L] = BAR, shell = new T.BoxGeometry(W * 1.02, H * 1.03, L * 1.03), quad = new T.PlaneGeometry(1, 1), flat = new T.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), wq = new T.Quaternion(), RED = '#ff2a1c';
  const shine = () => new T.MeshBasicMaterial({ map, color: RED, transparent: true, opacity: 0, blending: T.AdditiveBlending, depthWrite: false, toneMapped: false, fog: false });
  function fit(car) {
    if (car.lamps) return car; const g = new T.Group(), road = shine(); road.polygonOffset = true; road.polygonOffsetFactor = road.polygonOffsetUnits = -6;
    const sides = [-1, 1].map((s) => { const lit = new T.MeshBasicMaterial({ color: '#f00', toneMapped: false }), halo = shine(), a = new T.Mesh(shell, lit), b = new T.Mesh(quad, halo); a.position.set(s * X, Y, Z); b.position.copy(a.position); b.renderOrder = 5; g.add(a, b); return { lit, halo, a, b }; });
    const pool = new T.Mesh(flat, road); pool.scale.set(11, 1, 11); pool.position.set(0, 0.05, 0.4); pool.renderOrder = 3; g.add(pool); car.object.add(g);
    // two quick flashes on one side, two on the other
    car.lamps = (t, on, night = 0) => {
      const p = (t * 1.7) % 1, k = on && !car.wrecked, now = [k && p < 0.42 && (p * 10) % 2 < 1.35, k && p >= 0.5 && p < 0.92 && ((p - 0.5) * 10) % 2 < 1.35]; if (now[0] || now[1]) car.object.getWorldQuaternion(wq).invert().multiply(camera.quaternion);
      sides.forEach((q, i) => { q.a.visible = q.b.visible = now[i]; if (!now[i]) return; q.lit.color.setRGB(3.2, 0.2, 0.12); q.b.scale.setScalar(1 + night * 1.6); q.b.quaternion.copy(wq); q.halo.opacity = 0.45 + 0.4 * night; }); pool.visible = night > 0 && (now[0] || now[1]); road.opacity = 0.4 * night; };
    const off = car.dispose; car.dispose = () => { off?.(); for (const q of sides) { q.lit.dispose(); q.halo.dispose(); } road.dispose(); }; car.lamps(0, false); return car;
  }
  return { fit, dispose() { for (const g of [shell, quad, flat, map]) g.dispose(); } };
}
function glow(T) { const c = document.createElement('canvas'); c.width = c.height = 64; const g = c.getContext('2d'), r = g.createRadialGradient(32, 32, 0, 32, 32, 32); r.addColorStop(0, '#fff'); r.addColorStop(0.18, 'rgba(255,255,255,.55)'); r.addColorStop(0.5, 'rgba(255,255,255,.13)'); r.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = r; g.fillRect(0, 0, 64, 64); return new T.CanvasTexture(c); }
