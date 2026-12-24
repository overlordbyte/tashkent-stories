// Between the rules (rounds.js, last.js) and the room (games/): the host judges, everybody hears what was accepted.
// A player sends { a: action } to the host. The host changes the state, publishes it and echoes { ok: action, who } to all.
// In the state players are numbers 0..15 (their place in the first list), because real ids are long and the room keeps 4 KB.
export function createReferee({ match, rules, make, shop = {}, onEvent, whereIs = () => null }) {
  const ids = match.players.map((p) => p.id), names = match.players.map((p) => p.name); let own = null, begun = false, acting = 0;
  const index = (id) => ids.indexOf(id), clone = (o) => JSON.parse(JSON.stringify(o)), me = {
    ids, names, index, mine: index(match.me),
    /** the state; the host's own copy is ahead of the published one by nothing but this frame */
    get s() { return (match.host && own) || match.data?.s || null; }, get self() { return me.s?.p[me.mine] || null; }, now: () => match.now(),
    begin() { begun = true; if (match.host) { own = make(ids.map((id, i) => ({ id: i, team: match.players.find((p) => p.id === id)?.team ?? i }))); publish(); } },
    say(a) { if (match.host) judge(me.mine, a); else match.send({ a }, match.hostId); },
    tell(d) { match.send({ note: d }); },
    message(from, d) { const who = index(from); if (who < 0) return; if (d.a) { if (match.host) judge(who, d.a); } else if (d.ok && from === match.hostId) onEvent(d.ok, d.who); else if (d.note) onEvent({ ...d.note, k: 'note:' + d.note.k }, who); },
    step() { if (!match.host || !begun) return; if (!own) { if (match.data?.s) own = clone(match.data.s); else return me.begin(); } const now = match.now(); if (now - acting < 100) return; acting = now; if (rules.tick(own, now)) publish(); if (own.phase === 'end' && !own.told) { own.told = true; finish(); } },
    left(id) { if (match.host) { const i = index(id); own ||= match.data?.s ? clone(match.data.s) : null; if (own && i >= 0) { rules.left(own, String(i), whereIs(id)); publish(); } } },
    host() { own = match.host && match.data?.s ? clone(match.data.s) : null; } }; // somebody else judges from now on
  function publish() { match.set({ s: own }); }
  function judge(who, a) { if (!own) return; const d = clone(a); if (!rules.act(own, who, d, match.now(), shop)) { if (who !== me.mine) match.send({ ok: { k: 'no', of: d.k, id: d.id, n: d.n }, who }, ids[who]); else onEvent({ k: 'no', of: d.k, id: d.id, n: d.n }, who); return; } publish(); match.send({ ok: d, who }); onEvent(d, who); }
  function finish() {
    const r = rules.result(own, names), last = own.mode === 'oxirgi', cols = Object.keys(r.rows[0]?.cells || {}).filter((k) => k !== 'Oʻrin'), solo = last && new Set(r.rows.map((q) => q.team)).size === r.rows.length;
    match.end({ title: r.title, winner: r.winner, teams: last ? null : r.teams, columns: cols, rewards: Object.fromEntries(Object.entries(r.rewards).map(([i, v]) => [ids[i], v])),
      ranking: r.rows.map((q, i) => ({ id: ids[q.i], name: names[q.i], place: last ? q.score : i + 1, score: q.score, text: last ? (solo ? '' : `${q.team + 1}-guruh`) : r.teams[q.team].name, cells: cols.map((k) => String(q.cells[k])) })) });
  }
  return me;
}
