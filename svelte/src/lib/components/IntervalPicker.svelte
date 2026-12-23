<script lang="ts">
  // One date range picker for the whole app: presets on top, a calendar for
  // any other range. One month in a bottom sheet, two months in a popover.
  import {
    type Day, type Preset, type Range, MONTHS, addDays, dayCount, dayLabel, makeDay,
    monthCells, parts, presets as allPresets, rangeLabel, sameRange, today,
  } from '../interval.ts';
  import Icon from './Icon.svelte';
  import Popup from './Popup.svelte';

  let { title, value, onpick }: {
    title: string;
    value: Range;
    onpick: (range: Range) => void;
  } = $props();

  let open = $state(false);
  const presets: Preset[] = $derived(open ? allPresets() : []);
  const last = $derived(open ? today() : '');
  const label = $derived(rangeLabel(value));
  const active = $derived(presets.find((p) => sameRange(p, value))?.id);

  /** First and last picked day; `to` is empty until the second click. */
  let draft = $state<{ from: Day; to: Day | '' }>({ from: '', to: '' });
  /** Months since year 0 of the right calendar. */
  let view = $state(0);
  const months = $derived(
    [view - 1, view].map((n) => ({ year: Math.floor(n / 12), month: n % 12 })),
  );
  const atEnd = $derived(open && view >= monthIndex(last));

  function monthIndex(day: Day) {
    const { y, m } = parts(day);
    return y * 12 + m;
  }

  function toggle() {
    if (!open) {
      draft = { ...value };
      view = monthIndex(value.to);
    }
    open = !open;
  }

  function pick(range: Range) {
    open = false;
    onpick({ from: range.from, to: range.to });
  }

  function clickDay(day: Day) {
    if (draft.to || !draft.from) draft = { from: day, to: '' };
    else draft = day < draft.from ? { from: day, to: draft.from } : { from: draft.from, to: day };
  }

  function onDayKey(e: KeyboardEvent, day: Day) {
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = addDays(day, step);
    if (next > last || next < '2000-01-02') return;
    const month = monthIndex(next);
    if (month > view) view = month;
    else if (month < view - 1) view = month + 1;
    const root = (e.currentTarget as HTMLElement).closest('.dp-mos')!;
    requestAnimationFrame(() => {
      let target = root.querySelector<HTMLElement>(`[data-day="${next}"]`);
      // The left month is hidden when there is room for one month only.
      if (target && target.offsetParent === null) {
        view = month;
        requestAnimationFrame(() =>
          root.querySelector<HTMLElement>(`.dp-mo:last-child [data-day="${next}"]`)?.focus(),
        );
      } else target?.focus();
    });
  }

  function dayClass(day: Day) {
    const to = draft.to || draft.from;
    if (day === draft.from || day === to) return 'dp-d edge';
    return day > draft.from && day < to ? 'dp-d mid' : 'dp-d';
  }
</script>

<button
  type="button"
  class="dp-btn"
  aria-haspopup="dialog"
  aria-expanded={open}
  aria-label="{title}: {label}. Choose dates"
  onclick={toggle}
>
  <Icon name="calendar" />
  <span class="dp-lbl">{label}</span>
  <Icon name="down" size={14} />
</button>
{#if open}
  <Popup onclose={() => (open = false)}>
    <div class="dp" role="dialog" aria-modal="true" aria-label={title}>
      <div class="dp-body">
        <div class="dp-presets" role="group" aria-label="Presets">
          {#each presets as p, i (p.id)}
            <button
              type="button"
              class="dp-preset"
              aria-pressed={p.id === active}
              data-autofocus={p.id === active || (!active && i === 0) ? '' : undefined}
              onclick={() => pick(p)}>{p.label}</button
            >
          {/each}
        </div>
        <div class="dp-cal">
          <div class="dp-calnav">
            <button type="button" class="dp-nav" aria-label="Previous month" onclick={() => (view -= 1)}
              ><Icon name="left" /></button
            >
            <button
              type="button"
              class="dp-nav"
              aria-label="Next month"
              disabled={atEnd}
              onclick={() => (view += 1)}><Icon name="right" /></button
            >
          </div>
          <div class="dp-mos">
            {#each months as { year, month } (year * 12 + month)}
              {const name = $derived(`${MONTHS[month]} ${year}`)}
              <div class="dp-mo">
                <div class="dp-mt">{name}</div>
                <div class="dp-wk" aria-hidden="true">
                  {#each ['Mo', 'Tu', 'We', 'Th', 'Fr', 'Sa', 'Su'] as d (d)}<span>{d}</span>{/each}
                </div>
                <div class="dp-days" role="group" aria-label={name}>
                  {#each monthCells(year, month) as day, i (day ?? i)}
                    {#if day}
                      <button
                        type="button"
                        class={dayClass(day)}
                        data-day={day}
                        disabled={day > last}
                        aria-pressed={dayClass(day) !== 'dp-d'}
                        aria-label={dayLabel(day, true)}
                        onclick={() => clickDay(day)}
                        onkeydown={(e) => onDayKey(e, day)}>{parts(day).d}</button
                      >
                    {:else}
                      <span class="dp-d blank"></span>
                    {/if}
                  {/each}
                </div>
              </div>
            {/each}
          </div>
        </div>
      </div>
      <div class="dp-foot">
        <span class="help" style="font-size: 13px" aria-live="polite">
          {#if draft.to}
            {const range = $derived({ from: draft.from, to: draft.to })}
            {rangeLabel(range)} · {dayCount(range)} {dayCount(range) === 1 ? 'day' : 'days'}
          {:else}
            {dayLabel(draft.from || makeDay(2000, 0, 1), true)} – pick the last day
          {/if}
        </span>
        <div style="display: flex; gap: 8px">
          <button type="button" class="btn" onclick={() => (open = false)}>Cancel</button>
          <button
            type="button"
            class="btn btn-p"
            disabled={!draft.to}
            onclick={() => draft.to && pick({ from: draft.from, to: draft.to })}>Apply</button
          >
        </div>
      </div>
    </div>
  </Popup>
{/if}
