// Shared helpers for the Shop admin modules (plain ES module, no build step).
const CSS = `
.shp{font-size:14px;color:inherit}
.shp *{box-sizing:border-box}
.shp h2{font-size:18px;font-weight:600;margin:0}
.shp .bar{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin-bottom:12px}
.shp .grow{flex:1}
.shp table{width:100%;border-collapse:collapse}
.shp th,.shp td{text-align:left;padding:8px 10px;border-bottom:1px solid rgba(128,128,128,.25);vertical-align:middle}
.shp th{font-size:12px;text-transform:uppercase;letter-spacing:.04em;opacity:.65}
.shp .btn{border:1px solid rgba(128,128,128,.5);background:transparent;color:inherit;border-radius:6px;padding:5px 11px;cursor:pointer;font:inherit}
.shp .btn:hover{background:rgba(128,128,128,.15)}
.shp .btn.primary{background:#2563eb;border-color:#2563eb;color:#fff}
.shp .btn.danger{color:#dc2626;border-color:#dc2626}
.shp input,.shp select,.shp textarea{font:inherit;color:inherit;background:transparent;border:1px solid rgba(128,128,128,.5);border-radius:6px;padding:6px 8px;width:100%}
.shp .bar input,.shp .bar select{width:auto}
.shp .cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px;margin-bottom:16px}
.shp .stat{border:1px solid rgba(128,128,128,.3);border-radius:8px;padding:10px 12px}
.shp .stat b{display:block;font-size:22px}
.shp .stat span{font-size:12px;opacity:.65;text-transform:uppercase}
.shp .badge{display:inline-block;padding:1px 8px;border-radius:999px;font-size:12px;background:rgba(128,128,128,.2)}
.shp .badge.pending{background:#fef3c7;color:#92400e}.shp .badge.paid{background:#dbeafe;color:#1e40af}
.shp .badge.shipped{background:#dcfce7;color:#166534}.shp .badge.cancelled{background:#fee2e2;color:#991b1b}
.shp .muted{opacity:.65}.shp .thumb{width:36px;height:36px;object-fit:cover;border-radius:4px;background:rgba(128,128,128,.2)}
.shp .overlay{position:fixed;inset:0;background:rgba(0,0,0,.5);display:flex;align-items:flex-start;justify-content:center;overflow:auto;padding:30px 12px;z-index:1000}
.shp .modal{background:Canvas;color:CanvasText;border-radius:10px;padding:18px;width:100%;max-width:560px}
.shp .modal label{display:block;margin:10px 0 3px;font-size:12px;font-weight:600}
.shp .modal .check{display:flex;gap:8px;align-items:center}.shp .modal .check input{width:auto}
.shp .help{font-size:12px;opacity:.6;margin-top:2px}
.shp .err{color:#dc2626;margin-top:10px}
.shp .grid2{display:grid;grid-template-columns:1fr 1fr;gap:16px}
@media(max-width:700px){.shp .grid2{grid-template-columns:1fr}}
`;

export function h(tag, attrs, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on') && typeof v === 'function') el.addEventListener(k.slice(2), v);
    else if (k === 'class') el.className = v;
    else if (k === 'value') el.value = v;
    else if (k === 'checked') el.checked = !!v;
    else el.setAttribute(k, v === true ? '' : v);
  }
  for (const kid of kids.flat()) {
    if (kid == null || kid === false) continue;
    el.append(kid.nodeType ? kid : document.createTextNode(String(kid)));
  }
  return el;
}

export function root(el) {
  if (!document.getElementById('shp-css')) {
    const s = document.createElement('style'); s.id = 'shp-css'; s.textContent = CSS; document.head.append(s);
  }
  el.innerHTML = '';
  const box = h('div', { class: 'shp' });
  el.append(box);
  return box;
}

export function money(cents, currency = 'USD') {
  const n = (Number(cents) || 0) / 100;
  try { return new Intl.NumberFormat(undefined, { style: 'currency', currency }).format(n); }
  catch { return n.toFixed(2) + ' ' + currency; }
}
export const toCents = (s) => { const n = Math.round(parseFloat(String(s).replace(',', '.')) * 100); return Number.isFinite(n) ? n : 0; };
export const fromCents = (c) => (c == null ? '' : (c / 100).toFixed(2));
export const dt = (s) => (s ? new Date(s).toLocaleString() : '');
export const badge = (status) => h('span', { class: 'badge ' + status }, status);
export const errMsg = (e) => (e && (e.message || e.error?.message || e.error)) || 'Request failed';

export function table(columns, rows, empty = 'Nothing here yet.') {
  if (!rows.length) return h('p', { class: 'muted' }, empty);
  return h('table', {},
    h('thead', {}, h('tr', {}, columns.map((c) => h('th', {}, c.label)))),
    h('tbody', {}, rows.map((r) => h('tr', {}, columns.map((c) => h('td', {}, c.render ? c.render(r) : r[c.key] ?? ''))))));
}

/** Modal form. fields: {name,label,type:text|number|textarea|checkbox|select|money|url,options:[{value,label}],help,required}.
 *  onSubmit(values) may throw; the message is shown in the form. */
export function openForm({ title, fields, values = {}, submitLabel = 'Save', onSubmit }) {
  const inputs = {};
  const err = h('div', { class: 'err' });
  const body = fields.map((f) => {
    let input;
    const v = values[f.name];
    if (f.type === 'textarea') input = h('textarea', { rows: f.rows || 4 }, v ?? '');
    else if (f.type === 'checkbox') input = h('input', { type: 'checkbox', checked: !!v });
    else if (f.type === 'select') {
      input = h('select', {}, (f.options || []).map((o) => h('option', { value: o.value, selected: String(o.value) === String(v ?? '') }, o.label)));
    } else if (f.type === 'money') input = h('input', { type: 'number', step: '0.01', min: '0', value: fromCents(v) });
    else input = h('input', { type: f.type || 'text', value: v ?? '', min: f.type === 'number' ? '0' : null });
    inputs[f.name] = input;
    if (f.type === 'checkbox') return h('label', { class: 'check' }, input, f.label);
    return h('div', {}, h('label', {}, f.label), input, f.help && h('div', { class: 'help' }, f.help));
  });
  const overlay = h('div', { class: 'overlay' });
  const close = () => overlay.remove();
  const read = () => {
    const out = {};
    for (const f of fields) {
      const i = inputs[f.name];
      if (f.type === 'checkbox') out[f.name] = i.checked;
      else if (f.type === 'money') out[f.name] = toCents(i.value || '0');
      else if (f.type === 'number') out[f.name] = i.value === '' ? 0 : parseInt(i.value, 10);
      else out[f.name] = i.value;
    }
    return out;
  };
  const form = h('form', { onsubmit: async (e) => {
    e.preventDefault(); err.textContent = '';
    try { await onSubmit(read()); close(); } catch (ex) { err.textContent = errMsg(ex); }
  } },
    h('h2', {}, title), body, err,
    h('div', { class: 'bar', style: 'margin-top:14px;justify-content:flex-end' },
      h('button', { type: 'button', class: 'btn', onclick: close }, 'Cancel'),
      h('button', { type: 'submit', class: 'btn primary' }, submitLabel)));
  overlay.append(h('div', { class: 'modal' }, form));
  overlay.addEventListener('mousedown', (e) => { if (e.target === overlay) close(); });
  const host = document.querySelector('.shp') || document.body;
  host.append(overlay);
  return close;
}

export function pager(state, total, reload) {
  const pages = Math.max(1, Math.ceil(total / state.limit));
  const page = Math.floor(state.offset / state.limit) + 1;
  return h('div', { class: 'bar', style: 'margin-top:10px' },
    h('button', { class: 'btn', disabled: page <= 1, onclick: () => { state.offset -= state.limit; reload(); } }, 'Prev'),
    h('span', { class: 'muted' }, `Page ${page} / ${pages} (${total})`),
    h('button', { class: 'btn', disabled: page >= pages, onclick: () => { state.offset += state.limit; reload(); } }, 'Next'));
}

export function debounce(fn, ms = 300) { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; }

/** Build a standard module: setup(box, ctx) -> optional cleanup. */
export function makeModule(setup) {
  function mount(el, ctx = {}) {
    const box = root(el);
    let cleanup;
    let dead = false;
    const api = ctx.api;
    const notify = ctx.notify || api?.notify || ((m) => console.log(m));
    Promise.resolve(setup(box, { api, notify, ctx, alive: () => !dead })).then((c) => { cleanup = c; })
      .catch((e) => { box.append(h('p', { class: 'err' }, errMsg(e))); });
    return { destroy() { dead = true; try { cleanup && cleanup(); } catch {} el.innerHTML = ''; } };
  }
  return mount;
}
