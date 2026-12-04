<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { LoadState } from '../lib/state.svelte';
  import StateView from './StateView.svelte';
  // Wraps a loader(): first load shows the loading line, failures show the error with a retry,
  // 403 explains the missing permission, and an empty result shows the empty message and its next action.
  let { s, what, empty = false, emptyTitle = '', emptyBody = '', emptyAction, onretry, compact = false, children }: {
    s: LoadState<any>; what: string; empty?: boolean; emptyTitle?: string; emptyBody?: string; emptyAction?: Snippet;
    onretry?: () => void; compact?: boolean; children: Snippet;
  } = $props();
</script>
{#if s.error && s.status === 403}
  <StateView kind="forbidden" {compact} title="You do not have permission to see {what}." body="Ask an administrator to add the permission to one of your roles." />
{:else if s.error}
  <StateView kind="error" {compact} title="Could not load {what}." body={s.error} {onretry} />
{:else if !s.loaded}
  <StateView kind="loading" {compact} title="Loading {what}" />
{:else if empty}
  <StateView kind="empty" {compact} title={emptyTitle} body={emptyBody} action={emptyAction} />
{:else}
  {@render children()}
{/if}
