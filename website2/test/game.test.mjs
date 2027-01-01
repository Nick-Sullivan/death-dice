// node --test (or: mise run website2:test)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ServerGame, decodeFrames, decodeRest, shownIds } from '../js/game.js';

const d6 = (value) => ({ id: 'D6', value, is_death_dice: false });

/** A gameState message's data, as the server sends it. */
function stateOf({ version = 1, round = 1, complete = false, gameId = 'ABCD', players, spectators = [] }) {
  return {
    gameId, version, spectators, round: { id: round, complete },
    players: players.map(({ id, nickname = id, rolls = [], finished = false, outcome = '', wins = 0, status = 'CONNECTED' }) => ({
      id, nickname, turnFinished: finished, winCount: wins, rollResult: outcome, connectionStatus: status, rolls,
    })),
  };
}

const kinds = (events) => events.map((e) => e.t);
const game = (opts = {}) => new ServerGame({ selfId: () => 'me', selfName: () => 'Me', ...opts });

test('the first state is just shown: no throws are replayed', () => {
  const events = game().update(stateOf({ players: [{ id: 'me' }, { id: 'bob', rolls: [[d6(3), d6(4)]], finished: true }] }));
  assert.deepEqual(kinds(events), ['state']);
  const bob = events[0].game.players.find((p) => p.id === 'bob');
  assert.deepEqual(bob.rolls, [[{ id: 'D6', value: 3, death: false }, { id: 'D6', value: 4, death: false }]]);
  assert.equal(events[0].game.code, 'ABCD');
});

test("a new throw plays once, before the state, landing on the server's dice", () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'me' }, { id: 'bob' }] }));
  const after = stateOf({ version: 2, players: [{ id: 'me' }, { id: 'bob', rolls: [[d6(2), d6(2)]] }] });
  const events = g.update(after);
  assert.deepEqual(kinds(events), ['roll', 'state']);
  assert.equal(events[0].pid, 'bob');
  assert.deepEqual(events[0].dice.map((d) => d.value), [2, 2]);
  assert.equal(events[0].count, 2);
  assert.equal(events[0].round.finished, false);
  assert.deepEqual(kinds(g.update(after)), ['state'], 'the same state again replays nothing');
});

test('every phone throws a given roll with the same seed', () => {
  const states = [stateOf({ version: 1, players: [{ id: 'bob' }] }), stateOf({ version: 2, players: [{ id: 'bob', rolls: [[d6(5), d6(1)]] }] })];
  const seeds = [game(), game()].map((g) => { g.update(states[0]); return g.update(states[1])[0].seed; });
  assert.equal(seeds[0], seeds[1]);
});

test('two throws in one state play one after the other, the outcome on the last', () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'bob' }] }));
  const events = g.update(stateOf({ version: 3, players: [{ id: 'bob', rolls: [[d6(3), d6(3)], [d6(3)]], outcome: 'SHOWER', finished: true }] }));
  assert.deepEqual(kinds(events), ['roll', 'roll', 'state']);
  assert.deepEqual(events.slice(0, 2).map((e) => [e.count, e.outcome]), [[2, ''], [3, 'SHOWER']]);
});

test('your own throw keeps how hard and where you threw it', () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'me' }] }));
  const aim = { fx: 0.5, fz: 0.9, dx: 0, dz: -1 };
  g.throwing({ intensity: 1, perfect: true, aim });
  const [roll] = g.update(stateOf({ version: 2, players: [{ id: 'me', rolls: [[d6(6), d6(1)]] }] }));
  assert.deepEqual([roll.intensity, roll.perfect, roll.aim], [1, true, aim]);
});

test('death dice arrive as death dice', () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'bob', wins: 3 }] }));
  const [roll] = g.update(stateOf({ version: 2, players: [{ id: 'bob', wins: 3, rolls: [[d6(1), d6(2), { id: 'D4', value: 4, is_death_dice: true }]] }] }));
  assert.deepEqual(roll.dice.at(-1), { id: 'D4', value: 4, death: true });
});

test('a state older than one already shown is ignored', () => {
  const g = game();
  g.update(stateOf({ version: 5, players: [{ id: 'bob', rolls: [[d6(1), d6(2)]] }] }));
  assert.deepEqual(g.update(stateOf({ version: 4, players: [{ id: 'bob' }] })), []);
});

test('a new game (codes get reused) starts counting versions again', () => {
  const g = game();
  g.update(stateOf({ version: 9, players: [{ id: 'bob' }] }));
  assert.deepEqual(kinds(g.update(stateOf({ gameId: 'WXYZ', version: 1, players: [{ id: 'bob' }] }))), ['state']);
});

test('a new round fires once, before its state', () => {
  const g = game();
  g.update(stateOf({ version: 1, round: 1, complete: true, players: [{ id: 'bob', rolls: [[d6(1), d6(2)]], finished: true, outcome: 'WINNER' }] }));
  const next = stateOf({ version: 2, round: 2, players: [{ id: 'bob' }] });
  assert.deepEqual(kinds(g.update(next)), ['newRound', 'state']);
  assert.deepEqual(kinds(g.update(next)), ['state']);
});

test('after a gap (a new round and its throws in one state) the throws are shown landed, not replayed', () => {
  const g = game();
  g.update(stateOf({ version: 1, round: 1, complete: true, players: [{ id: 'bob', rolls: [[d6(4), d6(4)], [d6(2)]], finished: true, outcome: 'WINNER' }] }));
  const events = g.update(stateOf({ version: 4, round: 2, players: [{ id: 'bob', rolls: [[d6(2), d6(4)]], finished: true }] }));
  assert.deepEqual(kinds(events), ['newRound', 'state']);
  assert.deepEqual(events[1].game.players[0].rolls.flat().map((d) => d.value), [2, 4]);
});

test('the throw that ends the round carries the result', () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'me', rolls: [[d6(5), d6(4)]], finished: true }, { id: 'bob' }] }));
  const events = g.update(stateOf({
    version: 2, complete: true,
    players: [{ id: 'me', rolls: [[d6(5), d6(4)]], finished: true, outcome: 'WINNER', wins: 1 }, { id: 'bob', rolls: [[d6(1), d6(2)]], finished: true, outcome: 'SIP_DRINK' }],
  }));
  assert.deepEqual(kinds(events), ['roll', 'state'], 'no separate roundEnd');
  assert.deepEqual(events[0].round, { finished: true, winners: ['me'] });
  assert.equal(events[1].stats.me.wins, 1);
  assert.equal(events[1].stats.bob.drinks, 1);
  assert.equal(events[1].history.length, 1);
});

test('a round that ends without a throw (someone left) gets a roundEnd, once', () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'me', rolls: [[d6(5), d6(4)]], finished: true }, { id: 'bob' }] }));
  const over = stateOf({ version: 2, complete: true, players: [{ id: 'me', rolls: [[d6(5), d6(4)]], finished: true, outcome: 'WINNER' }] });
  const events = g.update(over);
  assert.deepEqual(kinds(events), ['state', 'roundEnd']);
  assert.deepEqual(events[1].winners, ['me']);
  assert.deepEqual(kinds(g.update({ ...over, version: 3 })), ['state']);
});

test('a round that was already over when you arrived is not announced', () => {
  const events = game().update(stateOf({ complete: true, players: [{ id: 'bob', rolls: [[d6(1), d6(2)]], finished: true, outcome: 'WINNER' }] }));
  assert.deepEqual(kinds(events), ['state']);
});

test('Mr Eleven keeps their real name, and the new title is announced with it', () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'me' }, { id: 'bob', nickname: 'Bob', rolls: [[d6(5), d6(5)]] }] }));
  const events = g.update(stateOf({
    version: 2, complete: true,
    players: [{ id: 'me', rolls: [[d6(1), d6(2)]], finished: true, outcome: 'SIP_DRINK' }, { id: 'bob', nickname: 'Mr Eleven', rolls: [[d6(5), d6(5)], [d6(1)]], finished: true, outcome: 'WINNER' }],
  }));
  const roll = events.filter((e) => e.t === 'roll').at(-1), { game: state } = events.at(-1);
  assert.equal(state.mrEleven, 'bob');
  assert.equal(state.players.find((p) => p.id === 'bob').name, 'Bob');
  assert.equal(roll.round.newEleven, 'Bob');
  assert.deepEqual(roll.round.winners, ['Mr Eleven']);
});

test('if you were already Mr Eleven when you arrived, you still see your own name', () => {
  const [only] = game().update(stateOf({ players: [{ id: 'me', nickname: 'Mr Eleven' }, { id: 'bob' }] }));
  assert.equal(only.game.players.find((p) => p.id === 'me').name, 'Me');
});

test('three players tied as the last three standing roll again', () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'a' }, { id: 'b', rolls: [[d6(3), d6(4)]] }, { id: 'c', rolls: [[d6(2), d6(5)]] }] }));
  const tie = { finished: false, outcome: 'THREE_WAY_TIE' };
  const [roll] = g.update(stateOf({ version: 2, players: [{ id: 'a', rolls: [[d6(1), d6(6)]], ...tie }, { id: 'b', rolls: [[d6(3), d6(4)]], ...tie }, { id: 'c', rolls: [[d6(2), d6(5)]], ...tie }] }));
  assert.deepEqual(roll.round.tie3, ['a', 'b', 'c']);
});

test('spectators and players waiting to reconnect', () => {
  const [only] = game().update(stateOf({ players: [{ id: 'bob', status: 'PENDING_TIMEOUT' }], spectators: [{ id: 'sue', nickname: 'Sue' }] }));
  assert.equal(only.game.players[0].connected, false);
  assert.deepEqual(only.game.spectators, [{ id: 'sue', name: 'Sue' }]);
  const [benched] = game().update(stateOf({ players: [{ id: 'bob' }], spectators: [{ id: 'sue', nickname: 'Sue', benched: 'SHOWER', returning: true }] }));
  assert.deepEqual(benched.game.spectators, [{ id: 'sue', name: 'Sue', benched: 'SHOWER', returning: true }], 'benched and coming back');
});

test('your own look comes from this device', () => {
  const g = game({ look: (id) => (id === 'me' ? { skins: ['gold', 'ruby'], mat: 'felt' } : {}) });
  const [only] = g.update(stateOf({ players: [{ id: 'me' }, { id: 'bob' }] }));
  const [mine, bob] = only.game.players;
  assert.deepEqual([mine.skins, mine.mat], [['gold', 'ruby'], 'felt']);
  assert.deepEqual([bob.skins, bob.mat], [['ivory', 'ivory'], 'classic']);
});

// The server's encoding (server/crates/game-physics/src/codec.rs): int16 LE, positions ×500, rotations ×32767
const encode = (poses, slots) => {
  const v = [];
  poses.forEach((p, i) => { v.push(...p.slice(0, 3).map((x) => Math.round(x * 500)), ...p.slice(3).map((x) => Math.round(x * 32767))); if (slots) v.push(slots[i]); });
  const b = Buffer.alloc(v.length * 2); v.forEach((x, i) => b.writeInt16LE(x, 2 * i));
  return b.toString('base64');
};
const near = (a, b) => a.every((x, i) => Math.abs(x - b[i]) < 2e-3);

test('frames and resting poses decode from the server\'s encoding', () => {
  const a = [1.5, 0.8, -2.25, 0, 0.7071, 0, 0.7071], b = [-3, 12.5, 4, 0.5, -0.5, 0.5, -0.5];
  const frames = decodeFrames(encode([a, b, b, a]), 2);
  assert.equal(frames.length, 2);
  assert.ok(near(frames[0][0], a) && near(frames[0][1], b) && near(frames[1][0], b) && near(frames[1][1], a));
  const rest = decodeRest(encode([a, b], [3, 0]));
  assert.deepEqual(rest.map((r) => r[1]), [3, 0]);
  assert.ok(near(rest[0][0], a) && near(rest[1][0], b));
  assert.equal(decodeFrames(encode([a]), 2), null, 'not a whole frame');
  assert.equal(decodeRest('not base64!'), null);
  assert.equal(decodeRest(undefined), null);
});

test("a roll carries the server's throw for the table to play, and the state where the dice rest", () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'me' }, { id: 'bob' }] }));
  const end = [[1, 0.6, 2, 0, 0, 0, 1], [-1, 0.6, 2.5, 0, 0, 0, 1]], start = [[0, 3, 4, 0, 0, 0, 1], [1, 3, 4, 0, 0, 0, 1]];
  const msg = stateOf({ version: 2, players: [{ id: 'me' }, { id: 'bob', rolls: [[d6(4), d6(2)]] }] });
  msg.players[1].rest = encode(end, [2, 5]);
  msg.throw = { pid: 'bob', count: 1, hz: 30, frames: encode([...start, ...end]), slots: [2, 5], hits: [[1, 0.4]], perfect: true };
  const [roll, state] = g.update(msg);
  assert.equal(roll.sim.hz, 30);
  assert.deepEqual(roll.sim.slots, [2, 5]);
  assert.deepEqual(roll.sim.hits, [[1, 0.4]]);
  assert.equal(roll.sim.frames.length, 2);
  assert.ok(near(roll.sim.frames[1][1], end[1]));
  assert.equal(roll.perfect, true, "everyone sees the thrower's perfect throw");
  const bob = state.game.players.find((p) => p.id === 'bob');
  assert.deepEqual(bob.rest.map((r) => r[1]), [2, 5]);
});

test("a throw that isn't this roll's is ignored (the table simulates one itself)", () => {
  const g = game();
  g.update(stateOf({ version: 1, players: [{ id: 'bob' }] }));
  const msg = stateOf({ version: 2, players: [{ id: 'bob', rolls: [[d6(4), d6(2)]] }] });
  msg.throw = { pid: 'bob', count: 3, hz: 30, frames: encode([[0, 1, 0, 0, 0, 0, 1], [0, 1, 0, 0, 0, 0, 1]]), slots: [0, 0] };
  const [roll] = g.update(msg);
  assert.equal(roll.sim, null);
});

test("everyone's dice and mat come from the server, with fallbacks for a player it has no look for", () => {
  const g = game({ look: (id) => (id === 'me' ? { skins: ['ion', 'ion'], mat: 'snow' } : {}) });
  const data = stateOf({ players: [{ id: 'me' }, { id: 'bob' }, { id: 'old' }] });
  Object.assign(data.players[1], { skins: ['chrome', 'stout'], mat: 'tide' });
  const looks = (d) => Object.fromEntries(g.update(d).at(-1).game.players.map((p) => [p.id, [...p.skins, p.mat]]));
  assert.deepEqual(looks(data), {
    me: ['ion', 'ion', 'snow'], bob: ['chrome', 'stout', 'tide'], old: ['ivory', 'ivory', 'classic'],
  });
  Object.assign(data.players[0], { skins: ['agent', 'agent'], mat: 'gold' });
  assert.deepEqual(looks({ ...data, version: 2 }).me, ['agent', 'agent', 'gold']);
});

test('kicked, subbing out, and a drink still to finish', () => {
  const data = stateOf({ players: [{ id: 'me' }, { id: 'bob' }], spectators: [{ id: 'cat', nickname: 'Cat', kicked: true }] });
  Object.assign(data.players[0], { drink: 'DUAL_WIELD', subbingOut: true });
  const { game: g } = game().update(data).at(-1);
  assert.deepEqual(g.players.map((p) => [p.drink, p.subbingOut]), [['DUAL_WIELD', true], ['', false]]);
  assert.deepEqual(g.spectators, [{ id: 'cat', name: 'Cat', kicked: true }]);
});

test('changing your name while you are Mr Eleven shows on your own page', () => {
  let name = 'Old';
  const g = game({ selfName: () => name });
  g.update(stateOf({ version: 1, players: [{ id: 'me', nickname: 'Old' }] }));
  name = 'New';
  const { game: now } = g.update(stateOf({ version: 2, players: [{ id: 'me', nickname: 'Mr Eleven' }] })).at(-1);
  assert.equal(now.players[0].name, 'New');
});

test('a big screen is not someone watching, and a player then only draws their own area', () => {
  const tv = { id: 'tv', nickname: 'Big screen', screen: true }, ann = { id: 'ann', nickname: 'Ann' };
  const seen = (selfId, spectators) => {
    const g = new ServerGame({ selfId: () => selfId }).update(stateOf({ players: [{ id: 'joe' }, { id: 'bob' }], spectators })).at(-1).game;
    return [g.bigScreen, g.isScreen, g.spectators.map((s) => s.name), shownIds(g, selfId)];
  };
  assert.deepEqual(seen('joe', [ann]), [false, false, ['Ann'], ['joe', 'bob']]);
  assert.deepEqual(seen('joe', [ann, tv]), [true, false, ['Ann'], ['joe']]);
  assert.deepEqual(seen('ann', [ann, tv]), [true, false, ['Ann'], ['joe', 'bob']], 'watching on a phone: everyone');
  assert.deepEqual(seen('tv', [ann, tv]), [true, true, ['Ann'], ['joe', 'bob']]);
});
