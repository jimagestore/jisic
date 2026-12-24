<script lang="ts">
  import type { AppMeta, Source } from '../api.ts';
  import RefreshButton from './RefreshButton.svelte';

  let { app, title, source }: {
    app: AppMeta;
    title: string;
    /** Without a source there is nothing to refresh. */
    source: Source | null;
  } = $props();
</script>

<svelte:head><title>{app.name} — {title} · Jisic</title></svelte:head>

<header>
  <div style="display: flex; flex-direction: column; gap: 4px">
    <span class="stat-l">{app.name}</span>
    <h1>{title}</h1>
  </div>
  {#if source}<RefreshButton {app} {source} />{/if}
</header>

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
</style>
