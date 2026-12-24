<script lang="ts">
  // Legend, lines or stacked columns, and the labels below them.
  import { type Series, scaleOf } from '../chart.ts';
  import { type Group, type Range, columnLabel, groupName, rangeLabel } from '../interval.ts';
  import { layout } from '../layout.svelte.ts';

  let { series, columns, group, range, stacked = false, spread = false }: {
    series: Series[];
    columns: Range[];
    group: Group;
    range: Range;
    stacked?: boolean;
    /** Lines run from edge to edge, with the numbers of the axis next to them. */
    spread?: boolean;
  } = $props();

  let hover = $state<number | null>(null);
  const n = $derived(columns.length);
  const totals = $derived(columns.map((_, i) => series.reduce((t, s) => t + s.values[i]!, 0)));
  const scale = $derived(scaleOf(stacked ? totals : series.flatMap((s) => s.values)));
  const y = (v: number) => 200 - ((v - scale.min) / (scale.max - scale.min)) * 200;
  /** Middle of a column, from 0 to 1. */
  const x = (i: number) => (spread && n > 1 ? i / (n - 1) : (i + 0.5) / n);
  /** The lines that stand out are drawn last. */
  const lines = $derived([...series.filter((s) => !s.main), ...series.filter((s) => s.main)]);

  /** About 8 labels when there are more than 12 columns, counted from the last one. */
  const step = $derived(
    spread && layout.narrow ? Math.ceil(n / 4) : n <= 12 ? 1 : Math.ceil(n / 8),
  );
  const labels = $derived(
    columns.map((c, i) => ((n - 1 - i) % step === 0 ? columnLabel(c.from, group, i, n) : '')),
  );
  const grid = $derived(`display: grid; grid-template-columns: repeat(${n}, minmax(0, 1fr))`);

  function path(values: number[]) {
    const points = values.map((v, i) => `${(x(i) * 1000).toFixed(1)} ${y(v).toFixed(1)}`);
    // A single point is drawn as a dot.
    if (points.length === 1) points.push(points[0]!);
    return `M${points.join('L')}`;
  }

  /** Parts of one stacked column, top first. */
  const segments = (i: number) =>
    series.map((s) => ({ color: s.color, value: s.values[i]! })).filter((s) => s.value > 0).reverse();

  function onMove(e: PointerEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const at = (e.clientX - box.left) / box.width;
    const i = spread ? Math.round(at * (n - 1)) : Math.floor(at * n);
    hover = Math.min(n - 1, Math.max(0, i));
  }
</script>

<div class="lg">
  {#each series as s, i (i)}
    <span class={['lg-i', s.main && 'own']}
      ><span class={stacked ? 'box' : ['dash', spread && 'thin']} style="--c: {s.color}"
      ></span>{s.name}</span
    >
  {:else}
    <span>No packs in the config.</span>
  {/each}
</div>
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class={['plot', spread && 'spread']}
  role="img"
  aria-label="{series.map((s) => s.name).join(' and ')}, by {groupName(group)}, {rangeLabel(range)}"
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
        <div class={['lc-tick', t === 0 && !spread && 'zero']} style="top: {y(t) / 2}%">
          <span>{Math.round(t * 100) / 100}</span>
        </div>
      {/each}
      <svg class="lc-svg" viewBox="0 0 1000 200" preserveAspectRatio="none">
        {#each lines as s, i (i)}
          <path
            d={path(s.values)}
            fill="none"
            stroke={s.color}
            stroke-width={s.main ? 3 : spread ? 2 : 2.5}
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
    {const center = $derived(x(i) * 100)}
    <div class="mark" style="left: {center}%"></div>
    <div
      class="hint"
      style={center < 50
        ? `left: calc(${center}% + 10px)`
        : `right: calc(${100 - center}% + 10px)`}
    >
      <b>{rangeLabel(columns[i]!)}</b>
      {#each series as s, k (k)}
        <span><i style="background: {s.color}"></i>{s.name}<em>{s.values[i]}</em></span>
      {/each}
      {#if stacked && series.length > 1}<span>Total<em>{totals[i]}</em></span>{/if}
    </div>
  {/if}
</div>
{#if spread}
  <div class="spread labels" aria-hidden="true">
    {#each labels as label, i (i)}
      {#if label}<span class="lc-x" style="left: {x(i) * 100}%">{label}</span>{/if}
    {/each}
  </div>
{:else}
  <div style={grid} aria-hidden="true">
    {#each labels as label, i (i)}<span class="lc-x">{label}</span>{/each}
  </div>
{/if}

<style>
  .own {
    color: #1b1b18;
    font-weight: 700;
  }
  .dash {
    width: 16px;
    border-top: 2.5px solid var(--c);
    border-radius: 2px;
  }
  .dash.thin {
    border-top-width: 2px;
  }
  .own .dash {
    border-top-width: 3px;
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
  /* Room for the numbers at the left, and for half of the last label at the right. */
  .spread {
    margin: 0 24px 0 32px;
  }
  .spread .lc {
    margin-top: 8px;
  }
  .spread .lc-tick span {
    right: 100%;
    bottom: -6px;
    left: auto;
    padding-right: 8px;
    color: #63625c;
  }
  .labels {
    position: relative;
    height: 16px;
  }
  .labels .lc-x {
    position: absolute;
    transform: translateX(-50%);
    white-space: nowrap;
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
    font-weight: 500;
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
    max-width: 260px;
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
    flex: none;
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
  @container col (max-width: 559.98px) {
    .spread {
      margin-left: 24px;
    }
    .spread .lc {
      height: 156px;
    }
  }
</style>
