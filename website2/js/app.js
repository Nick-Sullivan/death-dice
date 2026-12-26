// The Android app (flutter/) shows this page in a WebView, logged in. It adds a `DeathDiceApp` channel to the
// page: through it the page asks the app for your account, a fresh Cognito ID token (sent with setNickname,
// so the server attaches your account), your stats, the screen wake lock, logging out, and (developers only)
// which server the app points at. The app answers by
// calling window.ddApp.receive({ id, ok, data | error }). In a browser there's no channel and none of this
// happens: you play anonymously, as before.

const TIMEOUT_MS = 8000;

export class AppHost {
  constructor(win = globalThis) {
    this.channel = win.DeathDiceApp;
    this.waiting = new Map();
    this.next = 1;
    /** The Android back button: return true if the page handled it, false to let the app close. */
    this.onBack = () => false;
    if (this.channel) win.ddApp = { receive: (m) => this.receive(m), back: () => !!this.onBack() };
  }

  get inApp() { return !!this.channel; }

  /** Ask the app something; resolves with its answer's data. */
  ask(type, data) {
    if (!this.channel) return Promise.reject(new Error('Not in the app'));
    const id = this.next++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => { this.waiting.delete(id); reject(new Error(`The app didn't answer (${type})`)); }, TIMEOUT_MS);
      this.waiting.set(id, { resolve, reject, timer });
      this.channel.postMessage(JSON.stringify(data === undefined ? { id, type } : { id, type, data }));
    });
  }

  receive(m) {
    const w = this.waiting.get(m?.id);
    if (!w) return;
    this.waiting.delete(m.id); clearTimeout(w.timer);
    if (m.ok) w.resolve(m.data);
    else w.reject(new Error(m.error || 'The app could not do that'));
  }

  /** Your account ({ email, servers? }), or null outside the app or if it won't say. servers, only for
   *  accounts that may switch: { current, choices: [{ name, label }] }. Older apps never send it. */
  async account() {
    if (!this.inApp) return null;
    try { return (await this.ask('hello')) || null; } catch { return null; }
  }

  /** A fresh ID token, or undefined (outside the app, or the app couldn't get one: you play anonymously). */
  async token() {
    if (!this.inApp) return undefined;
    try { return (await this.ask('token'))?.idToken || undefined; } catch { return undefined; }
  }

  stats() { return this.ask('stats'); }
  logOut() { return this.ask('logout'); }
  /** Point the app at another server: it reloads there (that server's login, or its login screen). */
  useServer(name) { return this.ask('server', name); }
  /** Keep the screen on (WebViews don't support navigator.wakeLock). */
  wake(on) { if (this.inApp) this.ask('wake', !!on).catch(() => {}); }
}

/** setNickname's data: your name and look, plus your ID token when the app has logged you in. */
export async function nicknameData(host, nickname, look = {}) {
  const idToken = await host.token();
  return { nickname, ...look, ...(idToken ? { idToken } : {}) };
}

export const app = new AppHost();
