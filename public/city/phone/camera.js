// The camera of the telephone: what it sees fills the screen without a word on it, the wheel brings it nearer, C turns it to the player. A photo is a PNG that the browser downloads.
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), WALK = /^(Key[WASD]|Shift(Left|Right))$/;

export function createCamera({ THREE: T, game, phone, sound, kept }) {
  const { root, city, camera: cam } = game, view = root.querySelector('.tg-view'), ac = new AbortController(), listen = (t, e, f) => t.addEventListener(e, f, { capture: true, passive: false, signal: ac.signal });
  const el = document.createElement('div'), touch = game.touch; el.className = 'ph-eye'; el.hidden = true;
  el.innerHTML = `<i></i><i></i><i></i><i></i><u></u><div><p role="status"></p><b></b>${touch ? '<nav><button data-c="close">Yopish</button><button data-c="out" aria-label="Uzoqlashtirish">−</button><button data-c="shot" class="shot" aria-label="Suratga olish"></button><button data-c="in" aria-label="Yaqinlashtirish">+</button><button data-c="self">Selfi</button></nav>' : '<p>Chap tugma: suratga olish    Gʻildirak: yaqinlashtirish    C: selfi    Oʻng tugma: yopish</p>'}</div>`; root.append(el);
  const note = el.querySelector('p'), size = el.querySelector('b'), flash = el.querySelector('u'), album = [], at = new T.Vector3(), aim = new T.Vector3(), prints = []; let on = false, self = false, zoom = 1, near = 1, yaw = 0, pitch = 0, height = null, fov = 58, take = 0, noteT = 0, drag = null, gone = false;

  const label = () => { size.textContent = `${zoom.toFixed(1).replace('.', ',')}x`; }, tell = (t, s = 3) => { note.textContent = t; noteT = s; };
  const nearer = (by) => { zoom = clamp(zoom * 1.25 ** by, 1, self ? 1.6 : 8); label(); };
  function open(selfie) {
    const h = game.hero; if (h.mode !== 'move') return phone.say('Avval tushing. Qimirlab turgan joydan surat chaplanib chiqadi.'); on = true; self = selfie; zoom = near = 1; pitch = 0; height = null; yaw = selfie ? h.heading : game.look.yaw; fov = cam.fov; drag = null; h.act = null; tell('', 0); label(); root.classList.add('ph-cam'); el.hidden = false; view.focus(); game.grab();
  }
  function shut() { if (!on) return; on = false; el.hidden = true; root.classList.remove('ph-cam'); const h = game.hero; if (h) { h.object.visible = true; h.lookAt = null; game.look.yaw = self ? h.heading : yaw; game.look.pitch = self ? 0.15 : clamp(pitch, -0.6, 1.1); } cam.fov = fov; cam.updateProjectionMatrix(); phone.again(); }
  const turn = () => { self = !self; zoom = 1; pitch = 0; yaw += Math.PI; label(); }, shoot = () => { if (!take) take = 1; };
  const press = { close: shut, out: () => nearer(-1), in: () => nearer(1), shot: shoot, self: turn }; el.addEventListener('click', (e) => press[e.target.closest('[data-c]')?.dataset.c]?.());

  listen(window, 'keydown', (e) => {
    if (!on || game.menu.open || WALK.test(e.code) || e.ctrlKey || e.metaKey || /^F\d/.test(e.code)) return; e.preventDefault(); e.stopImmediatePropagation(); const k = e.code; if (k === 'ArrowUp') nearer(1); else if (k === 'ArrowDown') nearer(-1); if (e.repeat) return;
    if (k === 'Enter' || k === 'NumpadEnter' || k === 'Space') shoot(); else if (k === 'KeyC') turn(); else if (k === 'Escape' || k === 'Backspace' || k === 'KeyT') shut();
  });
  const mine = (e) => on && !game.menu.open && !el.contains(e.target), stop = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };
  const spin = (x, y, k) => { k /= Math.max(1, near) ** 0.85; yaw -= x * k; pitch = clamp(pitch + (self ? -y : y) * k, self ? -0.35 : -1.2, self ? 0.6 : 1.2); };
  listen(window, 'mousemove', (e) => { if (!mine(e)) return; if (document.pointerLockElement === view) { spin(e.movementX, e.movementY, 0.0022); stop(e); } });
  listen(window, 'mousedown', (e) => { if (!mine(e)) return; if (document.pointerLockElement === view) { if (e.button === 0) shoot(); else if (e.button === 2) shut(); } stop(e); view.focus(); });
  listen(window, 'pointerdown', (e) => { if (!mine(e)) return; e.stopImmediatePropagation(); if (document.pointerLockElement !== view) drag = [e.pointerId, e.clientX, e.clientY]; });
  listen(window, 'pointermove', (e) => { if (!mine(e)) return; e.stopImmediatePropagation(); if (drag?.[0] === e.pointerId) { spin(e.clientX - drag[1], e.clientY - drag[2], 0.005); drag = [e.pointerId, e.clientX, e.clientY]; } });
  for (const t of ['pointerup', 'pointercancel']) listen(window, t, () => { drag = null; });
  listen(window, 'wheel', (e) => { if (mine(e)) { stop(e); nearer(e.deltaY < 0 ? 1 : -1); } });

  // The picture is still on the canvas right after the frame was drawn, before the browser shows it: a microtask runs exactly then.
  function print() {
    take = 0; if (gone || !on) return; const c = game.renderer.domElement; sound()?.shutter(); flash.classList.remove('on'); void flash.offsetWidth; flash.classList.add('on');
    const w = 488, small = document.createElement('canvas'); small.width = w; small.height = Math.max(1, Math.round((w * c.height) / c.width)); small.getContext('2d').drawImage(c, 0, 0, small.width, small.height);
    c.toBlob((blob) => {
      if (gone) return; if (!blob) return tell('Surat saqlanmadi.', 4); const n = kept(), name = `Toshkent ${String(n).padStart(4, '0')}`, a = document.createElement('a'), url = URL.createObjectURL(blob); a.href = url; a.download = name + '.png'; a.click(); setTimeout(() => URL.revokeObjectURL(url), 20000);
      prints.unshift({ name, picture: small.toDataURL('image/jpeg', 0.8) }); prints.length = Math.min(8, prints.length); tell(`Saqlandi: ${name}`);
    }, 'image/png');
  }

  phone.add({ id: 'kamera', name: 'Kamera', colour: 0x55606f, lines: [[[5, 12], [11, 12], [13, 8], [21, 8], [23, 12], [29, 12], [29, 26], [5, 26], [5, 12]]], rounds: [[17, 18.5, 4.6]],
    page: (path) => (path.length ? { title: 'Suratlar', note: prints.length ? 'Shu safar olganlaringiz. Oʻzi yuklanmalar papkasida' : 'Hali surat yoʻq. Shahar esa tayyor turibdi, sochini ham tarab olgan.', rows: prints.map((p) => ({ text: p.name, picture: p.picture, off: true })) }
      : { title: 'Kamera', note: 'Suratlar brauzerning yuklanmalar papkasiga tushadi', rows: [{ text: 'Suratga olish', small: touch ? 'Bosib yaqinlashtirasiz' : 'Gʻildirak bilan yaqinlashtirasiz', pick: () => open(false) }, { text: 'Selfi', small: 'Shahar orqada, siz oldinda', pick: () => open(true) }, { text: 'Suratlar', more: true }] }) });

  return {
    get on() { return on; }, get selfie() { return on && self; }, shut,
    step(dt) { // slow steps while looking through it; for a photo of themselves the player stands and turns to the camera
      if (!on) return; const h = game.hero; if (!h?.alive || h.mode !== 'move') return shut(); if (noteT > 0 && (noteT -= dt) <= 0) note.textContent = ''; game.keys.run = game.keys.hand = 0; near += (zoom - near) * (1 - Math.exp(-dt * 10)); game.look.yaw = yaw;
      if (self) { const d = Math.atan2(Math.sin(yaw - h.heading), Math.cos(yaw - h.heading)); h.heading += Math.sign(d) * Math.min(Math.abs(d), dt * 9); }
    },
    camera(dt) {
      if (!on) return false; const h = game.hero, p = h.position; height = height !== null && Math.abs(height - p.y) < 1 ? height + (p.y - height) * (1 - Math.exp(-dt * 9)) : p.y; const s = Math.sin(yaw), c = Math.cos(yaw), y = height + 1.62, up = Math.sin(pitch), out = Math.cos(pitch); // kerbs and steps do not shake the picture
      if (self) { cam.position.set(p.x + s * out * 0.74 - c * 0.2, y + up * 0.74 + 0.03, p.z + c * out * 0.74 + s * 0.2); cam.lookAt(aim.set(p.x - c * 0.02, y - 0.05, p.z + s * 0.02)); h.lookAt = at.copy(cam.position); }
      else { let far = 0.24; while (far > 0 && city.collide(p.x + s * far, p.z + c * far, 0.14, p.y + 0.9)) far -= 0.08; far = Math.max(0, far); cam.position.set(p.x + s * far, y, p.z + c * far); cam.lookAt(aim.set(cam.position.x + s * out, y - up, cam.position.z + c * out)); h.lookAt = null; }
      h.object.visible = self; const f = (Math.atan(Math.tan((self ? 30 : 27) * Math.PI / 180) / near) * 360) / Math.PI; if (Math.abs(cam.fov - f) > 0.005) { cam.fov = f; cam.updateProjectionMatrix(); }
      if (take === 1) { take = 2; queueMicrotask(print); } return true;
    },
    dispose() { gone = true; shut(); ac.abort(); el.remove(); },
  };
}
