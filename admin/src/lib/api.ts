// Typed API client over the endpoints in CONTRACT.md. Tolerant of response shape variations.
export class ApiError extends Error {
  status: number;
  body: unknown;
  constructor(status: number, message: string, body?: unknown) {
    super(message);
    this.status = status;
    this.body = body;
  }
  get missing() { return this.status === 404 || this.status === 405 || this.status === 501; }
}

export type Json = any;
export interface Paged<T> { items: T[]; total: number }

export interface User { id: string; email: string; name?: string; display_name?: string; roles?: string[]; permissions?: string[]; active?: boolean; is_active?: boolean; created_at?: string }
export interface Role { id?: string; name: string; description?: string; permissions?: string[] }
export interface Permission { name: string; description?: string }
export interface FieldDef { name: string; label?: string; type: string; required?: boolean; options?: any[]; default?: any; fields?: Record<string, FieldDef> | FieldDef[]; help?: string; description?: string }
export interface ContentType { id?: string; name: string; slug?: string; label?: string; fields: FieldDef[] | Record<string, FieldDef> }
export interface ContentItem { id: string; content_type?: string; type?: string; title?: string; slug?: string; status?: string; data?: Record<string, any>; fields?: Record<string, any>; created_at?: string; updated_at?: string; [k: string]: any }
export interface MediaItem { id: string; filename?: string; name?: string; url?: string; mime_type?: string; mime?: string; size?: number; alt?: string }
export interface PluginInfo { id: string; name?: string; version?: string; description?: string; status?: string; active?: boolean; enabled?: boolean; health?: any; settings_schema?: any; [k: string]: any }
export interface ThemeInfo { id: string; name?: string; version?: string; description?: string; active?: boolean; [k: string]: any }
export interface NavEntry { id?: string; title: string; path: string; icon?: string; order?: number; permission?: string; plugin_id?: string; section?: string }
export interface PageEntry { id: string; title?: string; path: string; component?: string; entity?: string; plugin_id?: string; permission?: string }
export interface WidgetEntry { id: string; title?: string; component?: string; plugin_id?: string; type?: string; value?: any; data?: any; endpoint?: string }
export interface Registry { nav: NavEntry[]; pages: PageEntry[]; widgets: WidgetEntry[]; entities?: any[] }

const BASE = '/api/v1';

export async function request<T = Json>(method: string, path: string, body?: unknown, opts: { raw?: boolean } = {}): Promise<T> {
  const isForm = typeof FormData !== 'undefined' && body instanceof FormData;
  const url = path.startsWith('/api/') || path.startsWith('/plugin') ? path : BASE + path;
  let res: Response;
  try {
    res = await fetch(url, {
      method,
      credentials: 'same-origin',
      headers: body === undefined || isForm ? { Accept: 'application/json' } : { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: body === undefined ? undefined : isForm ? (body as FormData) : JSON.stringify(body)
    });
  } catch (e) {
    throw new ApiError(0, 'Network error: ' + (e as Error).message);
  }
  const text = await res.text();
  let data: any = text;
  try { data = text ? JSON.parse(text) : null; } catch { /* keep text */ }
  if (!res.ok) {
    const msg = (data && (data.error?.message || data.error || data.message)) || res.statusText || 'Request failed';
    if (res.status === 401 && !path.startsWith('/auth/')) unauthorizedHandlers.forEach((h) => h());
    throw new ApiError(res.status, typeof msg === 'string' ? msg : JSON.stringify(msg), data);
  }
  return data as T;
}

const unauthorizedHandlers = new Set<() => void>();
export function onUnauthorized(h: () => void) { unauthorizedHandlers.add(h); return () => unauthorizedHandlers.delete(h); }

/** Normalize list responses: array | {items|data|results|<key>: []} -> Paged */
export function toList<T = any>(d: any, key?: string): Paged<T> {
  if (Array.isArray(d)) return { items: d, total: d.length };
  if (d && typeof d === 'object') {
    for (const k of [key, 'items', 'data', 'results', 'rows'].filter(Boolean) as string[]) {
      if (Array.isArray(d[k])) return { items: d[k], total: d.total ?? d.count ?? d[k].length };
    }
    if (d.data && typeof d.data === 'object') return toList(d.data, key);
  }
  return { items: [], total: 0 };
}
export const unwrap = <T = any>(d: any, key?: string): T => (d && typeof d === 'object' && !Array.isArray(d) && key && d[key] !== undefined ? d[key] : d && d.data !== undefined && !Array.isArray(d) && Object.keys(d).length <= 2 ? d.data : d);

export function qs(params: Record<string, any> = {}) {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null && v !== '') p.set(k, String(v));
  const s = p.toString();
  return s ? '?' + s : '';
}

export function fieldList(f: ContentType['fields'] | undefined): FieldDef[] {
  if (!f) return [];
  if (Array.isArray(f)) return f;
  return Object.entries(f).map(([name, d]) => ({ ...(d as FieldDef), name }));
}

const get = <T = Json>(p: string) => request<T>('GET', p);
const post = <T = Json>(p: string, b?: unknown) => request<T>('POST', p, b ?? {});
const put = <T = Json>(p: string, b?: unknown) => request<T>('PUT', p, b ?? {});
const del = <T = Json>(p: string) => request<T>('DELETE', p);

export const api = {
  get, post, put, del,
  patch: <T = Json>(p: string, b?: unknown) => request<T>('PATCH', p, b ?? {}),
  auth: {
    login: (email: string, password: string) => post('/auth/login', { email, password }),
    logout: () => post('/auth/logout'),
    me: () => get<any>('/auth/me'),
    register: (b: any) => post('/auth/register', b)
  },
  users: {
    list: (q: any = {}) => get('/users' + qs(q)).then((d) => toList<User>(d, 'users')),
    get: (id: string) => get<User>('/users/' + id),
    create: (b: any) => post('/users', b),
    update: (id: string, b: any) => put('/users/' + id, b),
    remove: (id: string) => del('/users/' + id)
  },
  roles: {
    list: () => get('/roles').then((d) => toList<Role>(d, 'roles')),
    create: (b: Role) => post('/roles', b),
    update: (name: string, b: Partial<Role>) => put('/roles/' + encodeURIComponent(name), b),
    remove: (name: string) => del('/roles/' + encodeURIComponent(name))
  },
  permissions: { list: () => get('/permissions').then((d) => toList<Permission | string>(d, 'permissions')) },
  contentTypes: {
    list: () => get('/content-types').then((d) => toList<ContentType>(d, 'content_types')),
    get: (n: string) => get<ContentType>('/content-types/' + n),
    create: (b: any) => post('/content-types', b),
    update: (n: string, b: any) => put('/content-types/' + n, b),
    remove: (n: string) => del('/content-types/' + n)
  },
  content: {
    list: (q: any = {}) => get('/content' + qs(q)).then((d) => toList<ContentItem>(d, 'content')),
    get: (id: string) => get<ContentItem>('/content/' + id),
    create: (b: any) => post<ContentItem>('/content', b),
    update: (id: string, b: any) => put<ContentItem>('/content/' + id, b),
    remove: (id: string) => del('/content/' + id),
    publish: (id: string) => post('/content/' + id + '/publish'),
    unpublish: (id: string) => post('/content/' + id + '/unpublish'),
    revisions: (id: string) => get('/content/' + id + '/revisions').then((d) => toList<any>(d, 'revisions')),
    restore: (id: string, rev: string) => post('/content/' + id + '/revisions/' + rev + '/restore')
  },
  categories: {
    list: () => get('/categories').then((d) => toList<any>(d, 'categories')),
    create: (b: any) => post('/categories', b),
    update: (id: string, b: any) => put('/categories/' + id, b),
    remove: (id: string) => del('/categories/' + id)
  },
  tags: {
    list: () => get('/tags').then((d) => toList<any>(d, 'tags')),
    create: (b: any) => post('/tags', b),
    update: (id: string, b: any) => put('/tags/' + id, b),
    remove: (id: string) => del('/tags/' + id)
  },
  media: {
    list: (q: any = {}) => get('/media' + qs(q)).then((d) => toList<MediaItem>(d, 'media')),
    upload: (file: File, alt?: string) => { const f = new FormData(); f.append('file', file); if (alt) f.append('alt', alt); return request<MediaItem>('POST', '/media', f); },
    update: (id: string, b: any) => put('/media/' + id, b),
    remove: (id: string) => del('/media/' + id)
  },
  settings: {
    get: () => get<Record<string, any>>('/settings'),
    update: (b: Record<string, any>) => put('/settings', b)
  },
  plugins: {
    list: () => get('/plugins').then((d) => toList<PluginInfo>(d, 'plugins')),
    activate: (id: string) => post('/plugins/' + id + '/activate'),
    deactivate: (id: string) => post('/plugins/' + id + '/deactivate'),
    health: (id: string) => get('/plugins/' + id + '/health'),
    settings: (id: string) => get('/plugins/' + id + '/settings'),
    saveSettings: (id: string, b: any) => put('/plugins/' + id + '/settings', b)
  },
  themes: {
    list: () => get('/themes').then((d) => toList<ThemeInfo>(d, 'themes')),
    activate: (id: string) => post('/themes/' + id + '/activate')
  },
  themeEditor: {
    fields: (theme?: string) => get('/theme-editor/fields' + qs({ theme })),
    values: (theme?: string) => get('/theme-editor/values' + qs({ theme })),
    saveDraft: (values: any, theme?: string) => put('/theme-editor/draft' + qs({ theme }), { values }),
    publish: (theme?: string) => post('/theme-editor/publish' + qs({ theme })),
    revisions: (theme?: string) => get('/theme-editor/revisions' + qs({ theme })).then((d) => toList<any>(d, 'revisions')),
    restore: (id: string, theme?: string) => post('/theme-editor/revisions/' + id + '/restore' + qs({ theme }))
  },
  audit: { list: (q: any = {}) => get('/audit-logs' + qs(q)).then((d) => toList<any>(d, 'logs')) },
  registry: () => get<any>('/admin/registry').then(normalizeRegistry)
};

export function normalizeRegistry(d: any): Registry {
  const r = d?.data ?? d ?? {};
  const arr = (x: any) => (Array.isArray(x) ? x : x && typeof x === 'object' ? Object.values(x) : []);
  const nav = arr(r.nav ?? r.navigation ?? r.menu).map((n: any) => ({ ...n, title: n.title ?? n.label, path: n.path ?? n.href }));
  return { nav, pages: arr(r.pages), widgets: arr(r.widgets), entities: arr(r.entities) };
}

/** Client handed to dynamically loaded plugin components. */
export interface PluginApiClient {
  pluginId: string;
  get: <T = Json>(path: string) => Promise<T>;
  post: <T = Json>(path: string, body?: unknown) => Promise<T>;
  put: <T = Json>(path: string, body?: unknown) => Promise<T>;
  del: <T = Json>(path: string) => Promise<T>;
  delete: <T = Json>(path: string) => Promise<T>;
  core: typeof api;
  notify: (kind: 'success' | 'error' | 'info', msg: string) => void;
  user: any;
  can: (perm: string) => boolean;
}

export function pluginPath(pluginId: string, path: string) {
  return path.startsWith('/api/') ? path : `/api/p/${pluginId}${path.startsWith('/') ? '' : '/'}${path}`;
}
