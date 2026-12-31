// node --test (or: mise run website2:test)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Log, redact } from '../js/log.js';
import { sendReport } from '../js/bugs.js';
import { ServerNet } from '../js/net.js';

class FakeSocket {
  constructor() { this.readyState = 0; this.sent = []; FakeSocket.last = this; }
  send(text) { this.sent.push(JSON.parse(text)); }
  close() {}
}

test('the log has every message both ways, and none of the secrets in them', async () => {
  const net = new ServerNet('ws://x', { tab: null, storage: null, WebSocketImpl: FakeSocket }), log = new Log();
  log.watchNet(net);
  const connecting = net.connect(), ws = FakeSocket.last;
  ws.readyState = 1; ws.onopen();
  ws.onmessage({ data: JSON.stringify({ action: 'getSession', data: 'SECRET-session', playerId: 'me' }) });
  await connecting;
  net.send('setNickname', { nickname: 'Nick', idToken: 'SECRET-token' });
  net.send('setSession', { sessionId: 'SECRET-session' });
  ws.onmessage({ data: JSON.stringify({ action: 'gameState', data: { gameId: 'ABCD' } }) });
  ws.onmessage({ data: 'not json SECRET' });
  net.closed = true; ws.onclose({ code: 1006 });

  const read = log.read();
  assert.deepEqual(read.map((e) => e.kind), ['opened', 'sent', 'received', 'sent', 'sent', 'received', 'received', 'closed']);
  assert.equal(read[3].message.data.nickname, 'Nick');
  assert.equal(read[5].message.data.gameId, 'ABCD');
  assert.equal(read[7].text, '1006');
  assert.ok(!JSON.stringify(read).includes('SECRET'));
});

test("an upload URL isn't kept either", () => {
  assert.equal(redact('{"action":"reportBug","data":{"url":"https://signed"}}').data, '[hidden]');
});

test('the log keeps the newest, and stays small', () => {
  const log = new Log();
  for (let i = 0; i < 2000; i++) log.add('warn', `${i}`);
  assert.equal(log.read().length, 500);
  assert.equal(log.read().at(-1).text, '1999');
  for (let i = 0; i < 10; i++) log.add('warn', 'x'.repeat(5e5));
  assert.ok(log.chars <= 2e6);
});

test('errors on the page are logged, and still reach the console', () => {
  const heard = {}, printed = [];
  const win = { addEventListener: (type, fn) => { heard[type] = fn; }, console: { error: (...a) => printed.push(a), warn() {} } };
  const log = new Log();
  log.watchPage(win);
  heard.error({ error: new Error('boom') });
  heard.unhandledrejection({ reason: 'nope' });
  win.console.error('bad', { a: 1 });
  const texts = log.read().map((e) => e.text);
  assert.match(texts[0], /boom[^]*bugs\.test/);
  assert.deepEqual(texts.slice(1), ['nope', 'bad {"a":1}']);
  assert.deepEqual(printed, [['bad', { a: 1 }]]);
});

test('a report asks for a URL, saying its size, and is uploaded there', async () => {
  const asked = [], put = [];
  const net = { request: async (...a) => { asked.push(a); return { data: { url: 'https://up' } }; } };
  await sendReport(net, { message: 'it’s broken' }, async (url, o) => { put.push([url, o.method, await o.body.text()]); return { ok: true }; });
  assert.deepEqual(put, [['https://up', 'PUT', '{"message":"it’s broken"}']]);
  assert.deepEqual(asked, [['reportBug', { bytes: Buffer.byteLength(put[0][2]) }]]);
  await assert.rejects(sendReport(net, {}, async () => ({ ok: false, status: 403 })), /403/);
});
