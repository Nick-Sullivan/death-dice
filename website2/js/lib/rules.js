// Death Dice rules engine, ported line-for-line from the game's Python server
// (lambda/game/layer/python/domain_services/command_handlers/game_engine).
const Rules = (() => {
  const range = (a, b, step = 1) => { const r = []; for (let i = a; i <= b; i += step) r.push(i); return r; };
  const FACES = {
    D4: range(1, 4), D6: range(1, 6), D8: range(1, 8), D10: range(0, 9),
    D12: range(1, 12), D20: range(1, 20), D10Percentile: range(0, 90, 10),
  };
  const N = { NONE: '', DUAL_WIELD: 'DUAL_WIELD', HEAD_ON_TABLE: 'HEAD_ON_TABLE', FINISH_DRINK: 'FINISH_DRINK',
    POOL: 'POOL', SIP_DRINK: 'SIP_DRINK', SHOWER: 'SHOWER', THREE_WAY_TIE: 'THREE_WAY_TIE', TIE: 'TIE',
    UH_OH: 'UH_OH', WINNER: 'WINNER', WISH_PURCHASE: 'WISH_PURCHASE', COCKRING_HANDS: 'COCKRING_HANDS', DONT_LOSE: 'DONT_LOSE' };
  const T = { NONE: 0, LOSER: 1, NO_CHANGE: 2, WINNER: 3 };
  const INSTANT_LOSS = new Set([N.FINISH_DRINK, N.POOL, N.SIP_DRINK, N.SHOWER, N.DUAL_WIELD]);

  const rollDie = (id, death = false, rand = Math.random) => {
    const f = FACES[id];
    return { id, value: f[Math.min(f.length - 1, Math.floor(rand(id, death) * f.length))], death };
  };

  function deathDiceType(winCounter) {
    if (winCounter <= 2) return null;
    if (winCounter <= 4) return 'D4';
    if (winCounter <= 6) return 'D6';
    if (winCounter <= 8) return 'D8';
    if (winCounter <= 10) return 'D10';
    if (winCounter <= 12) return 'D12';
    if (winCounter <= 14) return 'D20';
    return 'D10Percentile';
  }

  // Two d6 on the first roll of a turn, one d6 after; death dice only on the first roll.
  function decideRoll(prevRolls, winCounter, rand = Math.random) {
    const roll = prevRolls.length ? [rollDie('D6', false, rand)] : [rollDie('D6', false, rand), rollDie('D6', false, rand)];
    const death = deathDiceType(winCounter);
    if (death && !prevRolls.length) roll.push(rollDie(death, true, rand));
    return roll;
  }

  const vals = (roll) => roll.map((d) => d.value);
  const allValues = (rolls) => rolls.flatMap(vals);
  const count = (values, v) => values.filter((x) => x === v).length;
  const total = (rolls) => allValues(rolls).reduce((a, b) => a + b, 0);

  // Python Counter.most_common(1): highest count, first-seen wins ties.
  function mostCommon(values) {
    const m = new Map();
    for (const v of values) m.set(v, (m.get(v) || 0) + 1);
    let best = null, bestN = 0;
    for (const [v, n] of m) if (n > bestN) { best = v; bestN = n; }
    return [best, bestN];
  }

  function isTurnFinished(rolls) {
    if (!rolls.length) return false;
    const [dup, n] = mostCommon(vals(rolls[0]));
    if (n < 2) return true;
    const combined = Array(n).fill(dup).concat(rolls.slice(1).flatMap(vals));
    return new Set(combined).size !== 1;
  }

  const ones = (rolls) => count(vals(rolls[0]), 1);
  const almostSnakeEyes = (r) => r.length > 0 && ones(r) === 2;
  function snakeEyesFail(r) {
    if (!r.length || ones(r) < 2) return false;
    if (ones(r) === 3) return true;
    if (r.length < 2) return false;
    return [1, 2, 3].includes(r[1][0].value);
  }
  function snakeEyesSafe(r) {
    if (!r.length || ones(r) < 2 || ones(r) === 3 || r.length < 2) return false;
    return [4, 5, 6].includes(r[1][0].value);
  }
  const c = (r, v) => count(allValues(r), v);

  function individual(rolls, isMrEleven) {
    const res = { note: N.NONE, type: T.NONE, finished: isTurnFinished(rolls) };
    const fin = (note) => { res.note = note; res.finished = true; };
    if (snakeEyesFail(rolls)) fin(N.FINISH_DRINK);
    else if (snakeEyesSafe(rolls)) fin(N.SIP_DRINK);
    else if (c(rolls, 3) >= 3) fin(N.SHOWER);
    else if (c(rolls, 6) >= 6) fin(N.POOL);
    else if (c(rolls, 2) >= 4) fin(N.DUAL_WIELD);
    else if (c(rolls, 4) >= 4) fin(N.HEAD_ON_TABLE);
    else if (c(rolls, 5) >= 5) fin(N.WISH_PURCHASE);
    else if (res.finished && isMrEleven && total(rolls) === 11) { res.note = N.WINNER; res.type = T.WINNER; }

    if (!res.finished) {
      const uhOh = almostSnakeEyes(rolls) || c(rolls, 2) === 3 || c(rolls, 6) === 5 ||
        c(rolls, 4) === 3 || c(rolls, 5) === 4 || c(rolls, 3) === 2;
      if (uhOh) res.note = N.UH_OH;
    }
    if (INSTANT_LOSS.has(res.note)) res.type = T.LOSER;
    return res;
  }

  // playerRolls: array of [id, rolls] in seat order. Returns {results: Map, mrEleven}.
  function group(playerRolls, mrEleven) {
    const rollsOf = new Map(playerRolls);
    const result = new Map();
    let contenders = new Map(playerRolls.map(([p, r]) => [p, individual(r, p === mrEleven)]));
    const totals = () => new Map([...contenders.keys()].map((p) => [p, total(rollsOf.get(p))]));
    const maxOf = (m) => Math.max(...m.values());
    const prune = () => { contenders = new Map([...contenders].filter(([p]) => !result.has(p))); };

    if (![...contenders.values()].every((r) => r.finished)) throw new Error('Round not finished');

    for (const [p, r] of contenders) if (r.type === T.LOSER) result.set(p, r);
    prune();

    if (contenders.size === 3) {
      const t = totals(), max = maxOf(t);
      if ([...t.values()].filter((v) => v === max).length === 3) {
        for (const [p, r] of contenders) {
          if (r.note === N.NONE) r.note = N.THREE_WAY_TIE;
          r.type = T.NO_CHANGE; r.finished = false; result.set(p, r);
        }
        prune();
      }
    }

    {
      const t = totals();
      if (t.get(mrEleven) === 11) {
        const max = maxOf(t);
        for (const [p, r] of contenders) {
          if (p === mrEleven) { r.note = N.WINNER; r.type = T.WINNER; }
          // House rule: anyone else on 11 when Mr Eleven rolls 11 doesn't lose (no win, no drink).
          else if (t.get(p) === 11) { r.note = N.DONT_LOSE; r.type = T.NO_CHANGE; }
          else if (r.note === N.NONE) { r.note = N.SIP_DRINK; r.type = T.LOSER; }
          else r.type = T.LOSER;
          result.set(p, r);
        }
        prune();
      }
    }

    if (contenders.size) {
      const t = totals(), max = maxOf(t);
      if ([...t.values()].filter((v) => v === max).length > 1) {
        for (const [p, r] of contenders) {
          if (r.note === N.NONE) r.note = max === 8 && t.get(p) === 8 ? N.COCKRING_HANDS : N.TIE;
          r.type = T.LOSER; result.set(p, r);
        }
        prune();
      }
    }

    if (contenders.size) {
      const t = totals(), max = maxOf(t);
      for (const [p, r] of contenders) {
        if (t.get(p) === max) { r.type = T.WINNER; if (r.note === N.NONE) r.note = N.WINNER; }
        else { r.type = T.LOSER; if (r.note === N.NONE) r.note = N.SIP_DRINK; }
        result.set(p, r);
      }
      prune();
    }

    // Cockring hands: any two (or more) players on 8 are cockring hands together, whether or not 8 was the
    // top score. (A bigger call on the same player, like snake eyes or a shower, still wins out.)
    {
      const on8 = playerRolls.filter(([, r]) => total(r) === 8).map(([p]) => p);
      if (on8.length >= 2) for (const p of on8) { const r = result.get(p); if (r && [N.NONE, N.SIP_DRINK, N.TIE].includes(r.note)) r.note = N.COCKRING_HANDS; }
    }

    // New Mr Eleven: keeps the title if they rolled 11, else first player on 11.
    let newEleven = mrEleven;
    const allTotals = playerRolls.map(([p, r]) => [p, total(r)]);
    if (!allTotals.some(([p, v]) => p === mrEleven && v === 11)) {
      const hit = allTotals.find(([, v]) => v === 11);
      if (hit) newEleven = hit[0];
    }
    return { results: result, mrEleven: newEleven };
  }

  // Game-level actions, mirroring roll_dice_handler / finish_round_handler / new_round_handler.
  function finishRound(game) {
    const { results, mrEleven } = group(game.players.map((p) => [p.id, p.rolls]), game.mrEleven);
    game.roundFinished = [...results.values()].every((r) => r.finished);
    game.mrEleven = mrEleven ?? '';
    for (const p of game.players) {
      const r = results.get(p.id);
      p.outcome = r.note; p.finished = r.finished;
      if (!game.roundFinished) continue;
      if (r.type === T.WINNER) p.winCounter += 1;
      else if (r.type === T.LOSER) p.winCounter = 0;
    }
  }

  // defer: leave the round open once everyone's done (CARNAGE MODE settles it after a countdown)
  function roll(game, playerId, rand = Math.random, defer = false) {
    const p = game.players.find((x) => x.id === playerId);
    if (!p || p.finished) return null;
    const newRoll = decideRoll(p.rolls, p.winCounter, rand);
    p.rolls.push(newRoll);
    const r = individual(p.rolls, p.id === game.mrEleven);
    p.finished = r.finished; p.outcome = r.note;
    if (!defer && game.players.every((x) => x.finished)) finishRound(game);
    return newRoll;
  }

  function newRound(game) {
    if (!game.roundFinished) return false;
    game.roundId += 1; game.roundFinished = false;
    for (const p of game.players) { p.outcome = N.NONE; p.finished = false; p.rolls = []; }
    return true;
  }

  return { FACES, N, T, deathDiceType, decideRoll, isTurnFinished, individual, group, finishRound, roll, newRound, total, allValues };
})();
export default Rules;
