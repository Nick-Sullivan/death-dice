// The big screen's side panel (a TV or laptop showing everyone's table): how to join, and how everyone's doing.

import { $, esc } from './dom.js';
import { qrSvg, inviteLink, watchingLine } from './panels.js';

/** More than six players and the rows shrink, so everyone fits. rows: each player's { name, total ('' before they roll), note, win }, in the order of their areas. */
export function drawBigScreen({ game, rows, soundOn }) {
  const html = `<div class="join"><p>Join with your phone</p><b>${esc(game.code)}</b><div class="qr">${qrSvg(inviteLink(game.code))}</div></div>
    <div class="who" style="--k:${Math.max(0.5, Math.min(1, 6 / rows.length))}"><ol>${rows.map((r) => `<li class="${r.win ? 'win' : ''}"><span class="n">${esc(r.name)}</span><span class="t">${esc(r.total)}</span><span class="r">${esc(r.note)}</span></li>`).join('')}</ol>${watchingLine(game)}</div>
    <div class="acts"><button class="btn alt" id="bsSound">Sound: ${soundOn ? 'on' : 'off'}</button><button class="btn" id="bsLeave">Leave game</button></div>`;
  const side = $('#bigSide');
  if (side.dataset.html === html) return;   // (redrawing would take a button out from under a press)
  side.dataset.html = html; side.innerHTML = html;
}
