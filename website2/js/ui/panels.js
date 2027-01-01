// The panels behind the top bar's buttons: invite, rules, scores and the menu.

import { esc } from './dom.js';
import { modal, closeLayer } from './overlays.js';
import { unlocksLabel } from './unlocks.js';
import { qrcode } from '../../vendor/qrcode.js';

export function inviteLink(code) { return `${location.origin}${location.pathname}?join=${code}`; }

/** A QR code of text, as SVG: dark on white, with the clear border cameras need. */
export function qrSvg(text) {
  const qr = qrcode(0, 'M');   // (0: the smallest size that fits)
  qr.addData(text); qr.make();
  return qr.createSvgTag({ cellSize: 1, margin: 4, scalable: true, alt: 'QR code of the link' });
}

/** Who's in the game but not playing, and why (HTML), or ''. */
export function watchingLine(game) {
  const why = (s) => (s.returning ? ' (back next round)' : s.benched ? ' (benched)' : s.kicked ? ' (kicked)' : '');
  return game.spectators.length ? `<p class="small">Watching: ${esc(game.spectators.map((s) => s.name + why(s)).join(', '))}</p>` : '';
}

export function invitePanel(code) {
  const link = inviteLink(code);
  modal(`<h2>Invite players</h2><p>Friends open the game and enter this code:</p><div class="bigcode">${esc(code)}</div>
    <p>Or send them this link:</p><div class="link">${esc(link)}</div>
    <div class="qr">${qrSvg(link)}</div>
    <div class="btnrow"><button class="btn" id="cp">Copy link</button>${navigator.share ? '<button class="btn alt" id="sh">Share</button>' : ''}</div>`);
  document.getElementById('cp').onclick = async (e) => {
    try { await navigator.clipboard.writeText(link); e.target.textContent = 'Copied'; } catch { e.target.textContent = 'Copy failed'; }
  };
  const share = document.getElementById('sh');
  if (share) share.onclick = () => navigator.share({ title: 'Death Dice', text: `Join my Death Dice game: ${code}`, url: link }).catch(() => {});
}

export function rulesPanel() {
  modal(`<h2>The rules</h2>
  <p>Every player rolls two 6-sided dice. Your score is the sum of all your dice. Highest score wins; everyone else sips.</p>
  <p>Roll doubles and you roll again. Keep rolling the same number and you keep going:</p>
  <ul><li><b>Two 1s:</b> roll again. A 1, 2 or 3 means finish your drink; 4, 5 or 6 and you just sip. Three 1s straight away: finish it.</li>
  <li><b>Four 2s:</b> dual wield. A drink in each hand until one is finished.</li>
  <li><b>Three 3s:</b> stop playing and go have a shower.</li>
  <li><b>Four 4s:</b> head on the table until your drink is finished.</li>
  <li><b>Five 5s:</b> buy something from Wish.com and give it to Mr Eleven.</li>
  <li><b>Six 6s:</b> jump into the nearest large body of water.</li>
  <li><b>Two or more players on 8</b> (top score or not): quantum cockring hands until your drink is finished.</li></ul>
  <p><b>Mr Eleven.</b> Finish on 11 and you are Mr Eleven, until someone else takes it. If Mr Eleven rolls 11, Mr Eleven wins.</p>
  <p><b>Death dice.</b> Win 3 in a row and you also roll a d4 death dice, and your table catches fire. Keep winning or lose it. Every two more wins upgrades it: d6, d8, d10, d12, d20, then the percentile die, and the flames grow.</p>
  <p><b>Ties.</b> If the top score is tied, everyone still in drinks. A three-way tie among the last three standing means all three roll again.</p>
  <p class="small">May God have mercy on your souls.</p>`);
}

/** state: { game, stats, history } from game.js. */
export function scoresPanel({ game, stats, history }) {
  const blank = { wins: 0, best: 0, drinks: 0, finish: 0, wet: 0 };
  const rows = game.players.map((p) => {
    const s = stats[p.id] || blank;
    return `<tr><td>${esc(p.name)}${game.mrEleven === p.id ? ' (XI)' : ''}</td><td>${s.wins}</td><td>${p.winCounter}</td><td>${Math.max(s.best, p.winCounter)}</td><td>${s.drinks}</td><td>${s.finish}</td><td>${s.wet}</td></tr>`;
  }).join('');
  const past = history.slice().reverse().map((h) => `<li>Round ${h.round}: ${h.winners.length ? `${esc(h.winners.join(' & '))} won` : 'no winner'}${h.notes.length ? `. ${esc(h.notes.join(', '))}` : ''}</li>`).join('');
  modal(`<h2>Scores</h2><div class="scroll"><table><thead><tr><th>Player</th><th>Wins</th><th>Streak</th><th>Best</th><th>Drinks</th><th>Finished</th><th>Wet</th></tr></thead><tbody>${rows}</tbody></table></div>
    <h3>Recent rounds</h3>${past ? `<ul>${past}</ul>` : '<p class="small">No rounds finished yet.</p>'}
    <p class="small">Since you joined this game.</p>`);
}

/** The menu: the scores, sound, shake to roll, your dice and mat, your name, the rules, reporting a bug, who's here (and kicking
 *  them), sitting out, and leaving. shakeOn: null on a device that can't be shaken (no button). */
export function menuPanel({ game, me, onScores, soundOn, onSound, shakeOn, onShake, onLook, onName, onBug, onKick, onSubOut, onLeave }) {
  const mine = game.players.find((p) => p.id === me);
  const shown = (p) => (game.mrEleven === p.id ? 'Mr Eleven' : p.name);
  const players = game.players.map((p) => `<div class="prow"><span class="n">${esc(shown(p))}${p.id === me ? ' (you)' : ''}${p.connected === false ? ' <span class="off">offline</span>' : ''}</span>${p.id === me ? '' : `<button class="btn alt" data-kick="${esc(p.id)}" aria-label="Kick ${esc(shown(p))}">Kick</button>`}</div>`).join('');
  modal(`<h2>Menu</h2>
    <div class="menugrid"><button class="btn alt" id="mScores">Scores</button>
    <button class="btn alt" id="mSound">Sound: ${soundOn ? 'on' : 'off'}</button>
    ${shakeOn === null ? '' : `<button class="btn alt" id="mShake">Shake: ${shakeOn ? 'on' : 'off'}</button>`}
    <button class="btn alt" id="mLook">${unlocksLabel()}</button>
    <button class="btn alt" id="mName">Change name</button>
    <button class="btn alt" id="mRules">Rules</button>
    <button class="btn alt" id="mBug">Report bug</button></div>
    <h3>Players</h3>${players}${watchingLine(game)}
    <div class="btnrow">${mine ? `<button class="btn alt" id="mSub" ${mine.subbingOut ? 'disabled' : ''}>${mine.subbingOut ? 'Out next round' : 'Sub out'}</button>` : ''}
    <button class="btn" id="mLeave">Leave game</button></div>`);
  document.getElementById('mScores').onclick = onScores;
  document.getElementById('mSound').onclick = () => { onSound(); closeLayer(); };
  const shake = document.getElementById('mShake');
  if (shake) shake.onclick = () => { closeLayer(); onShake(); };
  document.getElementById('mLook').onclick = onLook;
  document.getElementById('mName').onclick = onName;
  for (const b of document.querySelectorAll('[data-kick]')) {
    b.onclick = () => {   // a second tap means it
      if (!b.dataset.sure) { b.dataset.sure = '1'; b.textContent = 'Sure?'; b.classList.remove('alt'); return; }
      closeLayer(); onKick(b.dataset.kick);
    };
  }
  const sub = document.getElementById('mSub');
  if (sub) sub.onclick = () => { closeLayer(); onSubOut(); };
  document.getElementById('mRules').onclick = rulesPanel;
  document.getElementById('mBug').onclick = onBug;
  document.getElementById('mLeave').onclick = () => { closeLayer(); onLeave(); };
}
