// Things that appear over the table: the big result pop-up (one at a time, queued), toasts, and panels.

import { $, esc } from './dom.js';
import { RESULTS } from '../outcomes.js';

const queue = [];
let onClose = () => {};
/** Called whenever a pop-up or panel closes (the page re-renders its buttons). */
export function whenClosed(fn) { onClose = fn; }

export const announcing = () => !!$('#ann');

/** A result pop-up. who: whose result; extra: replaces the result's own advice; also: a line underneath. */
export function announce(outcome, who, extra, { also = '', ms = 2800 } = {}) {
  const r = RESULTS[outcome];
  if (!r) return;
  queue.push({ r, who, extra, also, ms });
  if (queue.length === 1) showNext();
}

function showNext() {
  const a = queue[0];
  if (!a) return;
  if ($('#mo')) { setTimeout(showNext, 600); return; }   // a panel is open: wait for it
  const text = a.extra ?? a.r[3];
  $('#layer').innerHTML = `<div class="ov" id="ann"><div class="call" style="background:${a.r[1]};color:${a.r[2]}">
    <p class="who">${esc(a.who)}</p><h2>${esc(a.r[0])}</h2>${text ? `<p>${esc(text)}</p>` : ''}${a.also ? `<p class="also">${esc(a.also)}</p>` : ''}</div></div>`;
  const done = () => {
    clearTimeout(timer);
    if (!$('#ann')) return;
    $('#layer').innerHTML = ''; queue.shift(); onClose(); showNext();
  };
  const timer = setTimeout(done, a.ms);
  $('#ann').onclick = done;
}

/** A short note (HTML) at the top of the screen. Ones that arrive together stack. */
export function toast(html) {
  let box = $('#toasts');
  if (!box) { box = document.createElement('div'); box.id = 'toasts'; document.body.appendChild(box); }
  const el = document.createElement('div');
  el.className = 'toast'; el.innerHTML = html;
  while (box.children.length >= 4) box.firstElementChild.remove();
  box.appendChild(el);
  setTimeout(() => el.remove(), 3600);
}

/** A panel (HTML) over the table, closed with its × or a tap outside it. */
export function modal(html) {
  $('#layer').innerHTML = `<div class="ov" id="mo"><div class="modal" role="dialog" aria-modal="true"><button class="x" data-close aria-label="Close">×</button>${html}</div></div>`;
  $('#mo').addEventListener('click', (e) => { if (e.target.id === 'mo' || e.target.closest('[data-close]')) closeLayer(); });
}

export function closeLayer() {
  if ($('#ann')) { $('#ann').click(); return; }
  $('#layer').innerHTML = ''; onClose();
}

/** Forget queued pop-ups (leaving a game). */
export function clearOverlays() { queue.length = 0; $('#layer').innerHTML = ''; $('#toasts')?.replaceChildren(); }
