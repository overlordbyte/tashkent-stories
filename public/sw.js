// Keeps the files of the city on the player's disk. The page sends the list with a fingerprint for every file (city/files.json);
// a file is taken from the disk only while its fingerprint is the one in the list, so an old file never meets a new game.
const STORE = 'shahar', LIST = '/city/list';
let files = null; const under = new Map();

const key = (name) => `/city/${name}?h=${files[name][0]}`;
async function remember() { // the browser stops this worker whenever it likes, so the list lies in the store as well
  if (!files) { const r = await (await caches.open(STORE)).match(LIST); files = r ? await r.json() : {}; }
  return files;
}
async function take(next) {
  const store = await caches.open(STORE); files = next; await store.put(LIST, new Response(JSON.stringify(next)));
  const good = new Set([LIST, ...Object.keys(files).map(key)]);
  for (const q of await store.keys()) { const u = new URL(q.url); if (!good.has(decodeURI(u.pathname) + u.search)) await store.delete(q); }
}
async function give(name, request) {
  const list = await remember(); if (!list[name]) return fetch(request);
  const k = key(name), store = await caches.open(STORE), have = await store.match(k); if (have) return have;
  if (!under.has(k)) under.set(k, (async () => {
    let r = await fetch(k), b = r.ok && await r.arrayBuffer();
    if (b?.byteLength !== list[name][1]) { r = await fetch(k, { cache: 'reload' }); if (!r.ok) return r; b = await r.arrayBuffer(); } // caught between two versions: the browser may hold the wrong answer for a year
    const out = new Response(b, { headers: { 'Content-Type': r.headers.get('Content-Type') || 'application/octet-stream' } });
    if (b.byteLength === list[name][1]) await store.put(k, out.clone()).catch(() => {}); // a full disk is no reason to stop
    return out;
  })().finally(() => under.delete(k)));
  return (await under.get(k)).clone();
}

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));
self.addEventListener('message', (e) => { if (e.data?.files) e.waitUntil(take(e.data.files).then(() => e.ports[0]?.postMessage('ok'), () => e.ports[0]?.postMessage('no'))); });
self.addEventListener('fetch', (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== 'GET' || u.origin !== location.origin || u.search || !u.pathname.startsWith('/city/') || u.pathname === '/city/files.json' || e.request.headers.has('range')) return;
  e.respondWith(give(decodeURI(u.pathname.slice(6)), e.request).catch(() => fetch(e.request)));
});
