<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  let { kind = 'info', children }: { kind?: 'info' | 'warn' | 'bad' | 'ok'; children: Snippet } =
    $props();
</script>

<div class="note n-{kind}" role={kind === 'bad' ? 'alert' : 'status'}>
  <Icon name={kind === 'ok' ? 'check' : 'info'} />
  <span style="min-width: 0; overflow-wrap: anywhere">{@render children()}</span>
</div>
