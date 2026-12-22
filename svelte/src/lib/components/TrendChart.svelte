<script lang="ts">
  import type { SeriesAnswer } from '../api.ts';
  import { type Metric, scaleOf, seriesOf } from '../chart.ts';
  import { moveFocus } from '../focus.ts';
  import {
    type Group, type Range, chartPresets, columnLabel, effectiveGroup, groupName, rangeLabel,
  } from '../interval.ts';
  import type { Loader } from '../loader.svelte.ts';
  import GroupPicker from './GroupPicker.svelte';
  import IntervalPicker from './IntervalPicker.svelte';
  import Note from './Note.svelte';

  let { tabs, range, picked, loader, onrange, ongroup }: {
    tabs: { id: Metric; label: string }[];
    range: Range;
    /** Group chosen by hand, if any. */
    picked: Group | null;
    loader: Loader<SeriesAnswer>;
    onrange: (range: Range) => void;
    ongroup: (group: Group) => void;
  } = $props();

  const uid = $props.id();
  // svelte-ignore state_referenced_locally
  let metric = $state<Metric>(tabs[0]!.id);
  let datesOpen = $state(false);
  let groupOpen = $state(false);
  let hover = $state<number | null>(null);

  const group = $derived(effectiveGroup(range, picked));
  const data = $derived(loader.waiting ? null : loader.data);
  const columns = $derived(data?.columns ?? []);
  const n = $derived(columns.length);
  const stacked = $derived(metric === 'onetime');
  const series = $derived(data ? seriesOf(metric, data) : []);
  const totals = $derived(columns.map((_, i) => series.reduce((t, s) => t + s.values[i]!, 0)));
  const scale = $derived(scaleOf(stacked ? totals : series.flatMap((s) => s.values)));
  const y = (v: number) => 200 - ((v - scale.min) / (scale.max - scale.min)) * 200;

  /** About 8 labels when there are more than 12 columns, counted from the last one. */
  const step = $derived(n <= 12 ? 1 : Math.ceil(n / 8));
  const labels = $derived(
    columns.map((c, i) => ((n - 1 - i) % step === 0 ? columnLabel(c.from, group, i, n) : '')),
  );
  const grid = $derived(`display: grid; grid-template-columns: repeat(${n}, minmax(0, 1fr))`);

  function path(values: number[]) {
    const points = values.map((v, i) => `${(((i + 0.5) * 1000) / n).toFixed(1)} ${y(v).toFixed(1)}`);
    // A single point is drawn as a dot.
    if (points.length === 1) points.push(points[0]!);
    return `M${points.join('L')}`;
  }

  /** Parts of one stacked column, top first. */
  const segments = (i: number) =>
    series.map((s) => ({ color: s.color, value: s.values[i]! })).filter((s) => s.value > 0).reverse();

  function onTabKey(e: KeyboardEvent) {
    const tab = moveFocus(e, '[role=tab]');
    if (tab) metric = tab.dataset.metric as Metric;
  }

  function onMove(e: PointerEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    hover = Math.min(n - 1, Math.max(0, Math.floor(((e.clientX - box.left) / box.width) * n)));
  }
</script>

<section class="tc" aria-label="Trend chart">
  <div class="th">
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
    <div class="ctl">
      <div class="dp-wrap">
        <GroupPicker {range} value={group} bind:open={groupOpen} onpick={ongroup} />
        <IntervalPicker
          title="Chart range"
          presets={chartPresets()}
          value={range}
          bind:open={datesOpen}
          onpick={onrange}
        />
      </div>
    </div>
  </div>

  <div
    id="{uid}-panel"
    role="tabpanel"
    aria-labelledby="{uid}-{metric}"
    aria-busy={loader.waiting}
    class={['panel', loader.error && 'stale']}
  >
    {#if loader.waiting}
      <span class="sk" style="width: 30%; height: 14px"></span>
      <span class="sk" style="height: 220px; border-radius: 8px"></span>
    {:else if data}
      <div class="lg">
        {#each series as s (s.name)}
          <span class="lg-i"
            ><span class={stacked ? 'box' : 'dash'} style="--c: {s.color}"></span>{s.name}</span
          >
        {:else}
          <span>No packs in the config.</span>
        {/each}
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div
        class="plot"
        role="img"
        aria-label="{series.map((s) => s.name).join(' and ')}, by {groupName(group)}, {rangeLabel(
          range,
        )}"
        onpointermove={onMove}
        onpointerleave={() => (hover = null)}
      >
        {#if stacked}
          <div class="bars" style="{grid}; gap: {n <= 12 ? 8 : n <= 26 ? 4 : 2}px">
            {#each columns as c, i (c.from)}
              <div class="bar">
                {#if n <= 24}<span class="top">{totals[i]}</span>{/if}
                {#each segments(i) as part, k (part.color)}
                  <div
                    class={['seg', k > 0 && 'cut']}
                    style="width: {n > 26 ? 80 : 60}%; background: {part.color}; height: {(part.value /
                      scale.max) *
                      180}px"
                  ></div>
                {/each}
              </div>
            {/each}
          </div>
        {:else}
          <div class="lc">
            {#each scale.ticks as t (t)}
              <div class={['lc-tick', t === 0 && 'zero']} style="top: {y(t) / 2}%">
                <span>{Math.round(t * 100) / 100}</span>
              </div>
            {/each}
            <svg class="lc-svg" viewBox="0 0 1000 200" preserveAspectRatio="none">
              {#each series as s (s.name)}
                <path
                  d={path(s.values)}
                  fill="none"
                  stroke={s.color}
                  stroke-width="2.5"
                  stroke-linejoin="round"
                  stroke-linecap="round"
                  vector-effect="non-scaling-stroke"
                />
              {/each}
            </svg>
          </div>
        {/if}
        {#if hover !== null && columns[hover]}
          {const i = $derived(hover)}
          {const center = $derived(((i + 0.5) / n) * 100)}
          <div class="mark" style="left: {center}%"></div>
          <div class="hint" style={center < 50 ? `left: calc(${center}% + 10px)` : `right: calc(${100 - center}% + 10px)`}>
            <b>{rangeLabel(columns[i]!)}</b>
            {#each series as s (s.name)}
              <span><i style="background: {s.color}"></i>{s.name}<em>{s.values[i]}</em></span>
            {/each}
            {#if stacked && series.length > 1}<span>Total<em>{totals[i]}</em></span>{/if}
          </div>
        {/if}
      </div>
      <div style={grid} aria-hidden="true">
        {#each labels as label, i (i)}<span class="lc-x">{label}</span>{/each}
      </div>
    {/if}
  </div>
  {#if loader.error}
    <Note kind="bad"
      >Couldn’t load the chart. {loader.error}
      <button type="button" class="btn s" onclick={() => loader.retry()}>Retry</button></Note
    >
  {/if}
</section>

<style>
  .tc {
    background: #ffffff;
    border: 1px solid #e4e3de;
    border-radius: 12px;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .dash {
    width: 16px;
    border-top: 2.5px solid var(--c);
    border-radius: 2px;
  }
  .box {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    background: var(--c);
  }
  .plot {
    position: relative;
  }
  .bars {
    height: 200px;
  }
  .bar {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    border-bottom: 1px solid #1b1b18;
  }
  .top {
    padding-bottom: 4px;
    font-size: 11px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .seg {
    flex: none;
    max-width: 36px;
    border-radius: 3px 3px 0 0;
  }
  .seg.cut {
    border-top: 1px solid #ffffff;
    border-radius: 0;
  }
  .mark {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: #a9a8a0;
    pointer-events: none;
  }
  .hint {
    position: absolute;
    top: 0;
    z-index: 2;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 150px;
    padding: 8px 10px;
    border-radius: 8px;
    background: #1b1b18;
    color: #ffffff;
    font-size: 12px;
    pointer-events: none;
  }
  .hint span {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .hint i {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .hint em {
    margin-left: auto;
    padding-left: 12px;
    font-style: normal;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
</style>
