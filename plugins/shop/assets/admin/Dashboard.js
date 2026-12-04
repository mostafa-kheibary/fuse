import { h, table, makeModule, errMsg, money, badge, dt, openForm } from './_shared.js';

export const mount = makeModule(async (box, { api, notify, ctx }) => {
  // Rendered inside a dashboard widget card -> compact mode (no settings form).
  const compact = !!ctx?.compact || !!box.closest?.('.card');
  const body = h('div');
  box.append(body);
  let s;
  try { s = await api.get('/admin/stats'); } catch (e) { body.append(h('p', { class: 'err' }, errMsg(e))); return; }
  const cur = s.currency;
  const stat = (label, value) => h('div', { class: 'stat' }, h('span', {}, label), h('b', {}, value));
  body.append(
    !compact && h('div', { class: 'bar' }, h('h2', { class: 'grow' }, 'Shop overview'),
      h('button', { class: 'btn', onclick: () => settings() }, 'Store settings')),
    h('div', { class: 'cards' },
      stat('Revenue', money(s.revenue, cur)), stat('Orders', s.orders_total),
      stat('Pending', s.orders_by_status.pending), stat('Avg order', money(s.average_order_value, cur)),
      !compact && stat('Products', `${s.active_products} / ${s.products}`)),
    h('h2', { style: 'margin:8px 0' }, 'Recent orders'),
    table([{ label: 'Order', key: 'number' }, { label: 'Customer', key: 'email' },
      { label: 'Total', render: (o) => money(o.total, o.currency) }, { label: 'Status', render: (o) => badge(o.status) },
      !compact && { label: 'Date', render: (o) => dt(o.created_at) }].filter(Boolean), s.recent_orders.slice(0, compact ? 4 : 8), 'No orders yet.'),
    !compact && h('div', { class: 'grid2', style: 'margin-top:16px' },
      h('div', {}, h('h2', { style: 'margin:8px 0' }, 'Top products'),
        table([{ label: 'Product', key: 'title' }, { label: 'Sold', key: 'qty' }, { label: 'Revenue', render: (p) => money(p.revenue, cur) }], s.top_products, 'No sales yet.')),
      h('div', {}, h('h2', { style: 'margin:8px 0' }, 'Low stock'),
        table([{ label: 'Product', key: 'title' }, { label: 'Stock', key: 'stock' }], s.low_stock, 'All stocked up.'))));

  async function settings() {
    let cfg;
    try { cfg = await api.get('/admin/settings'); } catch (e) { notify(errMsg(e), 'error'); return; }
    openForm({ title: 'Store settings', values: cfg, fields: [
      { name: 'store_name', label: 'Store name' },
      { name: 'currency', label: 'Currency (ISO code)' },
      { name: 'tax_rate', label: 'Tax rate (%)', type: 'text', help: 'e.g. 8.5' },
      { name: 'shipping_flat', label: 'Flat shipping', type: 'money' },
      { name: 'free_shipping_over', label: 'Free shipping over', type: 'money', help: '0 disables free shipping' },
    ], onSubmit: async (v) => { await api.put('/admin/settings', v); notify('Settings saved', 'success'); } });
  }
});
export default mount;
