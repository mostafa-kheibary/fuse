import { h, table, makeModule, errMsg, money, dt, badge, pager, debounce } from './_shared.js';

const STATUSES = ['pending', 'paid', 'shipped', 'cancelled'];

export const mount = makeModule(async (box, { api, notify }) => {
  const state = { q: '', status: '', limit: 20, offset: 0 };
  const list = h('div');
  const detail = h('div');
  const search = h('input', { type: 'search', placeholder: 'Order number or email', oninput: debounce(() => { state.q = search.value; state.offset = 0; load(); }) });
  const filter = h('select', { onchange: () => { state.status = filter.value; state.offset = 0; load(); } },
    h('option', { value: '' }, 'All statuses'), STATUSES.map((s) => h('option', { value: s }, s)));
  box.append(h('div', { class: 'bar' }, h('h2', { class: 'grow' }, 'Orders'), search, filter), detail, list);

  async function show(id) {
    try {
      const o = await api.get('/admin/orders/' + id);
      const sel = h('select', {}, STATUSES.map((s) => h('option', { value: s, selected: s === o.status }, s)));
      if (o.status === 'cancelled') sel.disabled = true;
      const a = o.address || {};
      detail.replaceChildren(h('div', { class: 'stat', style: 'margin-bottom:14px' },
        h('div', { class: 'bar' }, h('h2', { class: 'grow' }, 'Order ' + o.number), badge(o.status),
          h('button', { class: 'btn', onclick: () => detail.replaceChildren() }, 'Close')),
        h('div', { class: 'grid2' },
          h('div', {}, h('b', {}, o.name), h('div', {}, o.email),
            h('div', { class: 'muted' }, [a.line1, a.line2, a.city, a.state, a.postal_code, a.country].filter(Boolean).join(', ')),
            a.phone && h('div', { class: 'muted' }, a.phone),
            o.notes && h('p', {}, 'Notes: ' + o.notes), h('div', { class: 'muted' }, dt(o.created_at))),
          h('div', {}, h('div', {}, 'Subtotal: ' + money(o.subtotal, o.currency)),
            o.discount ? h('div', {}, `Discount${o.coupon_code ? ' (' + o.coupon_code + ')' : ''}: -` + money(o.discount, o.currency)) : null,
            h('div', {}, 'Shipping: ' + money(o.shipping, o.currency)), h('div', {}, 'Tax: ' + money(o.tax, o.currency)),
            h('div', {}, h('b', {}, 'Total: ' + money(o.total, o.currency))))),
        table([{ label: 'Item', key: 'title' }, { label: 'Price', render: (i) => money(i.price, o.currency) },
          { label: 'Qty', key: 'qty' }, { label: 'Total', render: (i) => money(i.line_total, o.currency) }], o.items || []),
        h('div', { class: 'bar', style: 'margin-top:12px' }, h('span', {}, 'Status:'), sel,
          h('button', { class: 'btn primary', disabled: o.status === 'cancelled', onclick: async () => {
            if (sel.value === 'cancelled' && !confirm('Cancel this order and restock items? This cannot be undone.')) return;
            try { await api.put('/admin/orders/' + o.id + '/status', { status: sel.value }); notify('Status updated', 'success'); show(o.id); load(); }
            catch (e) { notify(errMsg(e), 'error'); }
          } }, 'Update status'))));
    } catch (e) { notify(errMsg(e), 'error'); }
  }

  async function load() {
    try {
      const qs = new URLSearchParams({ limit: state.limit, offset: state.offset });
      if (state.q) qs.set('q', state.q);
      if (state.status) qs.set('status', state.status);
      const res = await api.get('/admin/orders?' + qs);
      list.replaceChildren(table([
        { label: 'Order', render: (o) => h('a', { href: '#', onclick: (e) => { e.preventDefault(); show(o.id); } }, o.number) },
        { label: 'Customer', render: (o) => h('span', {}, o.name, h('div', { class: 'muted' }, o.email)) },
        { label: 'Total', render: (o) => money(o.total, o.currency) },
        { label: 'Status', render: (o) => badge(o.status) },
        { label: 'Date', render: (o) => dt(o.created_at) },
      ], res.items, 'No orders found.'), pager(state, res.total, load));
    } catch (e) { list.replaceChildren(h('p', { class: 'err' }, errMsg(e))); }
  }
  await load();
});
export default mount;
