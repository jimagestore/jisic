<script lang="ts">
  import type { ReviewSeriesAnswer } from '../api.ts';
  import { reviewSeries } from '../chart.ts';
  import type { Group, Range } from '../interval.ts';
  import type { Loader } from '../loader.svelte.ts';
  import ChartCard from './ChartCard.svelte';
  import ChartPlot from './ChartPlot.svelte';

  let { range, ...rest }: {
    range: Range;
    picked: Group | null;
    loader: Loader<ReviewSeriesAnswer>;
    onrange: (range: Range) => void;
    ongroup: (group: Group) => void;
  } = $props();
</script>

<ChartCard label="New reviews by app" {range} {...rest}>
  {#snippet head()}<h2 class="fill-text">New reviews by app</h2>{/snippet}
  {#snippet panel(data, group)}
    <ChartPlot series={reviewSeries(data)} columns={data.columns} {group} {range} spread />
  {/snippet}
  {#snippet note()}
    <span class="help"
      >All star levels. Same Group by rules and date picker as the Events trend chart; follows Report
      period until a range is picked.</span
    >
  {/snippet}
</ChartCard>

<style>
  h2 {
    font-size: 16px;
    font-weight: 600;
  }
</style>
