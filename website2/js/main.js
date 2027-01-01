// Death Dice, played on the game server. The server decides every die and every result; this page draws
// them: each throw is animated on this phone's own table, landing on the server's values.
//
//   net.js   the websocket (sessions, reconnecting)
//   game.js  each gameState → newRound / roll / state / roundEnd events
//   main.js  plays those events on the table and keeps the buttons, labels and pop-ups in step

import R from './lib/rules.js';
import { Table } from './lib/table.js';
import { Sound } from './lib/sound.js';
import { Shake } from './lib/shake.js';
import { buttonDice } from './lib/buttondice.js';
import { DIE_BUTTONS, BEER_MUG, skinButton, blueButton, randomFaces } from './lib/pixeldice.js';
import { skinOf } from './lib/dice3d.js';
import { serverUrl } from './config.js';
import { ServerNet } from './net.js';
import { Log } from './log.js';
import { sendReport } from './bugs.js';
import { ServerGame, shownIds, total } from './game.js';
import { RESULTS, BIG, INSTANT, label, elevenLine } from './outcomes.js';
import { profile, saveProfile, myLook } from './profile.js';
import { $, esc, sleep } from './ui/dom.js';
import { announce, announcing, toast, whenClosed, clearOverlays, closeLayer } from './ui/overlays.js';
import { Labels } from './ui/labels.js';
import { RollButton } from './ui/roll-button.js';
import { Lobby } from './ui/lobby.js';
import { invitePanel, scoresPanel, menuPanel } from './ui/panels.js';
import { unlocksPanel, unlocksLabel, earnedToast } from './ui/unlocks.js';
import { drawBigScreen } from './ui/big-screen.js';
import { namePanel } from './ui/name.js';
import { bugPanel } from './ui/bug.js';
import { takePicture } from './ui/picture.js';
import { app, nicknameData } from './app.js';
import { showAccount } from './ui/account.js';

document.documentElement.classList.toggle('in-app', app.inApp);
const log = new Log();
log.watchPage();

// ---------- Sound, the table and the server ----------
const NEW_ROUND_SOUNDS = [
  ['real-crack-01', 30], ['real-crack-02', 20],
  ['mish-crack-01', 4.4], ['mish-crack-03', 4.4], ['mish-crack-04', 4.4], ['mish-crack-05', 4.4], ['mish-crack-06', 4.4], ['mish-crack-02', 3],
  ['burger-gimme-dat', 1.8], ['burger-gimme-dat2', 1.8], ['burger-im-jokin3', 1.8], ['burger-im-jokin', 1.8], ['burger-i-shouldve-got-that', 1.8],
  ['burger-im-jokin2', 1.8], ['burger-im-jokin5', 1.8], ['burger-i-shouldve-got-that2', 1.8], ['burger-are-you-gonna-tell-people-i-did-that', 1.8],
  ['burger-that-looks-really-good', 1.8], ['burger-im-gonna-eat-the-whole-thing', 2],
  ['burger-i-would-like-to-try', 1], ['burger-kill-the-president', 1], ['burger-im-jokin4', 1], ['burger-im-just-a-scared-little-boy', 0.9], ['burger-its-no-big-deal', 1],
  ['eyes-of-a-panther', 0.1],
].map(([name, w]) => ({ url: `audio/newround/${name}.mp3`, w, vol: name.startsWith('burger') ? 1 : 0.4 }));

const sound = new Sound(NEW_ROUND_SOUNDS);
sound.on = profile.sound;
const table = new Table($('#table'), { onHit: (strength, mine) => sound.hit(strength, mine || onScreen()) });
const labels = new Labels(table, $('#labels'));
const net = new ServerNet(serverUrl());
log.watchNet(net);

/** Where this page is: in the lobby, or in a game. */
let playing = false, leaving = false, reconnecting = false;
/** The game as last drawn: { game, stats, history } (see game.js). */
let view = null;
let pendingRoll = 0;        // until when your own throw is on its way to the server
let roundSeq = 0;           // goes up each new round, so late callbacks from the last one do nothing
const landed = {};          // pid -> how many of their dice have landed on this phone
const settleQ = [];         // things to do once every die on the table has stopped
const settle = (fn) => settleQ.push(fn);
const away = new Map();     // pid -> their throw playing on the big screen and not here (a promise)

/** Whether this page is the big screen: it shows everyone, and nobody plays on it. */
const onScreen = () => !!view?.game.isScreen;
// Dice still moving, here or on the big screen: a phone mustn't give away what the big screen hasn't shown
const rolling = (pid) => table.isRolling(pid) || away.has(pid);
const idle = () => table.isIdle() && !away.size;

const me = () => net.playerId;
const myPlayer = () => view?.game.players.find((p) => p.id === me());
const shown = (p) => (p && view?.game.mrEleven === p.id ? 'Mr Eleven' : p?.name || '');
const serverGame = new ServerGame({
  selfId: me, selfName: () => profile.name, label,
  look: (id) => (id === me() ? myLook() : {}),
});

// ---------- Events from the server ----------
net.on('message', (m) => {
  if (m.action !== 'gameState' || !m.data || leaving || net.closed) return;
  if (!playing) enterGame();
  // so a closed tab can come back to this game (a big screen has no player to come back as)
  if (!m.data.spectators?.some((s) => s.screen && s.id === me())) net.remember({ code: m.data.gameId });
  for (const ev of serverGame.update(m.data)) {
    if (ev.t === 'newRound') onNewRound();
    else if (ev.t === 'roll') onRoll(ev);
    else if (ev.t === 'state') onState(ev);
    else if (ev.t === 'roundEnd') onRoundEnd(ev);
  }
});
net.on('message', (m) => {
  if (m.action !== 'unlocked' || !playing) return;
  // (not before you can see the dice that did it)
  settle(() => { for (const a of m.data?.achievements || []) toast(earnedToast(a)); });
});
net.on('lost', () => reconnect());

function onNewRound() {
  roundSeq++;
  sound.crack();
  for (const pid in landed) landed[pid] = 0;
  labels.clearEffects();
}

function onState(next) {
  const before = view;
  view = next;
  showScreen(next.game.isScreen);
  const ids = shownIds(next.game, me());
  if (!before || table.order.join() !== ids.join()) table.layout(ids, onScreen() ? null : me());
  for (const p of next.game.players) {
    if (!ids.includes(p.id)) { landed[p.id] = p.rolls.flat().length; continue; }
    table.setName(p.id, shown(p));
    table.setMat(p.id, p.mat);
    if (table.isRolling(p.id)) continue;   // (it lands on these dice; the roll's own callback catches up)
    table.sync(p.id, p.rolls.flat(), p.skins, p.rest);
    landed[p.id] = p.rolls.flat().length;
  }
  fitInsets();
  if (before) announceKicks(before.game.spectators, next.game.spectators);
  settle(updatePlates);
  settle(applyFlames);
  render();
}

function announceKicks(before, now) {
  for (const s of now) {
    if (!s.kicked || before.some((b) => b.id === s.id)) continue;
    toast(s.id === me() ? "<b>You were kicked.</b> Tap I'm Back Baby to play again." : `<b>${esc(s.name)}</b> was kicked`);
  }
}

/** Once the dice have stopped and every total shows, give people a moment to take the numbers in. */
const afterNumbers = (fn) => { const seq = roundSeq; settle(() => setTimeout(() => { if (seq === roundSeq && view) fn(); }, 700)); };

/** A throw this phone doesn't draw, because the big screen does: resolves once it has had time to land there. */
function throwAway(m) {
  const ms = m.sim ? (m.sim.frames.length - 1) / m.sim.hz * 1000 : 1500;
  const thrown = (away.get(m.pid) || Promise.resolve()).then(() => sleep(ms))
    .then(() => { if (away.get(m.pid) === thrown) away.delete(m.pid); });
  away.set(m.pid, thrown);
  return thrown;
}

function onRoll(m) {
  const mine = m.pid === me(), drawn = table.order.includes(m.pid), seq = roundSeq;
  if (mine) pendingRoll = 0;
  if (m.perfect && drawn) table.flash(m.pid);
  const thrown = drawn ? table.roll(m.pid, m.dice, { sim: m.sim, intensity: m.intensity, seed: m.seed, skin: m.skins, aim: m.aim, perfect: m.perfect }) : throwAway(m);
  thrown.then(() => {
    const here = table.order.includes(m.pid);   // (their area can come or go with the big screen)
    landed[m.pid] = m.count;
    // Once all their throws have landed, their area shows exactly the dice in the game (a state that
    // came in mid-throw couldn't sync it, and anything left over from before goes now)
    const now = view?.game.players.find((p) => p.id === m.pid);
    if (here && now && !table.isRolling(m.pid)) { table.sync(m.pid, now.rolls.flat(), now.skins, now.rest); landed[m.pid] = now.rolls.flat().length; }
    if (seq !== roundSeq) { render(); return; }   // the next round started while this was still rolling

    if (here && m.outcome === 'SHOWER') { labels.shower(m.pid); sound.shower?.(); }
    if (here && m.outcome === 'WISH_PURCHASE') labels.cash(m.pid);
    const d6 = m.dice.filter((d) => !d.death);
    if (here && d6.length === 2 && d6.every((d) => d.value === 1)) table.snake(m.pid);

    if (BIG.has(m.outcome)) {
      // Someone else's is stamped on their own area; yours gets the big pop-up a moment after your dice land
      if (!mine) { if (!labels.stamp(m.pid, RESULTS[m.outcome][0], RESULTS[m.outcome][1])) toast(`<b>${esc(m.name)}</b>: ${esc(RESULTS[m.outcome][0])}`); }
      else if (!m.round.finished) setTimeout(() => { if (seq === roundSeq && view) announce(m.outcome, m.name); }, 500);
    } else if (m.outcome === 'SIP_DRINK' && !m.round.finished) {
      if (mine) announce('SIP_DRINK', m.name, 'Snake eyes, then a 4, 5 or 6. You got off with a sip.');
      else labels.stamp(m.pid, 'DRINK');
    } else if (m.outcome === 'UH_OH') {
      toast(`<b>${esc(m.name)}</b>: uh oh... roll again`);
    } else if (mine && !m.round.finished && !m.outcome && !myPlayer()?.finished) {
      toast('Doubles! Roll again');
    }
    if (m.round.finished) afterNumbers(() => announceRound(m.round));
    if (m.round.tie3) settle(() => announce('THREE_WAY_TIE', m.round.tie3.join(', ')));
    if (m.round.newEleven) settle(() => toast(elevenLine(esc(m.round.newEleven))));
    render();
  });
  render();
}

function onRoundEnd(m) {
  afterNumbers(() => announceRound(m));
  if (m.newEleven) settle(() => toast(elevenLine(esc(m.newEleven))));
}

/** The round is over: your pop-up says what you have to do; who won goes underneath. */
function announceRound({ winners = [] } = {}) {
  const mine = myPlayer(), out = mine?.outcome;
  if (out && RESULTS[out] && out !== 'UH_OH' && out !== 'THREE_WAY_TIE') {
    const rest = winners.filter((w) => w !== shown(mine) && w !== mine.name);
    const also = out === 'WINNER'
      ? (rest.length ? `Also winning: ${rest.join(' & ')}.` : '')
      : (winners.length ? `${winners.join(' & ')} won.` : 'Nobody won this round.');
    announce(out, 'You', undefined, { also, ms: 4500 });
    return;
  }
  // not in this round (watching): just who won
  if (winners.length) announce('WINNER', winners.join(' & '), RESULTS.WINNER[3]);
  else announce('TIE', 'Nobody wins', 'No winner this round. Everyone drinks.');
}

function updatePlates() {
  if (!view) return;
  for (const p of view.game.players) {
    if (!table.order.includes(p.id)) continue;
    table.setPlate(p.id, [shown(p)]);
    table.setStreak(p.id, p.winCounter || 0);
  }
}

// Death dice: win 3 in a row and your area catches fire; the flames grow as the die does.
const TIERS = ['D4', 'D6', 'D8', 'D10', 'D12', 'D20', 'D10Percentile'];
const tierOf = (wins) => { const die = R.deathDiceType(wins); return die ? TIERS.indexOf(die) + 1 : 0; };
const dieName = (die) => (die === 'D10Percentile' ? 'd%' : die.toLowerCase());
let flameTiers = {};
function applyFlames() {
  if (!view) return;
  for (const p of view.game.players) {
    const tier = tierOf(p.winCounter), was = flameTiers[p.id] || 0;
    if (table.order.includes(p.id)) table.setFlames(p.id, tier);
    if (tier > was) {
      const die = dieName(R.deathDiceType(p.winCounter));
      toast(p.id === me() ? `<b>You have the death dice</b> (${die}). You must keep winning.` : `<b>${esc(shown(p))}</b> ${was ? 'upgraded' : 'has'} the death dice (${die})`);
      if (p.id === me()) sound.whoosh(tier);
    } else if (!tier && was) {
      if (p.id === me()) toast('<b>You lost the death dice.</b>');
      else if (!labels.stamp(p.id, 'DEATH DICE LOST', '#9a9a9a')) toast(`<b>${esc(shown(p))}</b> lost the death dice`);
    }
    flameTiers[p.id] = tier;
  }
}

// ---------- Rolling ----------
const canRoll = () => {
  const p = myPlayer();
  return !!(p && !p.finished && !view.game.roundFinished && !table.isRolling(me()) && Date.now() > pendingRoll && !announcing());
};
/** The dice you're about to throw: two to start (plus any death dice), then one at a time. */
function nextDice() {
  const p = myPlayer(), rolls = p?.rolls || [];
  let k = rolls.flat().filter((d) => !d.death).length;
  return R.decideRoll(rolls, p?.winCounter || 0, () => 0.5).map((d) => ({ id: d.id, death: d.death, skin: d.death ? '' : profile.skins[k++ % 2] }));
}
function roll(intensity, { aim = null, perfect = false } = {}) {
  if (!canRoll()) return;
  if (perfect) { sound.hyah(); toast('<b>PERFECT THROW!</b>'); }
  pendingRoll = Date.now() + 3000;   // (until the server's answer comes back)
  serverGame.throwing({ intensity, perfect, aim });
  // the server throws the dice: how hard, and for a fling where you let go and which way
  net.send('rollDice', { intensity, perfect, ...(aim ? { aim } : {}) });
  render();
}
const rollButton = new RollButton({ button: $('#bRoll'), table, me, canRoll, dice: nextDice, onRoll: roll });
const shake = new Shake({ onThrow: (intensity) => roll(intensity), onLevel: (level) => rollButton.showCharge(level) });
const nextRound = () => { if (view?.game.roundFinished && idle() && !onScreen()) net.send('newRound'); };
// Next round starts when you let go, however long you held it: people hold it like the Roll button. A long press
// would otherwise open the image menu and cancel the tap, so the button keeps the pointer and blocks that menu.
const bNew = $('#bNew');
let newDown = null;
bNew.addEventListener('pointerdown', (e) => { newDown = e.pointerId; bNew.setPointerCapture?.(e.pointerId); e.preventDefault(); });
bNew.addEventListener('pointerup', (e) => { if (newDown === e.pointerId) { newDown = null; nextRound(); } });
bNew.addEventListener('pointercancel', () => { newDown = null; });
bNew.addEventListener('contextmenu', (e) => e.preventDefault());
bNew.addEventListener('click', (e) => { if (e.detail === 0) nextRound(); });   // keyboard Enter
addEventListener('keydown', (e) => {
  if (e.key.toLowerCase() === 'n' && !e.target.matches('input')) nextRound();
});
// Sat out (benched after a shower or a finished drink, or just watching): back in from the next round
const mySeat = () => view?.game.spectators.find((s) => s.id === me());
$('#bBack').onclick = () => { if (mySeat() && !mySeat().returning) net.send('imBack'); };
function subOut() {
  const p = myPlayer();
  if (!p) return;
  net.send('subOut');
  toast(view.game.roundFinished || !p.rolls.length ? '<b>Subbed out.</b> Go do what you have to do.' : '<b>Subbing out.</b> This round still counts: you sit out from the next one.');
}

// A drink to finish: these results colour your area until you tap the mug
const DRINKS = { DUAL_WIELD: ['yellow', '#c9a512'], HEAD_ON_TABLE: ['orange', '#c8621a'], COCKRING_HANDS: ['magenta', '#b0228a'] };
/** The drink a player owes, once this phone has shown the dice that did it. */
const owes = (p) => (p && !rolling(p.id) && DRINKS[p.drink]) || null;
$('#bMug img').src = BEER_MUG;
$('#bMug').onclick = () => { net.send('drank'); toast('<b>Cheers!</b> Back to normal.'); };

// ---------- Drawing the buttons and labels ----------
let dieKey = '';
function render() {
  if (!view) return;
  const g = view.game, mine = myPlayer(), ready = canRoll();
  const roundDone = g.roundFinished && idle();
  $('#codeTxt').textContent = g.code;
  // the button vanished under your finger: let the press go, so it never comes back holding your dice
  if (!rollButton.charging && rollButton.active && !rollButton.waiting) rollButton.reset();
  // your dice stay in your hand until the server's throw comes back (or doesn't)
  if (rollButton.waiting && Date.now() > pendingRoll) rollButton.drop();
  const rollBtn = $('#bRoll');
  rollBtn.disabled = !ready && !rollButton.charging; rollBtn.classList.toggle('ready', ready);
  rollBtn.hidden = !mine || roundDone || !(ready || rollButton.charging);
  const canStart = roundDone && (g.players.length > 0 || g.spectators.some((s) => s.returning));   // (someone has to play it)
  $('#bNew').hidden = !canStart; $('#bNew').disabled = !canStart;

  // The Roll button shows the dice you're about to throw, in your skins
  const next = nextDice(), key = `${g.roundId}|${mine?.rolls.length}|${next.map((d) => d.id + d.skin).join(',')}`;
  if (key !== dieKey) {
    dieKey = key;
    const img = rollBtn.querySelector('img');
    try {
      const b = buttonDice(next, next.length === 1 ? 100 : Math.min(200, 62 * next.length + 30), table.pix || 2);
      img.src = b.url; img.style.width = `${b.w}px`; img.style.height = `${b.h}px`;
    } catch { img.src = skinButton(skinOf(profile.skins[0]), randomFaces()); }
    $('#bNew img').src = blueButton(randomFaces());
  }

  const seat = mySeat();
  $('#bBack').hidden = !seat; $('#bBack').disabled = !!seat?.returning;
  $('#bBack').textContent = seat?.returning ? 'Back next round' : "I'm Back Baby";
  let hint = '';
  if (seat?.benched) hint = `Benched: ${label(seat.benched)}`;
  else if (seat?.kicked) hint = 'Kicked';
  else if (!mine) hint = 'Watching';
  else if (mine.subbingOut) hint = 'You sit out from next round';
  else if (mine.finished && !g.roundFinished && !table.isRolling(me()) && Date.now() > pendingRoll) {
    hint = `Waiting for: ${g.players.filter((p) => !p.finished).map(shown).join(', ')}`;
  }
  $('#hint').textContent = hint;

  const drink = owes(mine);
  $('#bMug').hidden = !drink; $('#bMug').dataset.tint = drink?.[0] || '';
  for (const p of g.players) if (table.order.includes(p.id)) table.setTint(p.id, owes(p)?.[1] || null);

  // Each player's total, in a circle in their area, once their dice have landed
  for (const p of g.players) {
    const all = p.rolls.flat(), seen = all.slice(0, landed[p.id] ?? all.length);
    const settled = !rolling(p.id) && seen.length === all.length;
    if (onScreen() || !(settled && p.finished && all.length) || !table.order.includes(p.id)) { labels.hideScore(p.id); continue; }
    const lost = (roundDone && p.outcome !== 'WINNER' && p.outcome !== 'THREE_WAY_TIE') || INSTANT.has(p.outcome);
    labels.score(p.id, total(p.rolls), {
      result: roundDone && p.outcome === 'WINNER' ? 'win' : lost ? 'lose' : '',
      title: roundDone || INSTANT.has(p.outcome) ? label(p.outcome) : '',
    });
  }
  for (const pid of [...labels.scores.keys()]) if (!g.players.some((p) => p.id === pid)) labels.hideScore(pid);
  // Uh oh: a red glow round their area until the round is settled (once you can see the dice that did it)
  labels.uhoh(g.roundFinished ? [] : g.players.filter((p) => p.outcome === 'UH_OH' && table.order.includes(p.id) && !rolling(p.id)).map((p) => p.id));
  if (onScreen()) renderScreen(roundDone);
}
whenClosed(render);

/** The big screen: everyone's dice so far, and how they did once you can see it. */
function renderScreen(roundDone) {
  const g = view.game;
  const rows = g.players.map((p) => {
    const seen = p.rolls.flat().slice(0, landed[p.id] ?? Infinity);
    const known = !rolling(p.id) && (roundDone || INSTANT.has(p.outcome));
    const notes = [known ? label(p.outcome) : '', p.winCounter && (roundDone || !g.roundFinished) ? `Streak ${p.winCounter}` : ''];
    return { name: shown(p), total: seen.length ? total([seen]) : '', note: notes.filter(Boolean).join(', '), win: roundDone && p.outcome === 'WINNER' };
  });
  drawBigScreen({ game: g, rows, soundOn: sound.on });
}
$('#bigSide').onclick = (e) => {
  if (e.target.closest('#bsSound')) { toggleSound(); render(); }
  else if (e.target.closest('#bsLeave')) leaveGame();
};

/** Turns this page into the big screen, or back. */
function showScreen(on) {
  if ($('#bigSide').hidden === !on) return;
  $('#bigSide').hidden = !on;
  document.body.classList.toggle('big-screen', on);
  $('#bar').hidden = $('#controls').hidden = on || !playing;
  table.resize();   // (the panel takes some of its width)
}

function fitInsets() {
  if (!playing) return;
  if (onScreen()) {
    // clear of the table's wooden rim, which is wider on a big screen (and stands up, along the bottom). On a narrow window the panel is a bar
    // along the bottom
    const side = $('#bigSide'), size = Math.min(table.cssW, table.cssH);
    table.setInsets(Math.round(size * 0.03), Math.round(size * 0.045) + (side.offsetWidth >= innerWidth ? side.offsetHeight : 0));
    const [pid] = table.order;
    if (pid) table.setPix(Math.max(1, Math.floor(table.diePx(pid) / 40)));
  } else {
    // your dice fill the phone while a big screen shows the others': keep them out from under the top bar
    const alone = view?.game.bigScreen && shownIds(view.game, me()).join() === me();
    table.setInsets(alone ? $('#bar').offsetHeight : 12, 12);
  }
}
addEventListener('resize', () => requestAnimationFrame(fitInsets));

function frame() {
  labels.place(me());
  rollButton.frame();
  if (settleQ.length && idle()) { for (const fn of settleQ.splice(0)) fn(); render(); }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
setInterval(() => { if (view) render(); }, 500);

// ---------- Lobby, joining and leaving ----------
const lobby = new Lobby({ onHost: () => play(''), onJoin: (code) => play(code), onResume: resume, onScreen: (code) => play(code, { screen: true }) });

/** A game a closed tab can go back to: the server keeps its player for a minute after it drops. */
const resumable = () => { const last = net.last; return last?.code && Date.now() - last.at < 90e3 ? last : null; };

/** Tells the server your name and look. It answers with the look you got: starters in place of any you haven't
 *  unlocked. */
async function introduce(name) {
  const sent = myLook();
  const { data } = await net.request('setNickname', await nicknameData(app, name, sent)).catch((e) => {
    throw new Error(e.message === 'Invalid nickname' ? "That name won't work. Try another." : e.message);
  });
  if (app.inApp && !data?.loggedIn) return;   // (the app couldn't get a token: they're still unlocked)
  const now = myLook(), changed = now.mat !== sent.mat || now.skins.join() !== sent.skins.join();
  if (!data?.skins || changed) return;
  profile.skins = data.skins; profile.mat = data.mat; saveProfile();
}

/** Host (no code) or join (a code), as a player or as the big screen. The gameState that follows takes you in. */
async function play(code, { screen = false } = {}) {
  lobby.busy(true, code ? 'Joining...' : 'Setting up your table...');
  try {
    await net.connect();
    if (!screen) await introduce(profile.name);
    const as = screen ? { screen } : undefined;
    const joining = code ? net.request('joinGame', { gameId: code, ...as }) : net.request('createGame', as, 'joinGame');
    await joining.catch((e) => { 
      if (!/^Unable to join game/.test(e.message)) throw e;
      lobby.setInvite('');
      throw new Error(`There's no game ${code}. Check the code.`);
    });
  } catch (e) { lobby.show(e.message, resumable()); }
}

async function resume() {
  lobby.busy(true, 'Rejoining...');
  net.close(); net.resume();
  try {
    await net.connect();
    const t0 = Date.now();
    while (!playing && Date.now() - t0 < 4000) await sleep(100);
    if (!playing) throw new Error('That game has finished.');
    net.send('setLook', myLook());   // (it may have been changed in the lobby)
  } catch (e) { net.sessionId = ''; lobby.show(e.message); }
}

function enterGame() {
  playing = true;
  lobby.hide();
  $('#bar').hidden = false; $('#controls').hidden = false;
  try { if (location.search) history.replaceState(null, '', location.pathname); } catch { /* not allowed */ }
  // (on an iPhone nothing arrives until you've allowed it, from the menu)
  if (shake.supported && profile.shake) shake.enable();
  requestWake();
  requestAnimationFrame(fitInsets);
}

async function leaveGame(reason = '') {
  roundSeq++;
  leaving = true;
  const going = net.leave();
  serverGame.reset();
  playing = false; view = null; flameTiers = {}; settleQ.length = 0; away.clear();
  showScreen(false);
  for (const pid of table.order) table.clear(pid);
  table.layout([], '');
  labels.clear(); clearOverlays();
  $('#bar').hidden = true; $('#controls').hidden = true;
  wakeLock?.release?.().catch(() => {}); wakeLock = null; app.wake(false);
  lobby.show(reason);
  await going;
  leaving = false;
}

/** The connection dropped mid-game: back on the same session, then catch up (or join again). */
async function reconnect() {
  if (!playing || leaving || reconnecting) return;
  reconnecting = true;
  toast('<b>Connection lost.</b> Reconnecting...');
  const ok = await net.reconnect();
  reconnecting = false;
  if (!ok || !playing) return;
  try {
    const gameId = view?.game.code || net.last?.code;
    if (onScreen()) await net.request('joinGame', { gameId, screen: true });
    else {
      await introduce(profile.name);
      await net.request('joinGame', { gameId });
      net.send('setLook', myLook());   // (picked while the connection was down)
    }
    toast('<b>Reconnected</b>');
  } catch { leaveGame('That game has ended.'); }
}
document.addEventListener('visibilitychange', () => {
  if (document.visibilityState !== 'visible') return;
  if (playing) requestWake();
  if (playing && !net.open) reconnect();   // (a phone that slept may not have noticed the socket go)
});

let wakeLock = null;
async function requestWake() {
  if (app.inApp) { app.wake(true); return; }   // (the app's WebView has no navigator.wakeLock)
  try { wakeLock = await navigator.wakeLock?.request('screen'); } catch { /* not supported */ }
}

/** Runs fn(connection) on the page's connection, or on one of its own while that's closed: opening the page's
 *  in the lobby would start a session, and forget the game you could still resume. */
async function withServer(fn) {
  const own = net.open ? null : new ServerNet(serverUrl(), { tab: null, storage: null });
  try {
    if (own) await own.connect();
    return await fn(own || net);
  } finally { own?.leave(); }
}

// ---------- Your stats ----------
/** Your account's counts and achievements. */
const myProgress = () => withServer(async (via) => {
  const idToken = await app.token();
  return (await via.request('getProgress', idToken ? { idToken } : {})).data;
});

/** Asks the server to delete your account. */
const deleteAccount = () => withServer(async (via) => {
  const idToken = await app.token();
  if (!idToken) throw new Error("Couldn't check your login. Try again.");
  await via.request('deleteAccount', { idToken });
});

// ---------- Reporting a bug ----------
function reportBug() {
  // As it is now, not when they've finished typing
  const now = {
    at: new Date().toISOString(), player: me(), url: location.href, browser: navigator.userAgent, inApp: app.inApp,
    screen: { width: innerWidth, height: innerHeight, pixelRatio: devicePixelRatio },
    profile: { ...profile }, view: structuredClone(view), table: { order: table.order, insets: table.insets, pix: table.pix }, log: log.read(),
  };
  bugPanel({
    picture: takePicture(table),
    onSend: (message, picture) => withServer((via) => sendReport(via, { message, ...now, picture })),
  });
}

// ---------- Unlocks: your dice and mat ----------
let lookTimer = 0;
function pickLook() {
  unlocksPanel(myProgress, () => {
    saveProfile();
    // One message once you stop tapping: two sent close together could be handled in the wrong order
    clearTimeout(lookTimer);
    lookTimer = setTimeout(() => { if (playing) net.send('setLook', myLook()); }, 400);
  });
}
$('#bLook').innerHTML = unlocksLabel();
$('#bLook').onclick = pickLook;

// ---------- Your name ----------
function changeName() {
  namePanel({
    eleven: view?.game.mrEleven === me(),
    async onSave(name) {
      await introduce(name);
      profile.name = name; saveProfile();
      toast(`<b>You're now ${esc(name)}.</b>`);
    },
  });
}

// ---------- The top bar ----------
function toggleSound() { sound.on = !sound.on; profile.sound = sound.on; saveProfile(); }
$('#codeBtn').onclick = () => { if (view) invitePanel(view.game.code); };
$('#bMenu').onclick = () => {
  if (!view) return;
  menuPanel({
    game: view.game, me: me(), onScores: () => { if (view) scoresPanel(view); }, soundOn: sound.on,
    onSound: toggleSound,
    shakeOn: shake.supported ? shake.on : null, onShake: toggleShake,
    onLook: pickLook, onName: changeName, onBug: reportBug,
    onKick: (playerId) => net.send('kick', { playerId }), onSubOut: subOut,
    onLeave: () => leaveGame(),
  });
};
// In the app, Android's back button closes a panel, or opens the menu (where you can leave) mid-game; in the
// lobby it lets the app close.
app.onBack = () => {
  if ($('#layer').innerHTML) { closeLayer(); return true; }
  if (playing) { $('#bMenu').click(); return true; }
  return false;
};
async function toggleShake() {
  const turnOn = !shake.on;
  profile.shake = turnOn; saveProfile();
  if (!turnOn) { shake.disable(); toast('Shake to roll is off. Hold the dice to roll.'); return; }
  const ok = await shake.enable();
  if (!ok && shake.blocked) toast("<b>Shake to roll can't work here:</b> this page isn't being given your phone's motion sensor. Hold the dice to roll.");
  else if (!ok) toast('Shake to roll needs motion access. You can still hold the dice.');
  else toast('<b>Shake to roll is on.</b> Shake harder to throw harder.');
}

// ---------- Start-up ----------
document.querySelectorAll('img[data-die]').forEach((img) => { img.src = DIE_BUTTONS[img.dataset.die]; });
document.fonts?.load('16px "Press Start 2P"').then(() => table.redrawNames()).catch(() => {});
if (!serverUrl()) lobby.show("Can't find the game server (js/terraform.js is missing).");
else {
  lobby.show('', resumable());
  showAccount(app, myProgress, deleteAccount);
  // this tab was already in a game (a reload): straight back in
  if (net.sessionId) net.connect().catch(() => {});
}

// For the browser tests
window.__dd = { get view() { return view; }, get playing() { return playing; }, me, canRoll, roll, table, idle };
