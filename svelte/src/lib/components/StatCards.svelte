<script lang="ts">
  // Traffics: totals by event and by merchant.
  import type { Stats } from '../api.ts';
  import NumberCard from './NumberCard.svelte';

  /** `now` is null while loading; `prev` is null when there is nothing to compare with. */
  let { now, prev }: { now: Stats | null; prev: Stats | null } = $props();

  const real = (s: Stats) => s.uninstalls - s.old_uninstalls;
  const oldRate = (s: Stats) => (s.installs ? (s.old_uninstalls / s.installs) * 100 : 0);
  const growth = (s: Stats) => s.merchants_gained - s.merchants_lost;
  const of = (s: Stats | null, value: (s: Stats) => number) => (s ? value(s) : undefined);

  /** `text` says what is divided by installs. */
  const rate = (value: (s: Stats) => number, count: (s: Stats) => number, text: string) => ({
    now: of(now, value) ?? 0,
    // Without installs the old rate means nothing.
    prev: prev?.installs ? value(prev) : undefined,
    none: !now?.installs,
    tip: `${text} (${of(now, count)} / ${now?.installs})`,
    wrap: true,
  });
</script>

<h3 class="cap">Events</h3>
<div class="ev-grid">
  <NumberCard area="ins" label="Installs" now={now?.installs} prev={prev?.installs} />
  <NumberCard
    area="uni"
    label="Uninstalls"
    up="bad"
    now={now?.uninstalls}
    prev={prev?.uninstalls}
    rate={rate((s) => s.total_churn_rate, (s) => s.uninstalls, 'Uninstalls / installs in the period')}
  />
  <NumberCard
    area="real"
    label="Real uninstalls"
    up="bad"
    now={of(now, real)}
    prev={of(prev, real)}
    rate={rate(
      (s) => s.churn_rate,
      real,
      'Real uninstalls / installs in the period. Real = uninstalls − old uninstalls',
    )}
  />
  <NumberCard
    area="old"
    label="Old uninstalls"
    tip="Uninstalls from merchants who installed before the period"
    up="bad"
    now={now?.old_uninstalls}
    prev={prev?.old_uninstalls}
    rate={rate(oldRate, (s) => s.old_uninstalls, 'Old uninstalls / installs in the period')}
  />
  <NumberCard area="clo" label="Store closed" up="bad" now={now?.store_closed} prev={prev?.store_closed} />
  <NumberCard area="reo" label="Store reopened" now={now?.store_reopened} prev={prev?.store_reopened} />
</div>
<h3 class="cap" style="margin-top: 8px">Merchants</h3>
<div class="mc">
  <NumberCard area="grow" label="Merchant growth" plus center now={of(now, growth)} prev={of(prev, growth)} />
  <NumberCard area="gain" label="Gained" center now={now?.merchants_gained} prev={prev?.merchants_gained} />
  <NumberCard area="lost" label="Lost" up="bad" center now={now?.merchants_lost} prev={prev?.merchants_lost} />
</div>
