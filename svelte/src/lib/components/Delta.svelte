<script lang="ts">
  // Change since the period just before, which has the same length.
  let { now, prev, percent = false }: { now?: number; prev?: number; percent?: boolean } = $props();
  const diff = $derived((now ?? 0) - (prev ?? 0));
  // A percentage of zero makes no sense, so show the plain difference then.
  const text = $derived(
    percent && prev ? `${Math.abs((diff / prev) * 100).toFixed(1)}%` : String(Math.abs(diff)),
  );
</script>

{#if now === undefined}
  <span class="sk" style="width: 35%; height: 15px"></span>
{:else if prev !== undefined}
  {#if diff === 0}
    <span class="stat-s">Same as prev</span>
  {:else}
    <span class={['stat-s', diff > 0 ? 'up' : 'down']}>{diff > 0 ? '▲' : '▼'} {text} vs prev</span>
  {/if}
{/if}
