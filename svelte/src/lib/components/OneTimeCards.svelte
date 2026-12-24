<script lang="ts">
  import type { PackInfo, Stats } from '../api.ts';
  import { packGroups, sum } from '../chart.ts';
  import NumberCard from './NumberCard.svelte';

  let { now, prev, packs }: { now: Stats | null; prev: Stats | null; packs: PackInfo[] } = $props();

  const newSubs = $derived(sum(now?.new_sub ?? []));
  const total = (s: Stats | null) => (s ? s.one_time + sum(s.new_sub) : undefined);
</script>

<NumberCard
  label="Total paid"
  now={total(now)}
  prev={total(prev)}
  rate={{
    now: now?.paid_rate ?? 0,
    prev: prev?.installs ? prev.paid_rate : undefined,
    none: !now?.installs,
    tip: `Total paid = one-time purchases + new subs (${now?.one_time} + ${newSubs}). Rate = total paid / installs in the period (${total(now)} / ${now?.installs})`,
  }}
/>
<h3 class="cap">One-time</h3>
<div class="ot">
  <NumberCard label="Purchases" now={now?.one_time} prev={prev?.one_time} />
  <div class="stat" style="justify-content: center; gap: 12px">
    {#if now}
      {#each packGroups(packs, [now]) as g (g.name)}
        <div class="pack">
          <span class="stat-l"><i style="background: {g.color}"></i>{g.name}</span>
          <b>{g.value(now)}</b>
        </div>
      {:else}
        <span class="stat-s">This app has no one-time packs.</span>
      {/each}
    {:else}
      {#each [0, 1, 2] as i (i)}<span class="sk" style="height: 22px"></span>{/each}
    {/if}
  </div>
</div>

<style>
  .pack {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
  }
  .pack i {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-right: 6px;
    border-radius: 2px;
  }
  .pack b {
    font-size: 18px;
    font-variant-numeric: tabular-nums;
  }
</style>
