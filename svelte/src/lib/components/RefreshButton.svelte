<script lang="ts">
  import type { AppMeta } from '../api.ts';
  import { progress } from '../progress.svelte.ts';
  import { syncView } from '../syncView.ts';
  import Icon from './Icon.svelte';

  let { app }: { app: AppMeta } = $props();

  const view = $derived(syncView(app, progress.events, progress.extra));
</script>

<div class="rf">
  <div class="status" role="status">
    <span class={['line long', view.page.tone]} title={view.page.text}>{view.page.text}</span>
    <span class={['line short', view.page.tone]} aria-hidden="true">{view.page.short}</span>
    {#if view.page.percent !== null}
      <span class="bar" aria-hidden="true"><span style="width: {view.page.percent}%"></span></span>
    {/if}
  </div>
  <button
    type="button"
    class="dp-btn"
    disabled={view.disabled}
    onclick={() => progress.refresh()}
    ><Icon name="refresh" /><span class="dp-lbl long">{view.button}</span><span
      class="dp-lbl short"
      aria-hidden="true">{view.button === 'Retry' ? 'Retry' : 'Refresh'}</span
    ></button
  >
</div>

<style>
  .rf {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
    min-width: 0;
  }
  .status {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
    min-width: 0;
  }
  .line {
    overflow: hidden;
    max-width: min(360px, 100%);
    font-size: 13px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .muted {
    color: #63625c;
    font-weight: 400;
  }
  .busy {
    color: #1d3e99;
  }
  .ok {
    color: #1e6b40;
  }
  .bad {
    color: #a12c22;
  }
  .bar {
    width: 160px;
    height: 4px;
    border-radius: 999px;
    background: #ecebe6;
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: #2452c9;
  }
  .dp-btn {
    flex: none;
  }
  .dp-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }
  .short {
    display: none;
  }
  @container col (max-width: 559.98px) {
    .rf {
      flex-flow: column;
      align-items: flex-end;
      gap: 6px;
    }
    .short {
      display: block;
    }
    /* Still there for screen readers. */
    .long {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
      white-space: nowrap;
    }
  }
</style>
