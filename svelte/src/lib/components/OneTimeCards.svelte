<script lang="ts">
  import type { PackInfo, Stats } from '../api.ts';
  import { packGroups } from '../chart.ts';
  import Delta from './Delta.svelte';

  let { now, prev, packs }: { now: Stats | null; prev: Stats | null; packs: PackInfo[] } = $props();
</script>

<h3 class="cap">One-time</h3>
<div class="cq">
  <div class="ot">
    <div class="stat">
      <span class="stat-l">Purchases</span>
      {#if now}<span class="stat-n">{now.one_time}</span>
      {:else}<span class="sk" style="width: 60%; height: 34px"></span>{/if}
      <Delta now={now?.one_time} prev={prev?.one_time} />
    </div>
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
