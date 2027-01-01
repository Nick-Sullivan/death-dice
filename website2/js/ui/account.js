// In the app only: who you're logged in as, your lifetime stats, your account (logging out), and for developers the
// server the app points at.

import { $, esc } from './dom.js';
import { modal } from './overlays.js';

const DOCS = 'https://github.com/Nick-Sullivan/death-dice/blob/main/docs';
const DEATH_DICE = ['-', 'd4', 'd6', 'd8', 'd10', 'd12', 'd20', 'd%'];

/** Rows of the stats panel: [label, value] from the server's counts (missing ones are 0). */
export function statRows(s) {
  if (!s) return null;
  const n = (k) => Number(s[k]) || 0;
  const rounds = n('rounds_played');
  const pct = rounds ? `${(100 * n('outcome_winner') / rounds).toFixed(1)}%` : '-';
  return [
    ['Rolls', n('dice_rolled')],
    ['Games', n('games_played')],
    ['Rounds played', rounds],
    ['Rounds watched', n('rounds_spectated')],
    ['Wins', `${n('outcome_winner')} (${pct})`],
    ['Best win streak', n('best_streak')],
    ['Highest death dice', DEATH_DICE[n('highest_death_die')] || '-'],
    ['Losses', n('outcome_sip_drink')],
    ['Ties', n('outcome_tie')],
    ['Finished drinks', n('outcome_finish_drink')],
    ['Dual wields', n('outcome_dual_wield')],
    ['Showers', n('outcome_shower')],
    ['Head on table', n('outcome_head_on_table')],
    ['Wish purchases', n('outcome_wish_purchase')],
    ['Pool jumps', n('outcome_pool')],
    ['Cockring hands', n('outcome_cockring_hands')],
    ["Didn't lose", n('outcome_dont_lose')],
  ];
}

/** The achievements, and how far along you are with each. */
export function achievementList(achievements) {
  const row = (a) => `<li class="${a.have >= a.need ? 'got' : ''}"><b>${esc(a.title)}</b><span class="prog">${a.have}/${a.need}</span><br>${esc(a.how)}</li>`;
  return `<ul class="unlock">${achievements.map(row).join('')}</ul>`;
}

/** progress(): asks the game server for your { counts, achievements }. */
export async function statsPanel(progress) {
  modal('<h2>Your stats</h2><p class="small" id="stLoading">Loading...</p><div id="stBody"></div>');
  let got = null;
  try { got = await progress(); } catch { /* shown below */ }
  const rows = statRows(got?.counts);
  const body = $('#stBody');
  if (!body) return;   // closed while loading
  $('#stLoading').remove();
  body.innerHTML = rows
    ? `<table class="stats"><tbody>${rows.map(([k, v]) => `<tr><td>${esc(k)}</td><td>${esc(String(v))}</td></tr>`).join('')}</tbody></table>
       <p class="small">Every round you've played logged in, with at least 2 players.</p>
       <h3>Achievements</h3>${achievementList(got.achievements || [])}`
    : '<p>Your stats couldn\'t be loaded. Try again in a bit.</p>';
}

/** The Server choice for accounts that may switch (the app's `servers`), or '' for everyone else. */
export function serverChoice(servers) {
  if (!servers?.choices?.length) return '';
  const buttons = servers.choices.map((s) =>
    `<button data-server="${esc(s.name)}" aria-pressed="${s.name === servers.current}">${esc(s.label)}</button>`).join('');
  return `<div class="server"><span>Server</span><div class="tabs">${buttons}</div></div>`;
}

/** Logging out, and what Google Play wants reachable in the app. The policy opens in the phone's browser. */
function accountPanel(host, email, onDelete) {
  modal(`<h2>Account</h2><p class="email">${esc(email)}</p>
    <div class="btnrow"><button class="btn alt" id="bLogOut">Log out</button></div>
    <div class="links"><a href="${DOCS}/privacy-policy.md">Privacy policy</a><button id="bDelete">Delete account</button></div>`);
  $('#bLogOut').onclick = () => host.logOut().catch(() => {});
  $('#bDelete').onclick = () => deletePanel(host, email, onDelete);
}

/** onDelete(): asks the game server to delete your account. */
function deletePanel(host, email, onDelete) {
  modal(`<h2>Delete account</h2><p class="email">${esc(email)}</p>
    <p>Your login, stats and unlocks will be deleted within a day, and your name removed from past games. This can't be undone.</p>
    <p class="err" id="delErr" role="alert"></p>
    <div class="btnrow"><button class="btn" id="bDeleteSure">Delete account</button><button class="btn alt" data-close>Cancel</button></div>`);
  const sure = $('#bDeleteSure'), err = $('#delErr');
  sure.onclick = async () => {
    sure.disabled = true; err.textContent = '';
    try { await onDelete(); } catch (e) { err.textContent = e.message; sure.disabled = false; return; }
    host.logOut().catch(() => {});
  };
}

/** The "logged in as" box on the lobby card. Unlocks moves into it, next to your stats. */
export async function showAccount(host, progress, onDelete) {
  const box = $('#acctBox');
  const account = await host.account();
  if (!account?.email) return;
  box.innerHTML = `<div class="who"><b>${esc(account.email)}</b><button id="bAccount">Account</button></div>
    <div class="acts"><button class="btn alt" id="bStats">Stats</button></div>
    ${serverChoice(account.servers)}`;
  box.hidden = false;
  $('#bStats').after($('#bLook'));
  $('#lookRow').hidden = true;
  $('#bStats').onclick = () => statsPanel(progress);
  $('#bAccount').onclick = () => accountPanel(host, account.email, onDelete);
  for (const b of box.querySelectorAll('[data-server]')) {
    b.onclick = () => { if (b.getAttribute('aria-pressed') !== 'true') host.useServer(b.dataset.server).catch(() => {}); };
  }
}
