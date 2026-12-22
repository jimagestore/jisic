<script lang="ts">
  import type { Snippet } from 'svelte';
  let { label, children }: { label: string; children: Snippet } = $props();
  const id = $props.id();
</script>

<button type="button" class="info" aria-label={label} aria-describedby={id}
  >i<span class="tip" role="tooltip" {id}>{@render children()}</span></button
>
