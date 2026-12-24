<script lang="ts">
  // The report period, and what went wrong with its numbers.
  import { type Range, rangeLabel } from '../interval.ts';
  import type { Loader } from '../loader.svelte.ts';
  import Icon from './Icon.svelte';
  import IntervalPicker from './IntervalPicker.svelte';

  let { help, value, loader, onpick }: {
    help: string;
    value: Range;
    loader: Loader<unknown>;
    onpick: (range: Range) => void;
  } = $props();
</script>

<div role="group" aria-labelledby="period" class="period">
  <div class="fill-text">
    <span id="period" class="cap">Report period</span>
    <span class="stat-l">{help}</span>
  </div>
  <div class="dp-wrap fill-sel">
    <IntervalPicker title="Report period" {value} {onpick} />
  </div>
</div>
{#if loader.error}
  <div class="note n-bad" role="alert" style="align-items: center; justify-content: space-between">
    <span class="row nowrap" style="gap: 10px"
      ><Icon name="info" />Couldn’t load numbers for {rangeLabel(value)}. {loader.error}</span
    >
    <button type="button" class="btn s" onclick={() => loader.retry()}>Retry</button>
  </div>
{/if}

<style>
  .period {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-top: 24px;
    border-top: 1px solid #e4e3de;
  }
  .fill-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
</style>
