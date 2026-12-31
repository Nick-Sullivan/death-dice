// node --test (or: mise run website2:test)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { AppHost, nicknameData } from '../js/app.js';
import { serverChoice, statRows } from '../js/ui/account.js';

/** A window with the app's channel; `answer(msg)` decides each reply (undefined: never answers). */
function inApp(answer) {
  const win = { sent: [] };
  win.DeathDiceApp = {
    postMessage(text) {
      const msg = JSON.parse(text);
      win.sent.push(msg);
      const reply = answer(msg);
      if (reply) queueMicrotask(() => win.ddApp.receive({ id: msg.id, ...reply }));
    },
  };
  return win;
}

test('in a browser there is no app: no account, no token, and setNickname is just the name', async () => {
  const host = new AppHost({});
  assert.equal(host.inApp, false);
  assert.equal(await host.account(), null);
  assert.equal(await host.token(), undefined);
  assert.deepEqual(await nicknameData(host, 'Nick'), { nickname: 'Nick' });
  const look = { skins: ['ion', 'ivory'], mat: 'tide' };
  assert.deepEqual(await nicknameData(host, 'Nick', look), { nickname: 'Nick', ...look });
  await assert.rejects(host.logOut());
  host.wake(true);   // does nothing, and doesn't throw
});

test('in the app, setNickname carries the ID token the app hands over', async () => {
  const win = inApp((m) => (m.type === 'token' ? { ok: true, data: { idToken: 'jwt' } } : null));
  const host = new AppHost(win);
  assert.equal(host.inApp, true);
  assert.deepEqual(await nicknameData(host, 'Nick'), { nickname: 'Nick', idToken: 'jwt' });
  assert.deepEqual(win.sent, [{ id: 1, type: 'token' }]);
});

test('if the app cannot get a token you still play, anonymously', async () => {
  const host = new AppHost(inApp(() => ({ ok: false, error: 'expired' })));
  assert.deepEqual(await nicknameData(host, 'Nick'), { nickname: 'Nick' });
});

test('replies are matched to their requests by id, whatever order they come in', async () => {
  const win = inApp(() => null);
  const host = new AppHost(win);
  const a = host.account(), s = host.ask('token');
  win.ddApp.receive({ id: 2, ok: true, data: { idToken: 'jwt' } });
  win.ddApp.receive({ id: 1, ok: true, data: { email: 'a@b.c' } });
  win.ddApp.receive({ id: 99, ok: true, data: 'nobody asked' });
  assert.deepEqual(await a, { email: 'a@b.c' });
  assert.deepEqual(await s, { idToken: 'jwt' });
  assert.deepEqual(win.sent.map((m) => m.type), ['hello', 'token']);
});

test('the wake lock and logging out go to the app', async () => {
  const win = inApp(() => ({ ok: true }));
  const host = new AppHost(win);
  host.wake(true);
  await host.logOut();
  assert.deepEqual(win.sent, [{ id: 1, type: 'wake', data: true }, { id: 2, type: 'logout' }]);
});

test('the back button asks the page first', () => {
  const win = inApp(() => null);
  const host = new AppHost(win);
  assert.equal(win.ddApp.back(), false);
  host.onBack = () => true;
  assert.equal(win.ddApp.back(), true);
});

test('stats rows: missing counts are 0, and the win rate is wins over rounds played', () => {
  const rows = Object.fromEntries(statRows({ rounds_played: 8, outcome_winner: 2, dice_rolled: 30 }));
  assert.equal(rows.Rolls, 30);
  assert.equal(rows.Wins, '2 (25.0%)');
  assert.equal(rows.Showers, 0);
  assert.equal(Object.fromEntries(statRows({})).Wins, '0 (-)');
  assert.equal(rows['Highest death dice'], '-');
  const high = Object.fromEntries(statRows({ highest_death_die: 7, best_streak: 16 }));
  assert.deepEqual([high['Highest death dice'], high['Best win streak']], ['d%', 16]);
  assert.equal(statRows(null), null);
});

test('developers get a Server choice that asks the app to switch; everyone else gets nothing', async () => {
  assert.equal(serverChoice(undefined), '');
  const html = serverChoice({ current: 'stage', choices: [{ name: 'production', label: 'Production' }, { name: 'stage', label: 'Stage' }] });
  assert.match(html, /<span>Server<\/span>/);
  assert.match(html, /data-server="production" aria-pressed="false">Production</);
  assert.match(html, /data-server="stage" aria-pressed="true">Stage</);

  const win = inApp((m) => (m.type === 'server' ? { ok: true } : null));
  await new AppHost(win).useServer('stage');
  assert.deepEqual(win.sent, [{ id: 1, type: 'server', data: 'stage' }]);
});
