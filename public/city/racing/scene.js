// What stands on the street during a race: the start and finish arch, the next two checkpoints, light arrows on the
// outside of corners, and the flames of the nitro. Nothing here can be hit. At most seven draw calls.
const wrap = (a) => Math.atan2(Math.sin(a), Math.cos(a));

export function createScene({ THREE: T, game, track }) {
  const { scene, city } = game, root = new T.Group(), junk = [], keep = (o) => { junk.push(o); return o; }; root.name = 'racing'; scene.add(root);
  const canvas = (w, h, draw) => { const c = document.createElement('canvas'); c.width = w; c.height = h; draw(c.getContext('2d'), w, h); const t = keep(new T.CanvasTexture(c)); t.colorSpace = T.SRGBColorSpace; t.anisotropy = 4; return t; };
  const light = (o) => keep(new T.MeshBasicMaterial({ transparent: true, depthWrite: false, side: T.DoubleSide, fog: false, toneMapped: false, ...o }));
  const ground = (p) => city.heightAt(p.x, p.z, (game.car?.position.y ?? 0) + 4) || 0, near = (p, r) => { const q = game.player.position; return Math.hypot(p.x - q.x, p.z - q.z) < r; };

  // ---------- arch over the line
  const banner = (word) => canvas(1024, 160, (g, w, h) => {
    g.fillStyle = '#0b0e15'; g.fillRect(0, 0, w, h); const q = 20; for (let x = 0; x < w; x += q) for (let y = 0; y < 2; y++) { g.fillStyle = (x / q + y) % 2 ? '#fff' : '#11141b'; g.fillRect(x, y * q, q, q); g.fillRect(x, h - q * 2 + y * q, q, q); }
    g.fillStyle = '#ffc65c'; g.font = '700 74px "Unbounded", sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(word, w / 2, h / 2 + 4); });
  function arch(s, word) {
    const p = track.at(s), g = new T.Group(), half = p.width / 2 + 1.6, H = 6.4, frame = keep(new T.MeshStandardMaterial({ color: '#20242e', roughness: 0.55, metalness: 0.6 })), post = keep(new T.BoxGeometry(0.55, H + 1.3, 0.55)), sign = keep(new T.MeshBasicMaterial({ map: banner(word), toneMapped: false }));
    for (const i of [-1, 1]) { const m = new T.Mesh(post, frame); m.position.set(i * half, (H + 1.3) / 2, 0); m.castShadow = true; g.add(m); }
    const b = new T.Mesh(keep(new T.BoxGeometry(half * 2, 1.7, 0.3)), [frame, frame, frame, frame, sign, sign]); b.position.y = H + 0.45; g.add(b); g.position.set(p.x, 0, p.z); g.rotation.y = p.heading; root.add(g); return { g, p, set: false };
  }
  const arches = track.loop ? [arch(0, 'START  MARRA')] : [arch(0, 'START'), arch(track.total, 'MARRA')];
  const lineTex = canvas(256, 32, (g) => { for (let x = 0; x < 16; x++) for (let y = 0; y < 2; y++) { g.fillStyle = (x + y) % 2 ? '#f4f4f4' : '#15171c'; g.fillRect(x * 16, y * 16, 16, 16); } });
  for (const a of arches) { const m = new T.Mesh(keep(new T.PlaneGeometry(a.p.width, 1.3).rotateX(-Math.PI / 2)), keep(new T.MeshStandardMaterial({ map: lineTex, roughness: 0.9, polygonOffset: true, polygonOffsetFactor: -6, polygonOffsetUnits: -6 }))); m.position.y = 0.03; m.receiveShadow = true; m.renderOrder = 11; a.g.add(m); }

  // ---------- checkpoints: two pillars of light and, between them, an arrow that shows where to go next
  const fade = canvas(4, 64, (g) => { const l = g.createLinearGradient(0, 0, 0, 64); l.addColorStop(0, 'rgba(255,255,255,0)'); l.addColorStop(1, 'rgba(255,255,255,1)'); g.fillStyle = l; g.fillRect(0, 0, 4, 64); }), tube = keep(new T.CylinderGeometry(0.42, 0.42, 7, 14, 1, true).translate(0, 3.5, 0));
  const shape = new T.Shape(); shape.moveTo(0, 0.9); shape.lineTo(1.1, -0.25); shape.lineTo(1.1, -0.95); shape.lineTo(0, 0.2); shape.lineTo(-1.1, -0.95); shape.lineTo(-1.1, -0.25); shape.closePath(); const arrow = keep(new T.ShapeGeometry(shape));
  const gates = [0, 1].map((i) => { const g = new T.Group(), m = light({ map: fade, color: '#ffc65c' }), a = light({ color: '#ffc65c' }), posts = [-1, 1].map((k) => { const o = new T.Mesh(tube, m); o.userData.k = k; g.add(o); return o; }), signs = [0, 1].map((k) => { const o = new T.Mesh(arrow, a); o.position.y = 4.7 + k * 0.95; g.add(o); return o; }); g.visible = false; root.add(g); return { g, m, a, posts, signs, i, k: -1, p: null }; });
  let first = -1;
  function aim(k) { // k: the checkpoint that comes next
    first = k; for (const q of gates) { q.k = k + q.i; const on = q.k < track.all; q.p = on ? track.at(track.gate(q.k)) : null; if (!on) continue; const last = q.k === track.all - 1; q.g.position.set(q.p.x, 0, q.p.z); q.g.rotation.y = q.p.heading; q.set = false; for (const o of q.posts) o.position.x = o.userData.k * (q.p.width / 2 + 0.9);
      const turn = last ? 0 : wrap(Math.atan2(track.at(track.gate(q.k) + 130).x - q.p.x, track.at(track.gate(q.k) + 130).z - q.p.z) - q.p.heading); for (const o of q.signs) { o.rotation.z = -turn; o.visible = !last; } const c = last ? '#ffffff' : '#ffc65c'; q.m.color.set(c); q.a.color.set(c); }
  }

  // ---------- light arrows on the outside of every corner
  const spots = track.corners.flatMap((c) => Array.from({ length: 5 }, (_, i) => { const s = c.s - 10 + i * 7, out = (track.at(s).width / 2 + 2.2) * Math.sign(c.angle), p = track.at(s, out); return { x: p.x, z: p.z, h: p.heading, left: c.angle > 0 }; })); // side is to the right, the outside of a left bend
  const chevTex = canvas(128, 128, (g) => { g.fillStyle = 'rgba(12,14,20,.78)'; g.fillRect(0, 0, 128, 128); g.strokeStyle = '#ffc65c'; g.lineWidth = 22; g.lineJoin = 'miter'; g.beginPath(); g.moveTo(84, 18); g.lineTo(40, 64); g.lineTo(84, 110); g.stroke(); });
  const boards = spots.length ? new T.InstancedMesh(keep(new T.PlaneGeometry(1.7, 1.7)), light({ map: chevTex, fog: true, opacity: 0.95, side: T.DoubleSide }), spots.length) : null, M = new T.Matrix4(), Q = new T.Quaternion(), UP = new T.Vector3(0, 1, 0), V = new T.Vector3(), S = new T.Vector3();
  if (boards) { boards.frustumCulled = false; root.add(boards); }
  const put = (i, y) => { const b = spots[i]; Q.setFromAxisAngle(UP, b.h + Math.PI); M.compose(V.set(b.x, y + 1.7, b.z), Q, S.set(b.left ? 1 : -1, 1, 1)); boards.setMatrixAt(i, M); boards.instanceMatrix.needsUpdate = true; };
  spots.forEach((b, i) => put(i, -50)); let turn = 0;

  // ---------- nitro
  const flameTex = canvas(64, 128, (g) => { const l = g.createRadialGradient(32, 100, 2, 32, 80, 60); l.addColorStop(0, 'rgba(255,255,255,1)'); l.addColorStop(0.25, 'rgba(120,200,255,.95)'); l.addColorStop(0.6, 'rgba(40,90,255,.45)'); l.addColorStop(1, 'rgba(20,40,255,0)'); g.fillStyle = l; g.fillRect(0, 0, 64, 128); });
  const flame = new T.Group(), fm = light({ map: flameTex, blending: T.AdditiveBlending }), fg = keep(new T.PlaneGeometry(0.34, 1.1).rotateX(-Math.PI / 2).translate(0, 0, -0.5)); for (const x of [-0.42, 0.42]) for (const r of [0, Math.PI / 2]) { const m = new T.Mesh(fg, fm); m.position.x = x; m.rotation.z = r; flame.add(m); } flame.visible = false; root.add(flame);

  return {
    aim,
    step(t, { boost = 0 } = {}) {
      for (const a of arches) { if (!a.set && city.loaded(a.p.x, a.p.z) && near(a.p, 700)) { a.g.position.y = ground(a.p); a.set = true; } a.g.visible = a.set && near(a.p, 700); }
      for (const q of gates) { const on = first >= 0 && q.p && near(q.p, 900); q.g.visible = !!on; if (!on) continue; if (!q.set && city.loaded(q.p.x, q.p.z)) { q.g.position.y = ground(q.p); q.set = near(q.p, 120); } const b = q.i ? 0.32 : 0.72; q.m.opacity = b + 0.12 * Math.sin(t * 4); q.a.opacity = b; q.signs.forEach((o, i) => { o.position.y = 4.7 + i * 0.95 + Math.sin(t * 4 - i) * 0.08; }); }
      if (spots.length) for (let n = 0; n < 3; n++) { turn = (turn + 1) % spots.length; const b = spots[turn]; if (!b.set && near(b, 260) && city.loaded(b.x, b.z)) { put(turn, ground(b)); b.set = true; } }
      const c = game.car; flame.visible = boost > 0.02 && !!c?.object; if (flame.visible) { flame.position.copy(c.object.localToWorld(V.set(0, 0.32, (c.centre || 0) - c.size.length / 2))); flame.quaternion.copy(c.object.quaternion); flame.scale.set(1, 1, boost * (0.85 + Math.random() * 0.4)); }
    },
    dispose() { scene.remove(root); boards?.dispose(); for (const o of junk) o.dispose(); },
  };
}
