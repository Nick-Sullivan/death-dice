// You, on this device: your name, your dice and mat, and whether sound and shake to roll are on. Kept in localStorage.
// (Achievements, and the skins and mats they unlock, come in a later batch: until then everyone can pick any
// of them but the secret one.)

import { SKINS } from './lib/dice3d.js';
import { MATS, matOf } from './lib/mats.js';

const KEY = 'dd2-profile';

export const pickableSkins = () => SKINS.filter((s) => !s.hidden);
export const pickableMats = () => MATS;

/** Names the server refuses, and that would pass for Mr Eleven. */
export function nameProblem(name) {
  const n = String(name || '').replace(/\s+/g, ' ').trim();
  if (n.length < 2) return 'Your name needs at least 2 letters.';
  if (/[<>]/.test(n)) return "Names can't have < or > in them.";
  if (/^mr\.?\s*(eleven|11)$/i.test(n.replace(/[_-]/g, ' ')) || /^mr(eleven|11)$/i.test(n)) return "Nice try. There's only one Mr Eleven, and you have to earn it.";
  return '';
}
export const cleanName = (name) => String(name || '').replace(/\s+/g, ' ').trim().slice(0, 16);

function load() {
  try { return JSON.parse(localStorage.getItem(KEY) || 'null') || {}; } catch { return {}; }
}

export const profile = (() => {
  const saved = load();
  const ok = (id) => pickableSkins().some((s) => s.id === id);
  const skins = Array.isArray(saved.skins) && saved.skins.length === 2 && saved.skins.every(ok) ? saved.skins : ['ivory', 'ivory'];
  return {
    name: typeof saved.name === 'string' ? saved.name : '',
    skins,
    mat: pickableMats().some((m) => m.id === saved.mat) ? saved.mat : matOf().id,
    sound: saved.sound !== false,
    shake: saved.shake !== false,
  };
})();

/** Your look, as setNickname and setLook send it. */
export const myLook = () => ({ skins: profile.skins, mat: profile.mat });

export function saveProfile() {
  try { localStorage.setItem(KEY, JSON.stringify(profile)); } catch { /* private mode */ }
}
