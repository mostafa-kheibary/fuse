import { h, table, openForm, makeModule, errMsg } from './_shared.js';

export const mount = makeModule(async (box, { api, notify }) => {
  const list = h('div');
  box.append(h('div', { class: 'bar' }, h('h2', { class: 'grow' }, 'Categories'),
    h('button', { class: 'btn primary', onclick: () => edit() }, 'New category')), list);

  const fields = [
    { name: 'name', label: 'Name' },
    { name: 'slug', label: 'Slug', help: 'Leave empty to generate from the name' },
    { name: 'description', label: 'Description', type: 'textarea', rows: 3 },
    { name: 'image', label: 'Image URL' },
    { name: 'position', label: 'Position', type: 'number' },
  ];
  function edit(c) {
    openForm({ title: c ? 'Edit category' : 'New category', fields, values: c || { position: 0 }, onSubmit: async (v) => {
      if (c) await api.put('/admin/categories/' + c.id, v); else await api.post('/admin/categories', v);
      notify('Category saved', 'success'); load();
    } });
  }
  async function load() {
    try {
      const { items } = await api.get('/admin/categories');
      list.replaceChildren(table([
        { label: 'Name', key: 'name' }, { label: 'Slug', key: 'slug' },
        { label: 'Products', key: 'product_count' }, { label: 'Position', key: 'position' },
        { label: '', render: (c) => h('span', { class: 'bar', style: 'margin:0' },
          h('button', { class: 'btn', onclick: () => edit(c) }, 'Edit'),
          h('button', { class: 'btn danger', onclick: async () => {
            if (!confirm(`Delete "${c.name}"? Its products become uncategorized.`)) return;
            try { await api.delete('/admin/categories/' + c.id); notify('Deleted', 'success'); load(); } catch (e) { notify(errMsg(e), 'error'); }
          } }, 'Delete')) },
      ], items, 'No categories yet.'));
    } catch (e) { list.replaceChildren(h('p', { class: 'err' }, errMsg(e))); }
  }
  await load();
});
export default mount;
