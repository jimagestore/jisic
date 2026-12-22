<script lang="ts">
  // Traffics: totals by event and by merchant.
  import type { Stats } from '../api.ts';
  import { signed } from '../format.ts';
  import Delta from './Delta.svelte';
  import Tip from './Tip.svelte';

  /** `now` is null while loading; `prev` is null when there is nothing to compare with. */
  let { now, prev }: { now: Stats | null; prev: Stats | null } = $props();
  const real = $derived(now ? now.uninstalls - now.old_uninstalls : 0);
</script>

{#snippet card(area: string, label: string, value: string | number | undefined)}
  <div class="stat" style="grid-area: {area}; justify-content: {['grow', 'gain', 'lost'].includes(area) ? 'center' : 'flex-start'}">
    <span class="stat-l">{label}</span>
    {#if value === undefined}
      <span class="sk" style="width: 60%; height: 34px"></span>
    {:else}
      <span class="stat-n">{value}</span>
    {/if}
    {#if area === 'ins'}
      <Delta now={now?.installs} prev={prev?.installs} percent />
    {:else if area === 'uni' || area === 'real'}
      <span class="stat-s">
        {#if now}
          {const count = $derived(area === 'uni' ? now.uninstalls : real)}
          {#if now.installs}
            Rate <b>{(area === 'uni' ? now.total_churn_rate : now.churn_rate).toFixed(1)}%</b><Tip
              label="How rate is calculated"
              >{area === 'uni'
                ? 'Uninstalls / installs in the period'
                : 'Real uninstalls / installs in the period. Real = uninstalls − old uninstalls'}
              ({count} / {now.installs})</Tip
            >
          {:else}
            Rate — no installs
          {/if}
        {:else}
          <span class="sk" style="width: 40%; height: 12px"></span>
        {/if}
      </span>
    {:else if area === 'old'}
      <span class="stat-s">Installed before period</span>
    {/if}
  </div>
{/snippet}

<h3 class="cap">Events</h3>
<div class="ev">
  <div class="ev-grid">
    {@render card('ins', 'Installs', now?.installs)}
    {@render card('uni', 'Uninstalls', now?.uninstalls)}
    {@render card('real', 'Real uninstalls', now ? real : undefined)}
    {@render card('old', 'Old uninstalls', now?.old_uninstalls)}
    {@render card('clo', 'Store closed', now?.store_closed)}
    {@render card('reo', 'Store reopened', now?.store_reopened)}
  </div>
</div>
<h3 class="cap" style="margin-top: 8px">Merchants</h3>
<div class="cq">
  <div class="mc">
    {@render card('grow', 'Merchant growth', now ? signed(now.merchants_gained - now.merchants_lost) : undefined)}
    {@render card('gain', 'Gained', now?.merchants_gained)}
    {@render card('lost', 'Lost', now?.merchants_lost)}
  </div>
</div>
