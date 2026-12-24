// What each outcome is called, its colours, and what it tells you to do. The names are the server's
// RollResultNote values (game-core models.rs).

/** [title, background, text colour, what to do] */
export const RESULTS = {
  WINNER: ['Winner', '#e2b65b', '#1b1b1b', 'Everyone else takes a sip.'],
  SIP_DRINK: ['Drink', '#c9686f', '#fff', 'Take a sip.'],
  TIE: ['Tie, all drink', '#c9686f', '#fff', 'The top score was tied, so nobody wins.'],
  THREE_WAY_TIE: ['Three-way tie', '#6f7480', '#fff', 'All three roll again.'],
  FINISH_DRINK: ['Finish your drink', '#c22a33', '#fff', 'Snake eyes, then a 1, 2 or 3. Bottoms up.'],
  POOL: ['Jump in a pool', '#2f6fd6', '#fff', 'Six 6s. Find the nearest large body of water.'],
  SHOWER: ['Go take a shower', '#2f6fd6', '#fff', 'Three 3s. Stop playing and go shower.'],
  DUAL_WIELD: ['Dual wield', '#f2d94e', '#1b1b1b', 'Four 2s. A drink in each hand until one is finished.'],
  HEAD_ON_TABLE: ['Head on the table', '#f2d94e', '#1b1b1b', 'Four 4s. Head down until your drink is done.'],
  WISH_PURCHASE: ['Buy from Wish.com', '#f2d94e', '#1b1b1b', 'Five 5s. Buy something on Wish and give it to Mr Eleven.'],
  UH_OH: ['Uh oh...', '#8a2be2', '#fff', ''],
  COCKRING_HANDS: ['Cockring hands', '#f57fdb', '#1b1b1b', 'Two or more of you on 8. Quantum cockring hands until your drink is finished.'],
  DONT_LOSE: ["Don't lose", '#e8dcc0', '#1b1b1b', 'Mr Eleven rolled 11 and so did you. No win, no drink.'],
};

/** Results big enough to stop the table: a pop-up for you, a stamp on the thrower's area for everyone else. */
export const BIG = new Set(['FINISH_DRINK', 'POOL', 'SHOWER', 'DUAL_WIELD', 'HEAD_ON_TABLE', 'WISH_PURCHASE', 'COCKRING_HANDS']);
/** Results that are decided by the throw itself, before the round ends. */
export const INSTANT = new Set(['FINISH_DRINK', 'POOL', 'SHOWER', 'DUAL_WIELD', 'HEAD_ON_TABLE', 'WISH_PURCHASE', 'UH_OH']);

export const label = (outcome) => RESULTS[outcome]?.[0] || outcome;

// Someone takes the title. Mr Eleven is eternal; the person is just passing through.
const ELEVEN_LINES = [
  (n) => `<b>${n}</b> is Mr Eleven. Always has been, always will be.`,
  (n) => `<b>${n}</b> and Mr Eleven have never been seen in the same room together...`,
  (n) => `Mr Eleven's name has never been <b>${n}</b>.`,
  (n) => `There was no <b>${n}</b>. There was only ever Mr Eleven.`,
  (n) => `Mr Eleven has returned, wearing <b>${n}</b> like a coat.`,
  (n) => `<b>${n}</b> didn't become Mr Eleven. Mr Eleven remembered being <b>${n}</b>.`,
  (n) => `Kings fall. Empires crumble. Mr Eleven simply moves into <b>${n}</b>.`,
  (n) => `The prophecy foretold it: <b>${n}</b> was Mr Eleven all along.`,
  (n) => `Do not call them <b>${n}</b>. That name means nothing now. Bow to Mr Eleven.`,
  (n) => `Mr Eleven is eternal. <b>${n}</b> is merely this week's vessel.`,
];
let lastEleven = -1;
/** escapedName must already be HTML-escaped. */
export function elevenLine(escapedName) {
  let i;
  do { i = Math.floor(Math.random() * ELEVEN_LINES.length); } while (i === lastEleven);
  lastEleven = i;
  return ELEVEN_LINES[i](escapedName);
}
