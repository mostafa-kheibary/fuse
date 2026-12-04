// remote(name, params): data from the server-side provider when available
// (SSR + hydrated), otherwise fetched from /api/p/shop on the client.
import { cms } from "@cms/theme";
import { onMount } from "svelte";
import { clientFetch, providerTarget } from "./shop.js";

export function remote(name, params = {}) {
  const [target, tparams] = providerTarget(name, params);
  const initial = cms.data(target, tparams);
  const r = $state({ data: initial, loading: initial === null, error: null });
  onMount(() => {
    if (initial !== null) return;
    clientFetch(name, params)
      .then((d) => { r.data = d; })
      .catch((e) => { r.error = e; })
      .finally(() => { r.loading = false; });
  });
  return r;
}
