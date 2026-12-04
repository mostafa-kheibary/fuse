import { h, table, openForm, makeModule, errMsg, money } from './_shared.js';

export const mount = makeModule(async (box, { api, notify }) => {
  const list = h('div');
  box.append(h('div', { class: 'bar' }, h('h2', { class: 'grow' }, 'Coupons'),
    h('button', { class: 'btn primary', onclick: () => edit() }, 'New coupon')), list);

  function edit(c) {
    const isNew = !c;
    const fields = [
      { name: 'code', label: 'Code', help: 'Case-insensitive; letters, digits, - and _' },
      { name: 'kind', label: 'Type', type: 'select', options: [{ value: 'percent', label: 'Percent off' }, { value: 'fixed', label: 'Fixed amount off' }] },
      { name: 'value', label: 'Value', type: 'number', help: 'Percent (0-100) or amount in cents for fixed coupons' },
      { name: 'min_subtotal', label: 'Minimum subtotal', type: 'money', help: 'Cart subtotal required (0 = none)' },
      { name: 'max_uses', label: 'Max uses', type: 'number', help: '0 = unlimited' },
      { name: 'active', label: 'Active', type: 'checkbox' },
    ];
    openForm({ title: isNew ? 'New coupon' : 'Edit coupon', fields,
      values: c ? { ...c, max_uses: c.max_uses || 0 } : { kind: 'percent', value: 10, active: true, min_subtotal: 0, max_uses: 0 },
      onSubmit: async (v) => {
        if (isNew) await api.post('/admin/coupons', v); else await api.put('/admin/coupons/' + c.id, v);
        notify('Coupon saved', 'success'); load();
      } });
  }
  async function load() {
    try {
      const { items } = await api.get('/admin/coupons');
      list.replaceChildren(table([
        { label: 'Code', render: (c) => h('b', {}, c.code) },
        { label: 'Discount', render: (c) => (c.kind === 'percent' ? c.value + '%' : money(c.value)) },
        { label: 'Min subtotal', render: (c) => (c.min_subtotal ? money(c.min_subtotal) : '-') },
        { label: 'Used', render: (c) => c.used_count + (c.max_uses ? ' / ' + c.max_uses : '') },
        { label: 'Active', render: (c) => (c.active ? 'Yes' : 'No') },
        { label: '', render: (c) => h('span', { class: 'bar', style: 'margin:0' },
          h('button', { class: 'btn', onclick: () => edit(c) }, 'Edit'),
          h('button', { class: 'btn danger', onclick: async () => {
            if (!confirm(`Delete coupon ${c.code}?`)) return;
            try { await api.delete('/admin/coupons/' + c.id); notify('Deleted', 'success'); load(); } catch (e) { notify(errMsg(e), 'error'); }
          } }, 'Delete')) },
      ], items, 'No coupons yet.'));
    } catch (e) { list.replaceChildren(h('p', { class: 'err' }, errMsg(e))); }
  }
  await load();
});
export default mount;
