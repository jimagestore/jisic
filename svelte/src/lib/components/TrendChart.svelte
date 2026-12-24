<script lang="ts">
  import type { SeriesAnswer } from '../api.ts';
  import { type Metric, seriesOf } from '../chart.ts';
  import { moveFocus } from '../focus.ts';
  import type { Group, Range } from '../interval.ts';
  import type { Loader } from '../loader.svelte.ts';
  import ChartCard from './ChartCard.svelte';
  import ChartPlot from './ChartPlot.svelte';

  let { tabs, range, ...rest }: {
    tabs: { id: Metric; label: string }[];
    range: Range;
    picked: Group | null;
    loader: Loader<SeriesAnswer>;
    onrange: (range: Range) => void;
    ongroup: (group: Group) => void;
  } = $props();

  const uid = $props.id();
  // svelte-ignore state_referenced_locally
  let metric = $state<Metric>(tabs[0]!.id);

  function onTabKey(e: KeyboardEvent) {
    const tab = moveFocus(e, '[role=tab]');
    if (tab) metric = tab.dataset.metric as Metric;
  }
</script>

<ChartCard label="Trend chart" {range} {...rest}>
  {#snippet head()}
    <div role="tablist" tabindex="-1" aria-label="Metric" class="tabs" onkeydown={onTabKey}>
      {#each tabs as t (t.id)}
        <button
          type="button"
          role="tab"
          id="{uid}-{t.id}"
          data-metric={t.id}
          class="tab"
          tabindex={metric === t.id ? 0 : -1}
          aria-selected={metric === t.id}
          aria-controls="{uid}-panel"
          onclick={() => (metric = t.id)}>{t.label}</button
        >
      {/each}
    </div>
  {/snippet}
  {#snippet panel(data, group)}
    <div id="{uid}-panel" role="tabpanel" aria-labelledby="{uid}-{metric}" class="panel">
      <ChartPlot
        series={seriesOf(metric, data)}
        columns={data.columns}
        {group}
        {range}
        stacked={metric === 'onetime'}
      />
    </div>
  {/snippet}
</ChartCard>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
</style>
