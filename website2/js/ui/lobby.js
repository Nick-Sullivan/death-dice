// The first screen: your name, then host a game or join one with its code. A tab closed mid-game can
// resume it from here.

import { $, esc } from './dom.js';
import { modal, closeLayer } from './overlays.js';
import { profile, saveProfile, nameProblem, cleanName } from '../profile.js';

const letters = (text) => text.toUpperCase().replace(/[^A-Z]/g, '').slice(0, 4);
const isCode = (code) => /^[A-Z]{4}$/.test(code);

export class Lobby {
  /** onHost(), onJoin(code), onResume(): called with your name checked and saved. */
  constructor({ onHost, onJoin, onResume }) {
    Object.assign(this, { onHost, onJoin, onResume });
    $('#nameIn').value = profile.name;
    $('#bHost').onclick = () => { if (this.takeName()) onHost(); };
    $('#bJoin').onclick = () => {
      if (!this.takeName()) return;
      if (this.invite) onJoin(this.invite);
      else this.askCode();
    };
    this.code = '';   // the last code typed, for another go at it
    const invite = letters(new URLSearchParams(location.search).get('join') || '');
    this.setInvite(isCode(invite) ? invite : '');
  }

  /** The game an invite link is for: Join goes straight there. '' for none, and Join asks for a code. */
  setInvite(code) {
    this.invite = code;
    $('#bJoin').textContent = code ? `Join ${code}` : 'Join a game';
  }

  askCode() {
    modal(`<h2>Join a game</h2>
      <form id="joinForm" class="joinrow">
        <input id="codeIn" maxlength="4" autocapitalize="characters" autocomplete="off" placeholder="CODE" aria-label="Game code" value="${esc(this.code)}">
        <button class="btn">Join</button>
      </form><p id="joinErr" class="err" role="alert"></p>`);
    const input = $('#codeIn');
    input.addEventListener('input', () => { input.value = letters(input.value); });
    $('#joinForm').onsubmit = (e) => {
      e.preventDefault();
      const code = letters(input.value);
      if (!isCode(code)) { $('#joinErr').textContent = 'Game codes are 4 letters.'; input.focus(); return; }
      this.code = code;
      closeLayer();
      this.onJoin(code);
    };
    input.focus(); input.select();
  }

  /** resumable: { code } of a game a closed tab can go back to, or null. */
  show(err = '', resumable = null) {
    $('#lobby').hidden = false;
    this.busy(false); this.error(err);
    $('#resumeBox').innerHTML = resumable ? `<button class="btn alt" id="bResume">Resume your game ${esc(resumable.code)}</button>` : '';
    if (resumable) $('#bResume').onclick = () => { if (this.takeName()) this.onResume(); };
    if (!profile.name) $('#nameIn').focus();
    else if (this.invite) $('#bJoin').focus();
  }
  /** Into a game: the code that got you here is done with. */
  hide() { $('#lobby').hidden = true; this.code = ''; this.setInvite(''); }

  /** Waiting for the server: the dice roll in place of the card. text says what for, to screen readers. */
  busy(on, text = '') {
    for (const b of [$('#bHost'), $('#bJoin'), $('#bResume')]) if (b) b.disabled = on;
    if (on) this.error('');
    $('#lobbyBusy').hidden = !on; $('#lobbyBusy').alt = text;
    $('#lobby .card').classList.toggle('busy', on);
  }
  error(text) { $('#lobbyErr').textContent = text; }

  takeName() {
    const name = cleanName($('#nameIn').value), problem = nameProblem(name);
    if (problem) { this.error(problem); $('#nameIn').focus(); return false; }
    profile.name = name; saveProfile();
    return true;
  }
}
