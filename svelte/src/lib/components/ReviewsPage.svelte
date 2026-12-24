<script lang="ts">
  import {
    type AppMeta, type ReviewSeriesAnswer, type ReviewsAnswer, getReviewSeries, getReviews,
  } from '../api.ts';
  import { type Group, type Range, defaultRange, effectiveGroup } from '../interval.ts';
  import { Loader } from '../loader.svelte.ts';
  import { session } from '../session.svelte.ts';
  import BadReviews from './BadReviews.svelte';
  import Note from './Note.svelte';
  import PageHeader from './PageHeader.svelte';
  import ReportPeriod from './ReportPeriod.svelte';
  import ReviewsChart from './ReviewsChart.svelte';
  import StarGroup from './StarGroup.svelte';

  let { app }: { app: AppMeta } = $props();

  let period = $state<Range>(defaultRange());
  // The chart follows the report period. Its own range lasts until the period changes.
  let chart = $state<{ range: Range | null; group: Group | null }>({ range: null, group: null });

  const report = new Loader<ReviewsAnswer>();
  const series = new Loader<ReviewSeriesAnswer>();

  const code = $derived(app.code);
  /** Null until there is something to show. */
  const version = $derived(app.reviews?.crawled_at ?? null);
  const canEdit = $derived(session.status?.settings === true);

  $effect(() => {
    if (!version) return;
    const [c, { from, to }] = [code, period];
    // The answer holds more for the Settings password.
    return report.load(`reviews|${c}|${from}|${to}|${canEdit}`, version, (signal, background) =>
      getReviews(c, from, to, { signal, background }),
    );
  });
  $effect(() => {
    if (!version) return;
    const range = chart.range ?? period;
    const group = effectiveGroup(range, chart.group);
    const [c, { from, to }] = [code, range];
    return series.load(`new|${c}|${from}|${to}|${group}`, version, (signal, background) =>
      getReviewSeries(c, from, to, group, { signal, background }),
    );
  });

  const data = $derived(report.waiting ? null : report.data);

  function pickPeriod(range: Range) {
    period = range;
    chart.range = null;
  }

  const GROUPS = [
    { stars: '5', title: '5★ reviews' },
    { stars: '3-4', title: '3–4★ reviews' },
    { stars: '1-2', title: '1–2★ reviews' },
  ] as const;
</script>

<PageHeader {app} title="Reviews" source={app.reviews ? 'reviews' : null} />

{#if !version}
  <div class="card empty">
    <h2>No data yet</h2>
    {#if !app.reviews && canEdit}
      <a class="btn" href="/settings/apps/{encodeURIComponent(code)}/reviews">Add App Store handle</a>
    {/if}
  </div>
{:else}
  {#if app.reviews?.list_note}
    <Note kind="warn"
      >Last crawl couldn’t read the full review list: <b>{app.reviews.list_note}</b>. Totals and star
      counts are up to date; new / archived reviews will be counted on the next full read.</Note
    >
  {/if}
  <div class={['row', report.error && 'stale']} style="gap: 8px" aria-busy={report.waiting}>
    {#if data}
      {#if data.rating}
        <span class="pill"><i aria-hidden="true">★</i><b>{data.rating}</b>rating</span>
      {/if}
      <span class="pill"
        ><b>{(data.total ?? 0).toLocaleString('en-US')}</b>{data.total === 1 ? 'review' : 'reviews'}</span
      >
    {:else if report.waiting}
      <span class="sk" style="width: 200px; height: 32px; border-radius: 999px"></span>
    {/if}
  </div>
  <ReviewsChart
    range={chart.range ?? period}
    picked={chart.group}
    loader={series}
    onrange={(range) => { chart.range = range; }}
    ongroup={(group) => (chart.group = group)}
  />
  <ReportPeriod
    help="Applies to everything below."
    value={period}
    loader={report}
    onpick={pickPeriod}
  />
  <div class={['groups', report.error && 'stale']} aria-busy={report.waiting}>
    {#each GROUPS as g (g.stars)}
      <StarGroup
        stars={g.stars}
        title={g.title}
        apps={data?.groups.find((d) => d.stars === g.stars)?.apps ?? null}
      />
    {/each}
    {#if data?.bad}<BadReviews bad={data.bad} {app} />{/if}
  </div>
{/if}

<style>
  .empty {
    align-items: center;
    gap: 12px;
    padding: 64px 16px;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border: 1px solid #e4e3de;
    border-radius: 999px;
    background: #ffffff;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.04);
    color: #63625c;
    font-size: 13px;
  }
  .pill i {
    color: #e0a100;
    font-size: 15px;
    font-style: normal;
  }
  .pill b {
    color: #1b1b18;
    font-size: 16px;
  }
  .groups {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
</style>
