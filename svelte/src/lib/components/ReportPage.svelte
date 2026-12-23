<script lang="ts">
  import {
    type AppMeta, type SeriesAnswer, type StatsAnswer, getSeries, getStats,
  } from '../api.ts';
  import { dateOf, isNew, monthOf, warningTexts } from '../format.ts';
  import {
    type Group, type Range, addDays, dayCount, defaultRange, effectiveGroup, rangeLabel,
  } from '../interval.ts';
  import { Loader } from '../loader.svelte.ts';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import IntervalPicker from './IntervalPicker.svelte';
  import Note from './Note.svelte';
  import OneTimeCards from './OneTimeCards.svelte';
  import PlanChanges from './PlanChanges.svelte';
  import PlanTable from './PlanTable.svelte';
  import RefreshButton from './RefreshButton.svelte';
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

<svelte:head><title>{app.name} — App events · Jisic</title></svelte:head>

<header>
  <div style="display: flex; flex-direction: column; gap: 4px">
    <span class="stat-l">{app.name}</span>
    <h1>App events</h1>
  </div>
  <RefreshButton {app} />
</header>

{#if !ready}
  <div class="card new">
    <AppIcon name={app.name} url={app.icon_url} size={48} />
    <h2 style="font-size: 18px">Getting {app.name}’s event history</h2>
    <p class="sub" style="max-width: 460px">
      {#if app.warning_counts.missing_keys}
        A key is missing, so Jisic may not be able to sync. Add it in Settings.
      {:else}
        Jisic pulls history month by month, newest first. Numbers for a period appear once its
        months are in.
      {/if}
    </p>
    <div class="track" role="progressbar" aria-label="Sync progress"><div></div></div>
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

  <div role="group" aria-labelledby="period" class="period">
    <div style="display: flex; flex-direction: column; gap: 2px">
      <span id="period" class="cap">Report period</span>
      <span class="stat-l">Applies to everything below. Each trend chart can also use its own dates.</span>
    </div>
    <div class="dp-wrap">
      <IntervalPicker title="Report period" value={period} onpick={pickPeriod} />
    </div>
  </div>

  {#if partial && loadedFrom}
    <Note kind="info"
      >History is still loading, back to {monthOf(loadedFrom.toISOString())} so far. Numbers before {dateOf(
        loadedFrom.toISOString(),
      )} are missing.</Note
    >
  {/if}
  {#if stats.error}
    <div class="note n-bad" role="alert" style="align-items: center; justify-content: space-between">
      <span class="row nowrap" style="gap: 10px"
        ><Icon name="info" />Couldn’t load numbers for {rangeLabel(period)}. {stats.error}</span
      >
      <button type="button" class="btn s" onclick={() => stats.retry()}>Retry</button>
    </div>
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
      <PlanTable {now} plans={data?.plans ?? []} />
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

  {#if warnings.length || warningsOpen}
    <WarningsTable
      app={code}
      version={`${version} ${warnings.join()}`}
      counts={app.warning_counts}
      bind:open={warningsOpen}
    />
  {/if}
{/if}

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
  }
  .new {
    align-items: center;
    gap: 12px;
    text-align: center;
  }
  .track {
    width: min(320px, 100%);
    height: 8px;
    border-radius: 999px;
    background: #ecebe6;
    overflow: hidden;
  }
  .track div {
    width: 38%;
    height: 100%;
    border-radius: 999px;
    background: #2452c9;
    animation: slide 1.6s ease-in-out infinite alternate;
  }
  @keyframes slide {
    to {
      margin-left: 62%;
    }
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
    font-weight: 600;
  }
  .period {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-top: 24px;
    border-top: 1px solid #e4e3de;
  }
  /* The calendar opens to the left of the button, so it needs the room there. */
  .period .dp-wrap {
    margin-left: auto;
  }
</style>
