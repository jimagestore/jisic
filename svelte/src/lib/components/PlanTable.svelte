<script lang="ts">
  // Subscriptions by plan and billing cycle, then plan and cycle changes.
  import type { PlanInfo, Stats } from '../api.ts';
  import { sum } from '../chart.ts';
  import { signed } from '../format.ts';
  import Tip from './Tip.svelte';

  let { now, plans }: { now: Stats | null; plans: PlanInfo[] } = $props();

  const cycles = $derived(
    (['monthly', 'yearly'] as const).map((cycle) => ({
      label: cycle === 'monthly' ? 'Monthly' : 'Yearly',
      // A free plan is not a subscription.
      rows: plans.map((p, i) => ({ ...p, i })).filter((p) => p.cycle === cycle && !p.free),
    })),
  );
  const cards = $derived([
    { label: 'New', counts: now?.new_sub, show: String },
    { label: 'Lost', counts: now?.lost_sub, show: String },
    { label: 'Sub growth', counts: now?.sub_growth, show: signed },
  ]);
  const changes = $derived([
    { area: 'up', label: 'Upgrade', value: now?.upgrades },
    { area: 'down', label: 'Downgrade', value: now?.downgrades },
    { area: 'same', label: 'Same price', value: now?.same_price_switches },
    { area: 'm2y', label: 'Monthly → Yearly', value: now?.monthly_to_yearly },
    { area: 'y2m', label: 'Yearly → Monthly', value: now?.yearly_to_monthly },
  ]);
</script>

<h3 class="cap" style="margin-top: 8px">Subscriptions</h3>
<div class="cq">
  <div class="sb">
    {#each cards as c (c.label)}
      <div class="stat">
        <span class="stat-l"
          >{c.label}{#if c.label === 'New'}<Tip label="What counts as new"
              >Includes unfrozen subs. Frozen subs count as lost.</Tip
            >{/if}</span
        >
        {#if c.counts}
          {const counts = $derived(c.counts)}
          <span class="stat-n">{c.show(sum(counts))}</span>
          <div class="cycles">
            {#each cycles as cycle (cycle.label)}
              <div class="cycle">
                <div class="line total">
                  <span>{cycle.label}</span>
                  <span>{c.show(sum(cycle.rows.map((p) => counts[p.i] ?? 0)))}</span>
                </div>
                {#each cycle.rows as p (p.i)}
                  <div class="line plan"><span>{p.name}</span><span>{c.show(counts[p.i] ?? 0)}</span></div>
                {/each}
              </div>
            {/each}
          </div>
        {:else}
          <span class="sk" style="width: 60%; height: 34px"></span>
          <span class="sk" style="height: 120px; margin-top: 6px"></span>
        {/if}
      </div>
    {/each}
  </div>
</div>
<div class="cq">
  <div class="chg">
    {#each changes as c (c.area)}
      <div class="stat" style="grid-area: {c.area}">
        <span class="stat-l">{c.label}</span>
        {#if c.value === undefined}<span class="sk" style="width: 40%; height: 34px"></span>
        {:else}<span class="stat-n">{c.value}</span>{/if}
      </div>
    {/each}
  </div>
</div>
<span class="stat-s"
  >Plan and cycle changes are not counted as new or lost. A change of both counts in both.</span
>

<style>
  .cycles {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 6px;
    padding-top: 10px;
    border-top: 1px solid #ecebe6;
  }
  .cycle {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .line {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .total {
    font-weight: 600;
  }
  .plan {
    padding-left: 12px;
  }
  .plan span:first-child {
    color: #63625c;
  }
</style>
