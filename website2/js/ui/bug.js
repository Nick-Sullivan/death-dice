// The Report bug panel.

import { $ } from './dom.js';
import { modal, closeLayer, toast } from './overlays.js';

/** picture: a promise of the page's picture (a data URL). onSend(message, picture): throws an Error to show
 *  if it couldn't be sent. */
export function bugPanel({ picture, onSend }) {
  modal(`<h2>Report bug</h2>
    <form id="bugForm"><div class="bugpic"><img id="bugPic" alt="The table, as it was when you tapped Report bug" hidden></div>
    <label class="fld">What's wrong?<textarea id="bugText" rows="4" maxlength="2000" required></textarea></label>
    <p class="err" id="bugErr" role="alert"></p>
    <div class="btnrow"><button class="btn" type="submit">Send</button></div></form>`);
  const form = $('#bugForm'), text = $('#bugText'), err = $('#bugErr'), send = form.querySelector('button'), img = $('#bugPic');
  picture.then((src) => { img.src = src; img.hidden = false; });
  form.onsubmit = async (e) => {
    e.preventDefault();
    const message = text.value.trim();
    if (!message) { text.value = ''; text.reportValidity(); return; }
    err.textContent = ''; send.disabled = true;
    try {
      await onSend(message, await picture);
      if (form.isConnected) closeLayer();   // (unless they closed it, or something else is open now)
      toast('<b>Bug reported.</b>');
    } catch (x) { console.error('report bug', x); err.textContent = "That didn't send. Try again."; send.disabled = false; }
  };
}
