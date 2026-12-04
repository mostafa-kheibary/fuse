<script lang="ts">
  import { login, errMsg, setTitle } from '../lib/state.svelte';
  import Field from '../components/Field.svelte';
  import Icon from '../components/Icon.svelte';
  let email = $state(''); let password = $state(''); let busy = $state(false); let error = $state('');
  setTitle('Sign in');
  async function submit(e: SubmitEvent) {
    e.preventDefault(); busy = true; error = '';
    try { await login(email, password); } catch (err) {
      const m = errMsg(err);
      error = /invalid|unauthor|credential/i.test(m) ? 'That email and password do not match an account. Check both and try again.' : m;
    } finally { busy = false; }
  }
</script>
<main id="main" tabindex="-1" class="flex min-h-dvh items-center justify-center bg-side px-4 py-12">
  <div class="w-full max-w-[400px]">
    <div class="mb-6 flex items-center justify-center gap-2.5">
      <span class="avatar bg-accent text-on-accent">F</span>
      <span class="text-[18px] font-semibold tracking-[-0.01em]">Fuse</span>
    </div>
    <div class="card px-7 py-8">
      <h1 class="text-center text-[22px] font-bold tracking-[-0.02em]">Sign in</h1>
      <p class="mt-1 text-center text-muted">Enter your email and password to open the admin.</p>
      <form class="mt-7 space-y-4" onsubmit={submit} novalidate={false}>
        <Field label="Email">{#snippet children({ id })}<input {id} class="control" type="email" bind:value={email} required autocomplete="username" placeholder="you@example.com" aria-invalid={!!error} />{/snippet}</Field>
        <Field label="Password">{#snippet children({ id })}<input {id} class="control" type="password" bind:value={password} required autocomplete="current-password" aria-invalid={!!error} />{/snippet}</Field>
        {#if error}<p class="flex items-start gap-2 rounded-lg border border-danger/30 bg-danger/5 px-3 py-2.5 text-dense text-danger" role="alert"><Icon name="alert" class="mt-[2px]" />{error}</p>{/if}
        <button class="btn btn-primary mt-2 w-full !min-h-[40px]" disabled={busy}>{busy ? 'Signing in' : 'Sign in'}</button>
      </form>
    </div>
  </div>
</main>
