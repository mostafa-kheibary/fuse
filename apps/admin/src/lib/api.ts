// Typed client for the Fuse REST API (crates/cms-core/src/api, cms-plugins/src/server.rs, cms-themes/src/api.rs).
export class ApiError extends Error {
  status: number;
  body: unknown;
  constructor(status: number, message: string, body?: unknown) {
    super(message);
    this.status = status;
    this.body = body;
  }
  /** The endpoint does not exist on this server. */
  get missing() { return this.status === 404 || this.status === 405 || this.status === 501; }
  get forbidden() { return this.status === 403; }
}

export type Json = any;
export interface Paged<T> { items: T[]; total: number }

export interface User { id: string; email: string; display_name?: string; roles: string[]; active: boolean; created_at?: string }
export interface Me { id: string; email: string; display_name?: string; roles: string[]; permissions: string[] }
export interface Role { id: string; name: string; description?: string; system?: boolean; permissions: string[] }
export interface Permission { id?: string; name: string; description?: string }
export interface FieldDef {
  name: string; label?: string; type: string; required?: boolean; options?: any[]; default?: any;
  fields?: Record<string, FieldDef> | FieldDef[]; help?: string; description?: string;
}
export interface ContentType { name: string; label?: string; fields: FieldDef[] | Record<string, FieldDef>; plugin_id?: string | null }
export interface Term { id: string; slug: string; name: string; description?: string; parent_id?: string | null; count?: number }
export type Status = 'draft' | 'scheduled' | 'published' | 'archived';
export interface ContentItem {
  id: string; content_type: string; slug: string; title: string; status: Status; excerpt?: string;
  data: Record<string, any>; seo: Record<string, any>; author_id?: string | null; author_name?: string | null;
  publish_at?: string | null; published_at?: string | null; created_at: string; updated_at: string;
  categories: Term[]; tags: Term[];
}
export interface Revision { revision: number; snapshot: Partial<ContentItem>; author_id?: string | null; created_at: string }
export interface Relation { id: string; kind: string; title: string; slug: string; content_type: string; status: Status }
export interface MediaItem { id: string; url: string; original_name: string; mime: string; size: number; alt: string; created_at?: string; storage_key?: string }
export interface PluginHealth { status: string; error_count: number; consecutive_errors: number; last_error?: string | null; last_error_at?: string | null; last_ok_at?: string | null }
export interface PluginInfo {
  id: string; name: string; version: string; description?: string; status: 'active' | 'inactive' | 'available';
  installed: boolean; active: boolean; dependencies: string[]; permissions: string[]; granted_permissions: string[];
  routes: number; jobs: number; health: PluginHealth;
}
export interface ThemeInfo { id: string; name: string; version: string; description?: string; author?: string; built: boolean; active: boolean; pages: string[] }
export interface ThemeInstallResult extends ThemeInfo { upgraded: boolean; build_log: string }
export interface AuditEntry { id: string; user_id?: string | null; user_email?: string | null; action: string; entity?: string; entity_id?: string | null; details?: any; created_at: string }
export interface Job { id: string; kind: string; plugin_id?: string | null; status: string; run_at?: string; attempts: number; max_attempts: number; last_error?: string | null; created_at: string; finished_at?: string | null }

export interface NavEntry { title: string; path: string; plugin?: string; icon?: string; group?: string; permission?: string; order?: number }
export interface PageEntry { id: string; title?: string; path: string; component?: string; entity?: string; plugin?: string; permission?: string }
export interface WidgetEntry { id: string; title?: string; component?: string; plugin?: string; source?: string; endpoint?: string; value?: any }
export interface SettingEntry { key: string; label?: string; type?: string; default?: any; options?: any[]; plugin: string; help?: string }
export interface Registry { nav: NavEntry[]; pages: PageEntry[]; widgets: WidgetEntry[]; settings: SettingEntry[] }

const BASE = '/api/v1';

export async function request<T = Json>(method: string, path: string, body?: unknown): Promise<T> {
  const isForm = typeof FormData !== 'undefined' && body instanceof FormData;
  const url = path.startsWith('/api/') ? path : BASE + path;
  let res: Response;
  try {
    res = await fetch(url, {
      method,
      credentials: 'same-origin',
      headers: body === undefined || isForm ? { Accept: 'application/json' } : { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: body === undefined ? undefined : isForm ? (body as FormData) : JSON.stringify(body)
    });
  } catch (e) {
    throw new ApiError(0, 'The server could not be reached. Check your connection and try again.');
  }
  const text = await res.text();
  let data: any = text;
  try { data = text ? JSON.parse(text) : null; } catch { /* keep text */ }
  if (!res.ok) {
    const raw = (data && typeof data === 'object' && (data.error?.message || data.error || data.message)) || res.statusText || 'Request failed';
    const msg = typeof raw === 'string' ? raw : JSON.stringify(raw);
    if (res.status === 401 && !path.startsWith('/auth/')) unauthorizedHandlers.forEach((h) => h());
    throw new ApiError(res.status, msg.charAt(0).toUpperCase() + msg.slice(1), data);
  }
  return data as T;
}

const unauthorizedHandlers = new Set<() => void>();
export function onUnauthorized(h: () => void) { unauthorizedHandlers.add(h); return () => unauthorizedHandlers.delete(h); }

/** Normalize list responses: array | {items|<key>: []} -> Paged */
export function toList<T = any>(d: any, key?: string): Paged<T> {
  if (Array.isArray(d)) return { items: d, total: d.length };
  if (d && typeof d === 'object') {
    for (const k of [key, 'items', 'data'].filter(Boolean) as string[]) {
      if (Array.isArray(d[k])) return { items: d[k], total: d.total ?? d[k].length };
    }
  }
  return { items: [], total: 0 };
}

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
/** POST a file as multipart/form-data (field `file`). */
const upload = <T = Json>(p: string, file: File) => { const f = new FormData(); f.append('file', file); return request<T>('POST', p, f); };
const enc = encodeURIComponent;

export interface ContentQuery { type: string; status?: string; q?: string; category?: string; tag?: string; order?: string; limit?: number; offset?: number }
export interface ContentBody {
  content_type?: string; title?: string; slug?: string; status?: Status; excerpt?: string; data?: Record<string, any>;
  seo?: Record<string, any>; publish_at?: string | null; category_ids?: string[]; tags?: string[];
}

export const api = {
  get, post, put, del,
  auth: {
    login: (email: string, password: string) => post('/auth/login', { email, password }),
    logout: () => post('/auth/logout'),
    me: () => get<Me>('/auth/me'),
    changePassword: (current_password: string, new_password: string) => post('/auth/password', { current_password, new_password })
  },
  users: {
    list: (q: { limit?: number; offset?: number } = {}) => get<User[]>('/users' + qs(q)),
    create: (b: { email: string; password: string; display_name?: string; roles?: string[] }) => post<User>('/users', b),
    update: (id: string, b: { email?: string; display_name?: string; active?: boolean; password?: string }) => put<User>('/users/' + id, b),
    setRoles: (id: string, roles: string[]) => put<User>('/users/' + id + '/roles', { roles }),
    remove: (id: string) => del('/users/' + id)
  },
  roles: {
    list: () => get<Role[]>('/roles'),
    create: (b: { name: string; description?: string; permissions: string[] }) => post('/roles', b),
    update: (id: string, b: { description?: string; permissions?: string[] }) => put('/roles/' + id, b),
    remove: (id: string) => del('/roles/' + id)
  },
  permissions: { list: () => get<Permission[]>('/permissions') },
  contentTypes: {
    list: () => get<ContentType[]>('/content-types'),
    create: (b: { name: string; label: string; fields: FieldDef[] }) => post('/content-types', b),
    update: (n: string, b: { label: string; fields: FieldDef[] }) => put('/content-types/' + enc(n), b),
    remove: (n: string) => del('/content-types/' + enc(n))
  },
  content: {
    list: (q: ContentQuery) => get('/content' + qs(q)).then((d) => toList<ContentItem>(d)),
    get: (id: string) => get<ContentItem>('/content/' + id),
    create: (b: ContentBody) => post<ContentItem>('/content', b),
    update: (id: string, b: ContentBody) => put<ContentItem>('/content/' + id, b),
    remove: (id: string) => del('/content/' + id),
    publish: (id: string) => post<ContentItem>('/content/' + id + '/publish'),
    unpublish: (id: string) => post<ContentItem>('/content/' + id + '/unpublish'),
    revisions: (id: string) => get<Revision[]>('/content/' + id + '/revisions'),
    restore: (id: string, rev: number) => post<ContentItem>('/content/' + id + '/revisions/' + rev + '/restore'),
    relationships: (id: string) => get<{ outgoing: Relation[]; incoming: Relation[] }>('/content/' + id + '/relationships'),
    setRelationships: (id: string, rels: { to_id: string; kind?: string }[]) => put<{ outgoing: Relation[]; incoming: Relation[] }>('/content/' + id + '/relationships', rels)
  },
  categories: {
    list: () => get<Term[]>('/categories'),
    create: (b: { name: string; slug?: string; description?: string; parent_id?: string | null }) => post<Term>('/categories', b),
    update: (id: string, b: { name: string; slug?: string; description?: string; parent_id?: string | null }) => put<Term>('/categories/' + id, b),
    remove: (id: string) => del('/categories/' + id)
  },
  tags: {
    list: () => get<Term[]>('/tags'),
    create: (b: { name: string; slug?: string }) => post<Term>('/tags', b),
    update: (id: string, b: { name: string; slug?: string }) => put<Term>('/tags/' + id, b),
    remove: (id: string) => del('/tags/' + id)
  },
  media: {
    list: (q: { mime?: string; limit?: number; offset?: number } = {}) => get<MediaItem[]>('/media' + qs(q)),
    upload: (file: File) => upload<MediaItem>('/media', file),
    update: (id: string, alt: string) => put<MediaItem>('/media/' + id, { alt }),
    remove: (id: string) => del('/media/' + id)
  },
  settings: {
    get: () => get<Record<string, any>>('/settings'),
    update: (b: Record<string, any>) => put<Record<string, any>>('/settings', b)
  },
  plugins: {
    list: () => get('/plugins').then((d) => toList<PluginInfo>(d, 'plugins').items),
    rescan: () => post('/plugins/rescan'),
    activate: (id: string, grant?: string[]) => post<PluginInfo>('/plugins/' + enc(id) + '/activate', grant ? { grant } : {}),
    deactivate: (id: string) => post<PluginInfo>('/plugins/' + enc(id) + '/deactivate'),
    install: (file: File) => upload<PluginInfo & { upgraded: boolean }>('/plugins/install', file),
    uninstall: (id: string, purge = false) => post('/plugins/' + enc(id) + '/uninstall' + qs({ purge: purge ? 1 : undefined }))
  },
  themes: {
    list: () => get<{ items: ThemeInfo[]; active: string | null; engine?: string }>('/themes'),
    activate: (id: string) => post('/themes/' + enc(id) + '/activate'),
    build: (id: string) => post<{ built: string; log: string }>('/themes/' + enc(id) + '/build'),
    install: (file: File) => upload<ThemeInstallResult>('/themes/install', file),
    remove: (id: string) => del('/themes/' + enc(id)),
    clearCache: () => post('/themes/cache/clear')
  },
  themeEditor: {
    fields: () => get<{ theme: string; pages: any[]; fields: any[] }>('/theme-editor/fields'),
    values: () => get<{ theme: string; values: Record<string, any>; published: Record<string, any>; draft: Record<string, any>; has_draft: boolean }>('/theme-editor/values'),
    saveDraft: (values: Record<string, any>) => put('/theme-editor/draft', { values }),
    discardDraft: () => del('/theme-editor/draft'),
    publish: (message = '') => post<{ published: boolean; revision: string }>('/theme-editor/publish', { message }),
    revisions: () => get('/theme-editor/revisions').then((d) => toList<{ id: string; message?: string; created_by?: string; created_at: string }>(d).items),
    restore: (id: string) => post('/theme-editor/revisions/' + id + '/restore')
  },
  audit: { list: (q: { limit?: number; offset?: number; action?: string } = {}) => get<AuditEntry[]>('/audit-logs' + qs(q)) },
  jobs: {
    list: (q: { limit?: number; offset?: number } = {}) => get<Job[]>('/jobs' + qs(q)),
    cancel: (id: string) => post('/jobs/' + id + '/cancel')
  },
  registry: () => get<any>('/admin/registry').then(normalizeRegistry)
};

export function normalizeRegistry(d: any): Registry {
  const r = d ?? {};
  const arr = (x: any): any[] => (Array.isArray(x) ? x : []);
  const nav = arr(r.navigation ?? r.nav).map((n: any) => ({ ...n, title: n.title ?? n.label ?? n.href, path: n.path ?? n.href ?? '/', plugin: n.plugin ?? n.plugin_id }));
  const pages = arr(r.pages).map((p: any) => ({ ...p, plugin: p.plugin ?? p.plugin_id ?? (p.component?.includes(':') ? p.component.split(':')[0] : undefined) }));
  const widgets = arr(r.widgets).map((w: any) => ({ ...w, plugin: w.plugin ?? w.plugin_id }));
  return { nav, pages, widgets, settings: arr(r.settings) };
}

/** Client handed to dynamically loaded plugin components (contract: docs/plugin-api.md). */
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
