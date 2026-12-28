// The Change name panel, mid-game. (In the lobby your name is just typed in.)

import { $, esc } from './dom.js';
import { modal, closeLayer } from './overlays.js';
import { profile, nameProblem, cleanName } from '../profile.js';

/** onSave(name): sends a valid new name, and throws an Error to show if it's refused.
 *  eleven: you're Mr Eleven, so nobody sees your own name for now. */
export function namePanel({ eleven, onSave }) {
  modal(`<h2>Change name</h2>
    <form id="nameForm"><label class="fld">Your name<input id="newName" maxlength="16" autocomplete="off" value="${esc(profile.name)}"></label>
    ${eleven ? '<p class="small">You are Mr Eleven. Your new name shows once you lose the title.</p>' : ''}
    <p class="err" id="nameErr" role="alert"></p>
    <div class="btnrow"><button class="btn" type="submit">Save</button></div></form>`);
  const form = $('#nameForm'), input = $('#newName'), err = $('#nameErr'), save = form.querySelector('button');
  input.focus(); input.select();
  form.onsubmit = async (e) => {
    e.preventDefault();
    const name = cleanName(input.value), problem = nameProblem(name);
    if (problem) { err.textContent = problem; return; }
    err.textContent = ''; save.disabled = true;
    try {
      await onSave(name);
      if (form.isConnected) closeLayer();   // (unless they closed it, or something else is open now)
    } catch (x) { err.textContent = x.message; save.disabled = false; }
  };
}
