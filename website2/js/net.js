// The websocket to the game server, speaking the same protocol as website/ and the app.
//
// The secret session id is kept per tab (sessionStorage): a reload or a dropped connection comes back as
// the same player, and two tabs are two players. The last one is also kept in localStorage, so a tab that
// was closed can offer to resume its game (the server keeps a session for a minute after it drops).

const SESSION_KEY = 'dd2-session';
const LAST_KEY = 'dd2-last-session';
const HEARTBEAT_MS = 5 * 60e3;   // API Gateway closes a websocket after 10 minutes without traffic

export class ServerNet {
  constructor(url, { tab = globalThis.sessionStorage, storage = globalThis.localStorage, WebSocketImpl = globalThis.WebSocket } = {}) {
    Object.assign(this, { url, tab, storage, WebSocketImpl });
    this.ws = null; this.playerId = ''; this.handlers = {}; this.waiting = [];
    this.closed = false; this.attempt = 0; this.ready = null; this.beat = null;
  }

  on(event, fn) { (this.handlers[event] ||= []).push(fn); return this; }
  emit(event, ...args) { for (const fn of this.handlers[event] || []) fn(...args); }

  get sessionId() { try { return this.tab?.getItem(SESSION_KEY) || ''; } catch { return ''; } }
  set sessionId(id) {
    try {
      if (id) { this.tab?.setItem(SESSION_KEY, id); this.remember({ id }); }
      else { this.tab?.removeItem(SESSION_KEY); this.storage?.removeItem(LAST_KEY); }
    } catch { /* private mode */ }
  }

  /** The session this browser last played on: { id, code, at }, or null. */
  get last() { try { return JSON.parse(this.storage?.getItem(LAST_KEY) || 'null'); } catch { return null; } }
  remember({ id = this.sessionId, code } = {}) {
    const keep = this.last?.id === id ? this.last : {};
    try { this.storage?.setItem(LAST_KEY, JSON.stringify({ id, code: code ?? keep.code ?? '', at: Date.now() })); } catch { /* private mode */ }
  }
  /** This tab takes over the last session (a closed tab, reopened). */
  resume() {
    const id = this.last?.id;
    if (id) try { this.tab?.setItem(SESSION_KEY, id); } catch { /* private mode */ }
    return !!id;
  }

  get open() { return !!this.ws && this.ws.readyState === 1; }

  /** Opens the socket (if it isn't already) and resolves once the server has given us a session. */
  connect() {
    if (this.ready && this.ws && this.ws.readyState <= 1) return this.ready;
    this.closed = false;
    this.ready = new Promise((resolve, reject) => {
      const ws = new this.WebSocketImpl(this.url);
      this.ws = ws;
      const fail = () => reject(new Error('Could not reach the game server.'));
      ws.onopen = () => {
        this.emit('opened');
        const id = this.sessionId;
        this.raw(id ? { action: 'setSession', data: { sessionId: id } } : { action: 'getSession' });
      };
      ws.onmessage = (e) => {
        this.emit('received', e.data);
        let m;
        try { m = JSON.parse(e.data); } catch { return; }
        if (m.action === 'getSession' && m.data) {
          this.sessionId = m.data; this.playerId = m.playerId || '';
          this.attempt = 0; resolve(this.playerId);
        } else if (m.action === 'setSession' && m.error) {
          this.sessionId = ''; this.raw({ action: 'getSession' });   // it timed out: start a fresh one
        }
        this.deliver(m);
      };
      ws.onerror = fail;
      ws.onclose = (e) => {
        fail();
        this.emit('closed', e?.code);
        if (this.ws !== ws) return;
        clearInterval(this.beat); this.beat = null;
        for (const w of this.waiting.splice(0)) { clearTimeout(w.timer); w.reject(new Error('Lost the connection to the game server.')); }
        if (!this.closed) this.emit('lost');
      };
      clearInterval(this.beat);
      this.beat = setInterval(() => this.raw({ action: 'heartbeat' }), HEARTBEAT_MS);
    });
    return this.ready;
  }

  /** Reconnects after a drop, backing off up to 15 s between tries. Resolves false if closed meanwhile. */
  async reconnect() {
    while (!this.closed) {
      const wait = Math.min(500 * 2 ** this.attempt++, 15000);
      await new Promise((r) => setTimeout(r, wait));
      if (this.closed) return false;
      try { this.ready = null; await this.connect(); return true; } catch { /* try again */ }
    }
    return false;
  }

  raw(msg) {
    if (!this.open) return;
    const text = JSON.stringify(msg);
    this.ws.send(text); this.emit('sent', text);
  }
  send(action, data) { this.raw(data ? { action, data } : { action }); }

  /** Sends a request and waits for the server's reply of the given action (rejects with its error). */
  request(action, data, reply = action, ms = 10000) {
    return new Promise((resolve, reject) => {
      const w = { reply, resolve, reject };
      w.timer = setTimeout(() => { this.waiting = this.waiting.filter((x) => x !== w); reject(new Error('The game server did not answer. Try again.')); }, ms);
      this.waiting.push(w);
      this.send(action, data);
    });
  }

  deliver(m) {
    const w = this.waiting.find((x) => x.reply === m.action);
    if (w) {
      this.waiting = this.waiting.filter((x) => x !== w); clearTimeout(w.timer);
      if (m.error) w.reject(new Error(m.error)); else w.resolve(m);
    }
    this.emit('message', m);
  }

  /** Leaves for good: the session is destroyed, so the next visit starts fresh. */
  async leave() {
    this.closed = true;
    try { if (this.open) await this.request('destroySession', undefined, 'destroySession', 1500); } catch { /* going anyway */ }
    this.sessionId = '';
    this.close();
  }

  close() {
    this.closed = true;
    clearInterval(this.beat); this.beat = null;
    const ws = this.ws; this.ws = null; this.ready = null;
    try { ws?.close(1000, 'bye'); } catch { /* already closed */ }
  }
}
