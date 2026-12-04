import { h, table, openForm, makeModule, errMsg, money, pager, debounce } from './_shared.js';

export const mount = makeModule(async (box, { api, notify }) => {
  const state = { q: '', limit: 20, offset: 0 };
  let cats = [];
  try { cats = (await api.get('/admin/categories')).items; } catch { /* no category permission */ }
  const list = h('div');
  const search = h('input', { type: 'search', placeholder: 'Search products', oninput: debounce(() => { state.q = search.value; state.offset = 0; load(); }) });
  box.append(h('div', { class: 'bar' }, h('h2', { class: 'grow' }, 'Products'), search,
    h('button', { class: 'btn primary', onclick: () => edit() }, 'New product')), list);

  function edit(p) {
    const fields = [
      { name: 'title', label: 'Title' },
      { name: 'slug', label: 'Slug', help: 'Leave empty to generate from the title' },
      { name: 'description', label: 'Description', type: 'textarea', rows: 5 },
      { name: 'price', label: 'Price', type: 'money' },
      { name: 'compare_at_price', label: 'Compare-at price', type: 'money', help: '0 = no strike-through price' },
      { name: 'sku', label: 'SKU' },
      { name: 'stock', label: 'Stock', type: 'number' },
      { name: 'category_id', label: 'Category', type: 'select', options: [{ value: '', label: '(none)' }, ...cats.map((c) => ({ value: c.id, label: c.name }))] },
      { name: 'images_text', label: 'Image URLs', type: 'textarea', rows: 4, help: 'One URL per line' },
      { name: 'featured', label: 'Featured', type: 'checkbox' },
      { name: 'active', label: 'Active (visible in shop)', type: 'checkbox' },
    ];
    const values = p ? { ...p, category_id: p.category_id || '', images_text: (p.images || []).join('\n') }
      : { price: 0, compare_at_price: 0, stock: 0, active: true, featured: false, category_id: '', images_text: '' };
    openForm({ title: p ? 'Edit product' : 'New product', fields, values, onSubmit: async (v) => {
      const { images_text, ...rest } = v;
      rest.images = images_text.split('\n').map((s) => s.trim()).filter(Boolean);
      if (p) await api.put('/admin/products/' + p.id, rest); else await api.post('/admin/products', rest);
      notify('Product saved', 'success'); load();
    } });
  }

  async function load() {
    try {
      const qs = new URLSearchParams({ limit: state.limit, offset: state.offset });
      if (state.q) qs.set('q', state.q);
      const res = await api.get('/admin/products?' + qs);
      list.replaceChildren(table([
        { label: '', render: (p) => (p.images?.[0] ? h('img', { class: 'thumb', src: p.images[0], alt: '' }) : h('div', { class: 'thumb' })) },
        { label: 'Title', render: (p) => h('span', {}, h('b', {}, p.title), h('div', { class: 'muted' }, p.slug)) },
        { label: 'Category', render: (p) => p.category?.name || '-' },
        { label: 'Price', render: (p) => money(p.price) },
        { label: 'Stock', render: (p) => h('span', { style: p.stock <= 5 ? 'color:#dc2626' : '' }, p.stock) },
        { label: 'Status', render: (p) => h('span', { class: 'badge' }, (p.active ? 'active' : 'hidden') + (p.featured ? ' * featured' : '')) },
        { label: '', render: (p) => h('span', { class: 'bar', style: 'margin:0' },
          h('button', { class: 'btn', onclick: () => edit(p) }, 'Edit'),
          h('button', { class: 'btn danger', onclick: async () => {
            if (!confirm(`Delete "${p.title}"?`)) return;
            try { await api.delete('/admin/products/' + p.id); notify('Deleted', 'success'); load(); } catch (e) { notify(errMsg(e), 'error'); }
          } }, 'Delete')) },
      ], res.items, 'No products found.'), pager(state, res.total, load));
    } catch (e) { list.replaceChildren(h('p', { class: 'err' }, errMsg(e))); }
  }
  await load();
});
export default mount;
