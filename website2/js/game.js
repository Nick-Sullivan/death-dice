// The game as this page sees it, from the server's gameState messages.
//
// Each message is the whole game. ServerGame compares it with the last one and returns what to play, in
// order: `newRound`, a `roll` for each new throw (the table animates it, landing on the server's dice),
// then `state`, and `roundEnd` when a round finishes without a throw. No DOM and no network, so it runs
// under `node --test`.

const ELEVEN = 'Mr Eleven';   // the server shows Mr Eleven's nickname as this

/** A small stable hash, so every phone throws a given roll with the same seed. */
function seedOf(text) {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  return (h >>> 0) % 1e9;
}

const toDie = (d) => ({ id: d.id, value: d.value, death: !!d.is_death_dice });

// The server's poses (server/crates/game-physics/src/codec.rs): little-endian int16s in base64. A pose is
// x, y, z in 1/500ths of a table unit, then the rotation quaternion's x, y, z, w scaled by 32767.
function int16s(text) {
  if (typeof text !== 'string' || !text) return null;
  try {
    const bin = atob(text), out = new Array(bin.length >> 1);
    for (let i = 0; i < out.length; i++) { const v = bin.charCodeAt(2 * i) | (bin.charCodeAt(2 * i + 1) << 8); out[i] = v > 32767 ? v - 65536 : v; }
    return bin.length % 2 ? null : out;
  } catch { return null; }
}
const pose = (v, at) => [v[at] / 500, v[at + 1] / 500, v[at + 2] / 500, v[at + 3] / 32767, v[at + 4] / 32767, v[at + 5] / 32767, v[at + 6] / 32767];
/** A throw's frames: one pose per die in each. Null if it isn't one. */
export function decodeFrames(text, dice) {
  const v = int16s(text);
  if (!v || !dice || v.length % (7 * dice)) return null;
  const frames = [];
  for (let at = 0; at < v.length; at += 7 * dice) frames.push(Array.from({ length: dice }, (_, i) => pose(v, at + 7 * i)));
  return frames;
}
/** Where a player's dice rest: [[pose, slot], ...]. Null if it isn't that. */
export function decodeRest(text) {
  const v = int16s(text);
  if (!v || v.length % 8) return null;
  const out = [];
  for (let at = 0; at < v.length; at += 8) out.push([pose(v, at), Math.max(0, v[at + 7])]);
  return out;
}
/** The server's recorded throw, ready for the table to play; null if this message has none for it. */
function simOf(thrown, pid, count, dice) {
  if (!thrown || thrown.pid !== pid || thrown.count !== count || !Array.isArray(thrown.slots)) return null;
  const frames = decodeFrames(thrown.frames, dice);
  if (!frames || !frames.length || thrown.slots.length !== dice) return null;
  return { frames, slots: thrown.slots, hits: Array.isArray(thrown.hits) ? thrown.hits : [], hz: thrown.hz || 30 };
}
export const total = (rolls) => rolls.flat().reduce((sum, d) => sum + d.value, 0);

/** Whose areas this page draws. With a big screen showing everyone's, a player's phone only needs their own. */
export function shownIds(game, me) {
  const ids = game.players.map((p) => p.id);
  return game.bigScreen && !game.isScreen && ids.includes(me) ? [me] : ids;
}

export class ServerGame {
  /**
   * selfId(): your public player id. selfName(): your own name (to unmask yourself as Mr Eleven when the
   * first state you see already has you masked). look(id): { skins, mat } for a player
   * the server has no look for.
   * label(outcome): how an outcome reads in the round history.
   */
  constructor({ selfId = () => '', selfName = () => '', look = () => ({}), label = (o) => o } = {}) {
    Object.assign(this, { selfId, selfName, look, label });
    this.reset();
  }

  /** A different game (or none): forget everything. */
  reset() {
    this.code = null; this.version = -1; this.game = null;
    this.names = new Map();   // public id -> real nickname, remembered from before the server masked it
    this.stats = {}; this.history = []; this.counted = new Set();
    this.mine = null;
  }

  /** Your next throw: how hard and where you threw it, so your own animation matches the gesture. */
  throwing({ intensity = 0.5, perfect = false, aim = null } = {}) { this.mine = { intensity, perfect, aim }; }

  /** The events for one gameState message's data, in the order they should play. */
  update(data) {
    if (!data || !Array.isArray(data.players)) return [];
    if (data.gameId !== this.code) { this.reset(); this.code = data.gameId; }
    else if (typeof data.version === 'number' && data.version < this.version) return [];   // arrived late: a newer state is showing
    if (typeof data.version === 'number') this.version = data.version;

    const game = this.toGame(data), prev = this.game, out = [];
    const newRound = !!prev && game.roundId > prev.roundId;
    if (newRound) out.push({ t: 'newRound' });

    // New throws since the last state, one roll each. After a new round they're shown landed instead: a
    // new round and its throws only arrive together after a gap (a dropped connection), and there's
    // nothing to animate them from.
    const throws = [];
    if (prev && !newRound) {
      for (const p of game.players) {
        const before = prev.players.find((x) => x.id === p.id)?.rolls.length || 0;
        p.rolls.slice(before).forEach((dice, i) => throws.push({ p, dice, upTo: before + i + 1 }));
      }
    }
    // (a round that was already over when you arrived isn't announced again)
    const ended = !!prev && game.roundFinished && (newRound || !prev.roundFinished);
    const result = ended ? this.result(game, prev) : null;

    throws.forEach(({ p, dice, upTo }, k) => {
      const own = p.id === this.selfId(), thrown = own ? this.mine : null;
      if (own) this.mine = null;
      const count = p.rolls.slice(0, upTo).flat().length, last = k === throws.length - 1;
      out.push({
        t: 'roll', pid: p.id, name: this.shown(game, p), dice, count,
        // the server's throw (the same on every phone); the rest only matter without one (an old server)
        sim: simOf(data.throw, p.id, upTo, dice.length),
        intensity: thrown?.intensity ?? 0.6, perfect: data.throw?.pid === p.id ? !!data.throw.perfect : !!thrown?.perfect, aim: thrown?.aim || null,
        seed: seedOf(`${game.code}:${game.roundId}:${p.id}:${count}`),
        skins: p.skins, outcome: upTo === p.rolls.length ? p.outcome : '',
        round: last && result ? result : { finished: false, ...(last ? this.tie3(game) : {}) },
      });
    });

    out.push({ t: 'state', game, stats: this.stats, history: this.history.slice(-12) });
    if (result && !throws.length) out.push({ t: 'roundEnd', ...result });
    this.game = game;
    return out;
  }

  /** The server's state, in the shape the page draws. */
  toGame(data) {
    let mrEleven = '';
    const players = data.players.map((s) => {
      const id = s.id;
      let name = s.nickname || '';
      if (name === ELEVEN) { mrEleven = id; name = (id === this.selfId() && this.selfName()) || this.names.get(id) || ELEVEN; }
      else this.names.set(id, name);
      const look = this.look(id) || {}, skins = Array.isArray(s.skins) && s.skins.length === 2 ? s.skins : look.skins;
      return {
        id, name, connected: s.connectionStatus !== 'PENDING_TIMEOUT', winCounter: s.winCount || 0,
        finished: !!s.turnFinished, outcome: s.rollResult || '',
        rolls: Array.isArray(s.rolls) ? s.rolls.map((r) => r.map(toDie)) : [],
        rest: decodeRest(s.rest),
        skins: skins || ['ivory', 'ivory'], mat: s.mat || look.mat || 'classic',
        // drink: the result they still have to drink for. subbingOut: they sit out from the next round.
        drink: s.drink || '', subbingOut: !!s.subbingOut,
      };
    });
    // benched: sat out after a shower or a finished drink. returning: said I'm Back Baby, plays next round.
    // kicked: someone else took them off the table. A big screen is listed with them, but isn't anyone.
    const watching = data.spectators || [], screens = watching.filter((s) => s.screen);
    const spectators = watching.filter((s) => !s.screen).map((s) => ({
      id: s.id, name: s.nickname || '', ...(s.benched ? { benched: s.benched } : {}), ...(s.returning ? { returning: true } : {}), ...(s.kicked ? { kicked: true } : {}),
    }));
    return { code: data.gameId, roundId: data.round?.id ?? 0, roundFinished: !!data.round?.complete, mrEleven, players, spectators,
      bigScreen: screens.length > 0, isScreen: screens.some((s) => s.id === this.selfId()) };
  }

  shown(game, p) { return game.mrEleven === p.id ? ELEVEN : p.name; }

  /** Three players tied, the only three still rolling: all three roll again. */
  tie3(game) {
    const tie = game.players.filter((x) => x.outcome === 'THREE_WAY_TIE' && !x.finished);
    return tie.length === 3 && game.players.filter((x) => !x.finished).length === 3 ? { tie3: tie.map((x) => this.shown(game, x)) } : {};
  }

  /** The round just ended: who won, any new Mr Eleven, and the scores for this game so far. */
  result(game, prev) {
    const winners = game.players.filter((x) => x.outcome === 'WINNER');
    const out = { finished: true, winners: winners.map((x) => this.shown(game, x)) };
    if (game.mrEleven && game.mrEleven !== (prev?.mrEleven || '')) out.newEleven = game.players.find((x) => x.id === game.mrEleven)?.name;
    this.record(game, winners);
    return out;
  }

  record(game, winners) {
    const key = `${game.code}:${game.roundId}`;
    if (this.counted.has(key)) return;
    this.counted.add(key);
    if (game.players.length >= 2) {
      for (const x of game.players) {
        const s = (this.stats[x.id] ||= { name: x.name, rounds: 0, wins: 0, best: 0, drinks: 0, finish: 0, wet: 0 });
        s.name = x.name; s.rounds++;
        if (x.outcome === 'WINNER') s.wins++; else s.drinks++;
        s.best = Math.max(s.best, x.winCounter);
        if (x.outcome === 'FINISH_DRINK') s.finish++;
        if (x.outcome === 'SHOWER' || x.outcome === 'POOL') s.wet++;
      }
    }
    const notes = game.players.filter((x) => x.outcome && !['WINNER', 'SIP_DRINK', 'TIE'].includes(x.outcome)).map((x) => `${x.name}: ${this.label(x.outcome)}`);
    this.history.push({ round: game.roundId, winners: winners.map((x) => x.name), notes });
    this.history = this.history.slice(-30);
  }
}
