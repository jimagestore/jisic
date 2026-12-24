<script lang="ts" generics="T">
  // The frame of every chart: a heading or tabs, pickers for group and dates, and
  // the states while its numbers load.
  import type { Snippet } from 'svelte';
  import { type Group, type Range, effectiveGroup } from '../interval.ts';
  import type { Loader } from '../loader.svelte.ts';
  import GroupPicker from './GroupPicker.svelte';
  import IntervalPicker from './IntervalPicker.svelte';
  import Note from './Note.svelte';

  let { label, range, picked, loader, onrange, ongroup, head, panel, note }: {
    label: string;
    range: Range;
    /** Group chosen by hand, if any. */
    picked: Group | null;
    loader: Loader<T>;
    onrange: (range: Range) => void;
    ongroup: (group: Group) => void;
    head: Snippet;
    /** Gets the numbers once they are here. */
    panel: Snippet<[T, Group]>;
    note?: Snippet;
  } = $props();
  const group = $derived(effectiveGroup(range, picked));
</script>

<section class="tc" aria-label={label}>
  <div class="th">
    {@render head()}
    <GroupPicker {range} value={group} onpick={ongroup} />
    <div class="dp-wrap fill-sel">
      <IntervalPicker title="Chart range" value={range} onpick={onrange} />
    </div>
  </div>
  <div class={['panel', loader.error && 'stale']} aria-busy={loader.waiting}>
    {#if loader.waiting}
      <span class="sk" style="width: 30%; height: 14px"></span>
      <span class="sk" style="height: 220px; border-radius: 8px"></span>
    {:else if loader.data}
      {@render panel(loader.data, group)}
    {/if}
  </div>
  {#if loader.error}
    <Note kind="bad"
      >Couldn’t load the chart. {loader.error}
      <button type="button" class="btn s" onclick={() => loader.retry()}>Retry</button></Note
    >
  {/if}
  {@render note?.()}
</section>

<style>
  .tc {
    background: #ffffff;
    border: 1px solid #e4e3de;
    border-radius: 12px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
</style>
