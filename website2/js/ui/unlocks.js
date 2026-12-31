// The Unlocks panel: a skin for each of your two dice, and the mat your area is laid with. Achievements unlock
// them (the list, and how far along you are, comes from the server); tapping a locked one says how.

import { $, $$, esc } from './dom.js';
import { modal } from './overlays.js';
import { SKINS, skinOf, skinSwatch } from '../lib/dice3d.js';
import { MATS, matSwatch } from '../lib/mats.js';
import { app } from '../app.js';
import { profile, saveProfile } from '../profile.js';

const TABS = [['0', 'Die 1'], ['1', 'Die 2'], ['mat', 'Mat']];
const PADLOCK = '<svg class="lk" viewBox="0 0 9 10" width="18" height="20" shape-rendering="crispEdges" aria-hidden="true"><path d="M2 0h5v1h1v3h1v6H0V4h1V1h1z" fill="#000"/><path d="M3 1h3v1h1v2H6V2H3v2H2V2h1z" fill="#f6efdc"/><path d="M1 5h7v4H1z" fill="#e2b65b"/><path d="M4 6h1v2H4z" fill="#000"/></svg>';

/** What the Unlocks buttons say (HTML): padlocked in a browser, where nothing can be earned. */
export const unlocksLabel = (inApp = app.inApp) => `${inApp ? '' : PADLOCK}Unlocks`;

/** The looks to show: { look, open, by (its achievement) }. One the server has no achievement for is left out:
 *  it's a secret, or can't be earned yet. */
export function choices(looks, achievements) {
  const byId = new Map(achievements.map((a) => [a.id, a]));
  return looks.filter((x) => !x.by || byId.has(x.by))
    .map((look) => { const by = byId.get(look.by); return { look, by, open: !by || by.have >= by.need }; });
}

/** What the info line says (HTML). */
export function about({ look, by, open }, loggedIn) {
  if (!by) return `<b>${esc(look.name)}</b><br>Everyone starts with this one.${loggedIn ? '' : '<br>Log in on the app to earn the rest.'}`;
  const count = loggedIn ? ` <span class="prog">${by.have}/${by.need}</span>` : '';
  return `<b>${esc(look.name)}</b><br>${esc(by.how)}${count}${open || loggedIn ? '' : '<br>Log in on the app to earn it.'}`;
}

/** Starters in place of anything picked that isn't unlocked (from before looks were locked, say). */
function dropLocked(achievements) {
  const open = (looks, id) => choices(looks, achievements).some((c) => c.open && c.look.id === id);
  profile.skins = profile.skins.map((id) => (open(SKINS, id) ? id : SKINS[0].id));
  if (!open(MATS, profile.mat)) profile.mat = MATS[0].id;
  saveProfile();
}

/** progress(): asks the server for { achievements, loggedIn }. onPick(): called after each pick, with the
 *  profile already changed. */
export async function unlocksPanel(progress, onPick) {
  modal(`<h2>Unlocks</h2>
    <div class="lookhead"><div class="lookprev" id="lookPrev"></div>
    <div class="tabs" role="tablist">${TABS.map(([k, name]) => `<button role="tab" data-tab="${k}">${name}</button>`).join('')}</div>
    <div class="lookinfo" id="lookInfo" aria-live="polite">Loading...</div></div>
    <div class="sw picks" id="lookGrid"></div>`);
  const grid = $('#lookGrid'), info = $('#lookInfo');

  let tab = '0', list = null, loggedIn = false;
  const picked = () => (tab === 'mat' ? profile.mat : profile.skins[+tab]);
  const find = (id) => list?.find((c) => c.look.id === id);
  const say = (c) => { if (c) info.innerHTML = about(c, loggedIn); };
  const mark = () => {
    $('#lookPrev').innerHTML = profile.skins.map((id) => skinSwatch(skinOf(id), 40)).join('') + matSwatch(profile.mat, 40);
    for (const b of $$('#lookGrid button')) b.setAttribute('aria-pressed', b.dataset.pick === picked());
  };
  let got = null;
  const show = (k) => {
    tab = k;
    for (const b of $$('.lookhead [data-tab]')) b.setAttribute('aria-selected', b.dataset.tab === tab);
    if (got) {
      list = choices(tab === 'mat' ? MATS : SKINS, got.achievements);
      const swatch = (x) => (tab === 'mat' ? matSwatch(x.id, 44) : skinSwatch(x, 38));
      grid.innerHTML = list.map(({ look, open }) =>
        `<button data-pick="${look.id}"${open ? '' : ` class="locked" aria-label="${esc(look.name)} (locked)"`}>${swatch(look)}<span class="nm">${esc(look.name)}</span>${open ? '' : PADLOCK}</button>`).join('');
      say(find(picked()));
    }
    mark();
  };
  $('.lookhead .tabs').onclick = (e) => { const b = e.target.closest('[data-tab]'); if (b) show(b.dataset.tab); };
  grid.onclick = (e) => {
    const b = e.target.closest('[data-pick]'), c = b && find(b.dataset.pick);
    if (!c) return;
    say(c);
    if (!c.open || c.look.id === picked()) return;
    if (tab === 'mat') profile.mat = c.look.id;
    else profile.skins = profile.skins.map((id, i) => (i === +tab ? c.look.id : id));
    mark();
    onPick();
  };
  show('0');
  try { got = await progress(); } catch { /* shown below */ }
  if (!grid.isConnected) return;   // closed while loading
  // (in the app you're always logged in: if the server says not, the app couldn't get a token this time)
  if (app.inApp && !got?.loggedIn) got = null;
  if (!got?.achievements) { info.textContent = "Your unlocks couldn't be loaded. Try again in a bit."; return; }
  loggedIn = !!got.loggedIn;
  dropLocked(got.achievements);
  show(tab);
}

/** The toast for an achievement just earned (HTML). */
export function earnedToast(a) {
  const skin = SKINS.find((s) => s.id === a.skin), mat = MATS.find((m) => m.id === a.mat);
  const got = skin ? `${skin.name} dice` : mat ? `${mat.name} mat` : '';
  return `<b>Achievement: ${esc(a.title)}</b>${got ? `<br>Unlocked the ${esc(got)}` : ''}`;
}
