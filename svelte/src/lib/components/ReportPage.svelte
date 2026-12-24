<script lang="ts">
  import {
    type AppMeta, type SeriesAnswer, type StatsAnswer, getSeries, getStats,
  } from '../api.ts';
  import { dateOf, isNew, monthOf, warningTexts } from '../format.ts';
  import {
    type Group, type Range, addDays, dayCount, defaultRange, effectiveGroup,
  } from '../interval.ts';
  import { Loader } from '../loader.svelte.ts';
  import { progress } from '../progress.svelte.ts';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import Note from './Note.svelte';
  import OneTimeCards from './OneTimeCards.svelte';
  import PageHeader from './PageHeader.svelte';
  import PlanChanges from './PlanChanges.svelte';
  import PlanTable from './PlanTable.svelte';
  import ReportPeriod from './ReportPeriod.svelte';
  import StatCards from './StatCards.svelte';
  import TrendChart from './TrendChart.svelte';
  import WarningsTable from './WarningsTable.svelte';

  let { app }: { app: AppMeta } = $props();

  let period = $state<Range>(defaultRange());
  // A chart follows the report period. Its own range lasts until the period changes.
  let traffics = $state<{ range: Range | null; group: Group | null }>({ range: null, group: null });
  let paid = $state<{ range: Range | null; group: Group | null }>({ range: null, group: null });
  let warningsOpen = $state(false);

  const stats = new Loader<StatsAnswer>();
  const trafficSeries = new Loader<SeriesAnswer>();
  const paidSeries = new Loader<SeriesAnswer>();

  const code = $derived(app.code);
  const version = $derived(app.data_version);
  const ready = $derived(!isNew(app));

  $effect(() => {
    if (!ready) return;
    const [c, { from, to }] = [code, period];
    return stats.load(`stats|${c}|${from}|${to}`, version, (signal, background) =>
      getStats(c, from, to, { signal, background }),
    );
  });
  function loadSeries(loader: Loader<SeriesAnswer>, chart: typeof traffics) {
    if (!ready) return;
    const range = chart.range ?? period;
    const group = effectiveGroup(range, chart.group);
    const [c, { from, to }] = [code, range];
    return loader.load(`series|${c}|${from}|${to}|${group}`, version, (signal, background) =>
      getSeries(c, from, to, group, { signal, background }),
    );
  }
  $effect(() => loadSeries(trafficSeries, traffics));
  $effect(() => loadSeries(paidSeries, paid));

  const data = $derived(stats.waiting ? null : stats.data);
  const now = $derived(data?.current ?? null);

  /** First day with complete events; earlier days are still loading. */
  const loadedFrom = $derived(
    app.sync.backfill_done || !app.sync.tail_at ? null : new Date(app.sync.tail_at),
  );
  const startOf = (day: string) => new Date(`${day}T00:00:00`);
  const partial = $derived(loadedFrom !== null && startOf(period.from) < loadedFrom);
  const prevPartial = $derived(
    loadedFrom !== null && startOf(addDays(period.from, -dayCount(period))) < loadedFrom,
  );
  const prev = $derived(prevPartial ? null : (data?.prev ?? null));
  const warnings = $derived(warningTexts(app.warning_counts));

  /** Only for the first sync, before there is any number to show. */
  const historyTo = $derived.by(() => {
    const day = progress.now?.events.backfill_to;
    return day ? startOf(day) : null;
  });
  const monthBefore = (d: Date) => new Date(d.getFullYear(), d.getMonth() - 1, 1).toISOString();

  function pickPeriod(range: Range) {
    period = range;
    traffics.range = null;
    paid.range = null;
  }

  function showWarnings(e: MouseEvent) {
    e.preventDefault();
    warningsOpen = true;
    document.getElementById('warnings')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }
</script>

<PageHeader {app} title="App events" source="events" />

{#if !ready}
  <div class="card new">
    <AppIcon name={app.name} url={app.icon_url} size={48} />
    <h2 style="font-size: 18px">Getting {app.name}’s event history</h2>
    <p class="sub" style="max-width: 460px">
      {#if app.warning_counts?.missing_keys}
        A key is missing, so Jisic may not be able to sync. Add it in Settings.
      {:else}
        Jisic pulls history month by month, newest first. Numbers for a period appear once its
        months are in.
      {/if}
    </p>
    {#if historyTo}
      <div class="row" style="justify-content: center; gap: 10px">
        <span class="badge b-mute">History back to {monthOf(historyTo.toISOString())}</span>
        <span class="badge b-mute">Getting {monthOf(monthBefore(historyTo))}…</span>
      </div>
    {:else if progress.now?.events.state === 'running'}
      <span class="badge b-mute">Getting the last month…</span>
    {/if}
  </div>
{:else}
  {#if warnings.length}
    <div role="status" class="warnbar">
      <Icon name="warning" size={18} />
      <span style="flex: 1; min-width: 200px"
        ><b>{warnings.length} data {warnings.length === 1 ? 'warning' : 'warnings'}:</b>
        {warnings.join(' · ')}</span
      >
      <a href="#warnings" onclick={showWarnings}>Details</a>
    </div>
  {/if}

  <ReportPeriod
    help="Applies to everything below. Each trend chart can also use its own dates."
    value={period}
    loader={stats}
    onpick={pickPeriod}
  />

  {#if partial && loadedFrom}
    <Note kind="info"
      >History is still loading, back to {monthOf(loadedFrom.toISOString())} so far. Numbers before {dateOf(
        loadedFrom.toISOString(),
      )} are missing.</Note
    >
  {/if}

  <section class="group" aria-labelledby="traffics">
    <h2 id="traffics">Traffics</h2>
    <div class={['group', stats.error && 'stale']} aria-busy={stats.waiting}>
      <StatCards {now} {prev} />
    </div>
    <h3 class="cap">Trend chart</h3>
    <TrendChart
      tabs={[{ id: 'events', label: 'Events' }, { id: 'merchants', label: 'Merchants' }]}
      range={traffics.range ?? period}
      picked={traffics.group}
      loader={trafficSeries}
      onrange={(range) => { traffics.range = range; }}
      ongroup={(group) => (traffics.group = group)}
    />
  </section>

  <section class="group" aria-labelledby="paid">
    <h2 id="paid">Paid</h2>
    <div class={['group', stats.error && 'stale']} aria-busy={stats.waiting}>
      <OneTimeCards {now} {prev} packs={data?.packs ?? []} />
      <PlanTable {now} {prev} plans={data?.plans ?? []} />
    </div>
    <h3 class="cap">Trend chart</h3>
    <TrendChart
      tabs={[{ id: 'subs', label: 'Subs' }, { id: 'onetime', label: 'One-time' }]}
      range={paid.range ?? period}
      picked={paid.group}
      loader={paidSeries}
      onrange={(range) => { paid.range = range; }}
      ongroup={(group) => (paid.group = group)}
    />
    <h3 class="cap">Details</h3>
    <div class={[stats.error && 'stale']}>
      <PlanChanges changes={now?.plan_changes ?? null} plans={data?.plans ?? []} />
    </div>
  </section>

  {#if app.warning_counts && (warnings.length || warningsOpen)}
    <WarningsTable
      app={code}
      version={`${version} ${warnings.join()}`}
      counts={app.warning_counts}
      bind:open={warningsOpen}
    />
  {/if}
{/if}

<style>
  .new {
    align-items: center;
    gap: 12px;
    text-align: center;
  }
  .warnbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    border-radius: 10px;
    background: #fbede2;
    color: #6b3207;
  }
  .warnbar a {
    color: inherit;
    font-weight: 500;
  }
</style>
