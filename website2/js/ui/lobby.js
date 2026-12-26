// The first screen: your name, then host a game or join one with its code. A tab closed mid-game can
// resume it from here.

import { $, esc } from './dom.js';
import { profile, saveProfile, nameProblem, cleanName } from '../profile.js';

export class Lobby {
  /** onHost(), onJoin(code), onResume(): called with your name checked and saved. */
  constructor({ onHost, onJoin, onResume }) {
    Object.assign(this, { onHost, onJoin, onResume });
    $('#nameIn').value = profile.name;
    $('#codeIn').addEventListener('input', (e) => { e.target.value = e.target.value.toUpperCase().replace(/[^A-Z]/g, ''); });
    $('#bHost').onclick = () => { if (this.takeName()) onHost(); };
    $('#joinForm').onsubmit = (e) => {
      e.preventDefault();
      const code = $('#codeIn').value.trim().toUpperCase();
      if (!this.takeName()) return;
      if (!/^[A-Z]{4}$/.test(code)) { this.error('Game codes are 4 letters.'); return; }
      onJoin(code);
    };
    const join = new URLSearchParams(location.search).get('join');
    if (join) $('#codeIn').value = join.toUpperCase().replace(/[^A-Z]/g, '').slice(0, 4);
  }

  /** resumable: { code } of a game a closed tab can go back to, or null. */
  show(err = '', resumable = null) {
    $('#lobby').hidden = false;
    this.busy(false); this.error(err);
    $('#resumeBox').innerHTML = resumable ? `<button class="btn alt" id="bResume">Resume your game ${esc(resumable.code)}</button>` : '';
    if (resumable) $('#bResume').onclick = () => { if (this.takeName()) this.onResume(); };
    if (!profile.name) $('#nameIn').focus();
    else if ($('#codeIn').value) $('#joinForm button').focus();
  }
  hide() { $('#lobby').hidden = true; }

  /** Waiting for the server: the dice roll in place of the card. text says what for, to screen readers. */
  busy(on, text = '') {
    for (const b of [$('#bHost'), $('#joinForm button'), $('#bResume')]) if (b) b.disabled = on;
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
