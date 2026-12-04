import { api, ApiError, onUnauthorized, type Me, type Registry } from './api';

// ------------------------------------------------------------------ toasts

export type ToastKind = 'success' | 'error' | 'info';
export type Toast = { id: number; kind: ToastKind; msg: string };
export const toasts = $state<{ list: Toast[] }>({ list: [] });
let tid = 0;
export function notify(kind: ToastKind, msg: string) {
  const id = ++tid;
  toasts.list.push({ id, kind, msg });
  // Errors stay until dismissed so they can be read; confirmations leave on their own.
  if (kind !== 'error') setTimeout(() => dismiss(id), 5000);
}
export function dismiss(id: number) { toasts.list = toasts.list.filter((t) => t.id !== id); }
export const errMsg = (e: unknown) => (e instanceof Error ? e.message : String(e));
export const fail = (e: unknown) => notify('error', errMsg(e));

/** Run an async action; toast `ok` on success, the server's message on failure. Returns undefined on failure. */
export async function act<T>(fn: () => Promise<T>, ok?: string): Promise<T | undefined> {
  try { const r = await fn(); if (ok) notify('success', ok); return r; } catch (e) { fail(e); return undefined; }
}

// ------------------------------------------------------------------ loader

export interface LoadState<T> { data: T; loading: boolean; loaded: boolean; error: string; status: number }
/** Reactive loader with loading / error / data. `reload()` re-runs the fetch. */
export function loader<T>(fn: () => Promise<T>, initial: T, opts: { lazy?: boolean } = {}) {
  const s = $state<LoadState<T>>({ data: initial, loading: false, loaded: false, error: '', status: 0 });
  let seq = 0;
  async function reload() {
    const n = ++seq;
    s.loading = true; s.error = ''; s.status = 0;
    try {
      const d = await fn();
      if (n === seq) { s.data = d; s.loaded = true; }
    } catch (e) {
      if (n === seq) { s.error = errMsg(e); s.status = e instanceof ApiError ? e.status : 0; }
    } finally { if (n === seq) s.loading = false; }
  }
  if (!opts.lazy) reload();
  return { s, reload };
}

// ------------------------------------------------------------------ session

export const session = $state<{ user: Me | null; ready: boolean; registry: Registry }>({
  user: null, ready: false, registry: { nav: [], pages: [], widgets: [], settings: [] }
});

/** Permission check against /auth/me. The server enforces the same rules; this only hides what would fail. */
export function can(perm?: string) {
  if (!perm) return true;
  const perms = session.user?.permissions ?? [];
  return perms.includes(perm) || perms.includes('*');
}

export async function loadRegistry() {
  try { session.registry = await api.registry(); } catch { session.registry = { nav: [], pages: [], widgets: [], settings: [] }; }
}

export async function boot() {
  try {
    const d: any = await api.auth.me();
    session.user = d?.user ?? d;
    if (session.user && !session.user.id) session.user = null;
  } catch { session.user = null; }
  if (session.user) await loadRegistry();
  session.ready = true;
}
export async function login(email: string, password: string) {
  await api.auth.login(email, password);
  await boot();
  if (!session.user) throw new Error('Signed in, but the session could not be loaded. Reload the page and try again.');
}
export async function logout() {
  try { await api.auth.logout(); } catch { /* the cookie is cleared either way */ }
  session.user = null;
  leaveGuard = null;
  go('/');
}
onUnauthorized(() => { if (session.ready && session.user) { session.user = null; notify('info', 'Your session ended. Sign in again to continue.'); } });

// ------------------------------------------------------------------ confirm dialog

export interface ConfirmOpts {
  title: string; body?: string; confirm: string; cancel?: string; danger?: boolean;
  /** Optional checkbox, e.g. "Also delete its data". Its value is returned as `checked`. */
  check?: string;
}
export const confirmState = $state<{ open: ConfirmOpts | null; resolve: ((v: { ok: boolean; checked: boolean }) => void) | null }>({ open: null, resolve: null });
export function ask(o: ConfirmOpts): Promise<{ ok: boolean; checked: boolean }> {
  return new Promise((resolve) => { confirmState.open = o; confirmState.resolve = resolve; });
}
export async function confirmAction(o: ConfirmOpts) { return (await ask(o)).ok; }

// ------------------------------------------------------------------ hash router with an unsaved-changes guard

export const route = $state({ path: '/', query: new URLSearchParams() });
let current = '';
let leaveGuard: (() => boolean) | null = null;
/** Register a function that returns true while the page has unsaved changes. Returns the unregister function. */
export function guardLeave(fn: () => boolean) {
  leaveGuard = fn;
  const onBeforeUnload = (e: BeforeUnloadEvent) => { if (leaveGuard?.()) e.preventDefault(); };
  window.addEventListener('beforeunload', onBeforeUnload);
  return () => { if (leaveGuard === fn) leaveGuard = null; window.removeEventListener('beforeunload', onBeforeUnload); };
}
function apply(h: string) {
  current = h;
  const [p, q] = (h.replace(/^#/, '') || '/').split('?');
  route.path = p.startsWith('/') ? p : '/' + p;
  route.query = new URLSearchParams(q || '');
}
async function onHash() {
  const next = location.hash;
  if (next === current) return;
  if (leaveGuard?.()) {
    history.replaceState(null, '', current || '#/');
    const ok = await confirmAction({ title: 'Leave without saving?', body: 'Your changes on this page have not been saved. If you leave now they are lost.', confirm: 'Leave page', cancel: 'Stay on page', danger: true });
    if (!ok) return;
    leaveGuard = null;
    location.hash = next;
    return;
  }
  apply(next);
}
if (typeof window !== 'undefined') { window.addEventListener('hashchange', onHash); apply(location.hash); }
export const go = (p: string) => { location.hash = p; };
/** Replace query parameters on the current route (used by list filters). */
export function setQuery(params: Record<string, string | number | undefined | null>) {
  const q = new URLSearchParams(route.query);
  for (const [k, v] of Object.entries(params)) { if (v === undefined || v === null || v === '') q.delete(k); else q.set(k, String(v)); }
  const s = q.toString();
  go(route.path + (s ? '?' + s : ''));
}

// ------------------------------------------------------------------ colour theme

export type ThemePref = 'system' | 'light' | 'dark';
const THEME_KEY = 'fuse-admin-theme';
function readPref(): ThemePref {
  try { const v = localStorage.getItem(THEME_KEY); return v === 'light' || v === 'dark' ? v : 'system'; } catch { return 'system'; }
}
export const theme = $state<{ pref: ThemePref }>({ pref: typeof window !== 'undefined' ? readPref() : 'system' });
const media = typeof window !== 'undefined' ? window.matchMedia('(prefers-color-scheme: dark)') : null;
function applyTheme() {
  const dark = theme.pref === 'dark' || (theme.pref === 'system' && !!media?.matches);
  document.documentElement.classList.toggle('dark', dark);
}
export function setTheme(p: ThemePref) {
  theme.pref = p;
  try { if (p === 'system') localStorage.removeItem(THEME_KEY); else localStorage.setItem(THEME_KEY, p); } catch { /* private mode */ }
  applyTheme();
}
media?.addEventListener('change', applyTheme);

// ------------------------------------------------------------------ helpers

export function setTitle(t: string) { document.title = t ? `${t} · Fuse admin` : 'Fuse admin'; }

const dtf = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });
const df = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' });
export function fmtDate(s?: string | null, withTime = true) {
  if (!s) return '';
  const d = new Date(s);
  return isNaN(+d) ? s : (withTime ? dtf : df).format(d);
}
export function fmtSize(n?: number) {
  if (!n && n !== 0) return '';
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toFixed(n < 10240 ? 1 : 0) + ' KB';
  return (n / 1024 / 1024).toFixed(1) + ' MB';
}
export const slugify = (s: string) => s.toLowerCase().normalize('NFKD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
export const plural = (n: number, one: string, many = one + 's') => `${n} ${n === 1 ? one : many}`;
