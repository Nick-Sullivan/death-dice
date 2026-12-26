// The Dice & mat panel: a skin for each of your two dice, and the mat your area is laid with.

import { $, $$, esc } from './dom.js';
import { modal } from './overlays.js';
import { skinOf, skinSwatch } from '../lib/dice3d.js';
import { matSwatch } from '../lib/mats.js';
import { profile, pickableSkins, pickableMats } from '../profile.js';

const TABS = [['0', 'Die 1'], ['1', 'Die 2'], ['mat', 'Mat']];

/** onPick(): called after each pick, with the profile already changed. */
export function lookPanel(onPick) {
  modal(`<h2>Dice &amp; mat</h2>
    <div class="lookhead"><div class="lookprev" id="lookPrev"></div>
    <div class="tabs" role="tablist">${TABS.map(([k, name]) => `<button role="tab" data-tab="${k}">${name}</button>`).join('')}</div></div>
    <div class="sw picks" id="lookGrid"></div>`);

  let tab = '0';
  const picked = () => (tab === 'mat' ? profile.mat : profile.skins[+tab]);
  const mark = () => {
    $('#lookPrev').innerHTML = profile.skins.map((id) => skinSwatch(skinOf(id), 40)).join('') + matSwatch(profile.mat, 40);
    for (const b of $$('#lookGrid button')) b.setAttribute('aria-pressed', b.dataset.pick === picked());
  };
  const show = (k) => {
    tab = k;
    for (const b of $$('.lookhead [data-tab]')) b.setAttribute('aria-selected', b.dataset.tab === tab);
    const swatch = (x) => (tab === 'mat' ? matSwatch(x.id, 44) : skinSwatch(x, 38));
    $('#lookGrid').innerHTML = (tab === 'mat' ? pickableMats() : pickableSkins())
      .map((x) => `<button data-pick="${x.id}">${swatch(x)}<span class="nm">${esc(x.name)}</span></button>`).join('');
    mark();
  };
  $('.lookhead .tabs').onclick = (e) => { const b = e.target.closest('[data-tab]'); if (b) show(b.dataset.tab); };
  $('#lookGrid').onclick = (e) => {
    const b = e.target.closest('[data-pick]');
    if (!b || b.dataset.pick === picked()) return;
    if (tab === 'mat') profile.mat = b.dataset.pick;
    else profile.skins = profile.skins.map((id, i) => (i === +tab ? b.dataset.pick : id));
    mark();
    onPick();
  };
  show('0');
}
