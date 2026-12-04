import { api, ApiError, onUnauthorized, type Registry } from './api';

export type Toast = { id: number; kind: 'success' | 'error' | 'info'; msg: string };
export const toasts = $state<{ list: Toast[] }>({ list: [] });
let tid = 0;
export function notify(kind: Toast['kind'], msg: string) {
  const id = ++tid;
  toasts.list.push({ id, kind, msg });
  setTimeout(() => { toasts.list = toasts.list.filter((t) => t.id !== id); }, 4500);
}
export const errMsg = (e: unknown) => (e instanceof Error ? e.message : String(e));
export const fail = (e: unknown) => notify('error', errMsg(e));

/** Run an async action with notifications. Returns result or undefined on failure. */
export async function act<T>(fn: () => Promise<T>, ok?: string): Promise<T | undefined> {
  try { const r = await fn(); if (ok) notify('success', ok); return r; } catch (e) { fail(e); return undefined; }
}

/** Reactive loader: state with loading/error/data. */
export function loader<T>(fn: () => Promise<T>, initial: T) {
  const s = $state({ data: initial, loading: false, error: '' as string, missing: false });
  async function reload() {
    s.loading = true; s.error = ''; s.missing = false;
    try { s.data = await fn(); } catch (e) {
      s.error = errMsg(e); s.missing = e instanceof ApiError && e.missing;
    } finally { s.loading = false; }
  }
  reload();
  return { s, reload };
}

export const session = $state<{ user: any; ready: boolean; registry: Registry }>({
  user: null, ready: false, registry: { nav: [], pages: [], widgets: [] }
});

export function can(perm?: string) {
  if (!perm) return true;
  const u = session.user;
  if (!u) return false;
  const roles: string[] = (u.roles || []).map((r: any) => (typeof r === 'string' ? r : r.name));
  if (roles.includes('admin') || roles.includes('super_admin')) return true;
  const perms: string[] = u.permissions || [];
  return perms.includes(perm) || perms.includes('*');
}

export async function loadRegistry() {
  try { session.registry = await api.registry(); } catch { session.registry = { nav: [], pages: [], widgets: [] }; }
}

export async function boot() {
  try {
    const d = await api.auth.me();
    session.user = d?.user ?? d?.data ?? d;
    if (session.user && !session.user.email && !session.user.id) session.user = null;
  } catch { session.user = null; }
  if (session.user) await loadRegistry();
  session.ready = true;
}
export async function login(email: string, password: string) {
  await api.auth.login(email, password);
  await boot();
  if (!session.user) throw new Error('Login succeeded but session could not be loaded');
}
export async function logout() {
  try { await api.auth.logout(); } catch { /* ignore */ }
  session.user = null;
}
onUnauthorized(() => { if (session.ready && session.user) session.user = null; });

// Hash router
export const route = $state({ path: '/', query: new URLSearchParams() });
function parse() {
  const h = location.hash.replace(/^#/, '') || '/';
  const [p, q] = h.split('?');
  route.path = p.startsWith('/') ? p : '/' + p;
  route.query = new URLSearchParams(q || '');
}
if (typeof window !== 'undefined') { window.addEventListener('hashchange', parse); parse(); }
export const go = (p: string) => { location.hash = p; };
