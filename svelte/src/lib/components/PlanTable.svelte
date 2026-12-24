<script lang="ts">
  // Subscriptions by plan and billing cycle, then plan and cycle changes.
  import type { PlanInfo, Stats } from '../api.ts';
  import { sum } from '../chart.ts';
  import { signed } from '../format.ts';
  import NumberCard from './NumberCard.svelte';

  let { now, prev, plans }: {
    now: Stats | null;
    prev: Stats | null;
    plans: PlanInfo[];
  } = $props();

  const cycles = $derived(
    (['monthly', 'yearly'] as const).map((cycle) => ({
      label: cycle === 'monthly' ? 'Monthly' : 'Yearly',
      // A free plan is not a subscription.
      rows: plans.map((p, i) => ({ ...p, i })).filter((p) => p.cycle === cycle && !p.free),
    })),
  );
  const cards = $derived([
    {
      label: 'New',
      tip: 'Includes unfrozen subs. Frozen subs count as lost.',
      counts: now?.new_sub,
      prev: prev?.new_sub,
      show: String,
    },
    { label: 'Lost', up: 'bad', counts: now?.lost_sub, prev: prev?.lost_sub, show: String },
    { label: 'Sub growth', counts: now?.sub_growth, prev: prev?.sub_growth, show: signed },
  ] as const);
  const changes = [
    { area: 'up', label: 'Upgrade', key: 'upgrades', up: 'good' },
    { area: 'down', label: 'Downgrade', key: 'downgrades', up: 'bad' },
    { area: 'same', label: 'Same price', key: 'same_price_switches', up: 'same' },
    { area: 'm2y', label: 'Monthly → Yearly', key: 'monthly_to_yearly', up: 'good' },
    { area: 'y2m', label: 'Yearly → Monthly', key: 'yearly_to_monthly', up: 'bad' },
  ] as const;
</script>

<h3 class="cap" style="margin-top: 8px">Subscriptions</h3>
<div class="sb">
  {#each cards as c (c.label)}
    <NumberCard
      label={c.label}
      tip={'tip' in c ? c.tip : undefined}
      up={'up' in c ? c.up : 'good'}
      plus={c.label === 'Sub growth'}
      now={c.counts && sum(c.counts)}
      prev={c.prev && sum(c.prev)}
    >
      {#if c.counts}
        {const counts = $derived(c.counts)}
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
        <span class="sk" style="height: 120px; margin-top: 6px"></span>
      {/if}
    </NumberCard>
  {/each}
</div>
<div class="chg">
  {#each changes as c (c.area)}
    <NumberCard area={c.area} label={c.label} up={c.up} now={now?.[c.key]} prev={prev?.[c.key]} />
  {/each}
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
    font-weight: 500;
  }
  .plan {
    padding-left: 12px;
  }
  .plan span:first-child {
    color: #63625c;
  }
</style>
