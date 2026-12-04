<script lang="ts">
  import { login, fail } from '../lib/state.svelte';
  let email = $state(''); let password = $state(''); let busy = $state(false);
  async function submit(e: Event) {
    e.preventDefault(); busy = true;
    try { await login(email, password); } catch (err) { fail(err); } finally { busy = false; }
  }
</script>
<div class="flex min-h-screen items-center justify-center">
  <form class="card w-80 space-y-3" onsubmit={submit}>
    <h1 class="text-xl font-bold">Fuse Admin</h1>
    <div><label class="label" for="em">Email</label><input id="em" class="input" type="email" bind:value={email} required autocomplete="username" /></div>
    <div><label class="label" for="pw">Password</label><input id="pw" class="input" type="password" bind:value={password} required autocomplete="current-password" /></div>
    <button class="btn btn-primary w-full justify-center" disabled={busy}>{busy ? 'Signing in…' : 'Sign in'}</button>
  </form>
</div>
