// What just happened on this page, kept in memory for a bug report: every message to and from the server, the
// connection coming and going, and errors. Nothing leaves the phone unless you send a report.

const MAX_ENTRIES = 500, MAX_CHARS = 2e6;   // (a throw's frames are most of it)
/** Messages whose data would let someone else play as you, or upload as you. */
const SECRET = new Set(['getSession', 'setSession', 'reportBug']);

/** A websocket message (JSON) without its secrets. */
export function redact(text) {
  try {
    const m = JSON.parse(text);
    if (SECRET.has(m.action) && m.data !== undefined) m.data = '[hidden]';
    if (m.data?.idToken) m.data.idToken = '[hidden]';
    return m;
  } catch { return '[unreadable]'; }
}

const words = (x) => {
  if (x instanceof Error) return x.stack || String(x);
  if (typeof x === 'string') return x;
  try { return JSON.stringify(x) ?? String(x); } catch { return String(x); }
};

export class Log {
  constructor() { this.entries = []; this.chars = 0; }

  add(kind, text = '') {
    text = String(text);
    this.entries.push({ at: Date.now(), kind, text });
    this.chars += text.length;
    while (this.entries.length > MAX_ENTRIES || (this.chars > MAX_CHARS && this.entries.length > 1)) this.chars -= this.entries.shift().text.length;
  }

  /** Errors and warnings from anywhere on the page. */
  watchPage(win = window) {
    win.addEventListener('error', (e) => this.add('error', words(e.error || e.message)));
    win.addEventListener('unhandledrejection', (e) => this.add('error', words(e.reason)));
    for (const kind of ['error', 'warn']) {
      const before = win.console[kind];
      win.console[kind] = (...args) => { this.add(kind, args.map(words).join(' ')); before.apply(win.console, args); };
    }
  }

  watchNet(net) {
    net.on('sent', (text) => this.add('sent', text)).on('received', (text) => this.add('received', text));
    net.on('opened', () => this.add('opened')).on('closed', (code) => this.add('closed', code));
  }

  /** Oldest first: { at (ISO time), kind, and either text or a message }. */
  read() {
    return this.entries.map(({ at, kind, text }) => ({
      at: new Date(at).toISOString(), kind,
      ...(kind === 'sent' || kind === 'received' ? { message: redact(text) } : { text }),
    }));
  }
}
