<script lang="ts">
  // Details are loaded only when the viewer opens the table.
  import { type Warnings, errorText, getWarnings, isAbort } from '../api.ts';
  import { plural } from '../format.ts';
  import Icon from './Icon.svelte';
  import Note from './Note.svelte';

  let { app, version, open = $bindable(false) }: {
    app: string;
    /** The list is loaded again when this changes. */
    version: string;
    open?: boolean;
  } = $props();
  const uid = $props.id();

  /** There can be thousands of shops. */
  const MAX_ROWS = 300;
  let data = $state.raw<Warnings | null>(null);
  let error = $state('');

  $effect(() => {
    void app;
    data = null;
  });
  $effect(() => {
    if (!open) return;
    void version;
    const abort = new AbortController();
    error = '';
    getWarnings(app, { signal: abort.signal, background: true }).then(
      (answer) => (data = answer),
      (e) => {
        if (!isAbort(e)) error = errorText(e);
      },
    );
    return () => abort.abort();
  });

  const KEY_NAMES = { partner_token: 'Partner API token', store_info_secret: 'Store-info shared secret' };
  const rows = $derived.by(() => {
    if (!data) return [];
    return [
      ...data.missing_keys.map((k) => ({ type: 'Missing key', detail: KEY_NAMES[k], count: '—' })),
      ...data.unmatched_charges.map((c) => ({
        type: 'Unmatched charge name',
        detail: `${c.name}${c.one_time ? ' (one-time)' : ''}`,
        count: String(c.events),
      })),
      ...data.multi_active_subs.map((m) => ({
        type: 'Multiple active subs',
        detail: `${m.shop} · ${plural(m.subs, 'active sub')}, a cancel may be missing`,
        count: '—',
      })),
      ...data.shops_not_found.map((s) => ({
        type: 'Shop not found',
        detail: `${s.shop} · ${s.error}`,
        count: '—',
      })),
    ];
  });
</script>

<section id="warnings" class="tcard" aria-labelledby={uid}>
  <h2 class="tcard-title" style="padding: 0; {open ? '' : 'border-bottom: none'}">
    <button type="button" class="head" aria-expanded={open} onclick={() => (open = !open)}>
      <span id={uid}>Data warnings</span>
      <span class={['arrow', open && 'open']}><Icon name="down" /></span>
    </button>
  </h2>
  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="tcard-scroll" tabindex="0" role="region" aria-labelledby={uid}>
      {#if error}
        <div style="padding: 16px"><Note kind="bad">{error}</Note></div>
      {:else if !data}
        <div style="padding: 16px"><span class="sk" style="height: 80px"></span></div>
      {:else if !rows.length}
        <p class="sub" style="padding: 16px">No data warnings.</p>
      {:else}
        <table class="t" aria-labelledby={uid}>
          <thead>
            <tr>
              <th scope="col" style="width: 26%">Type</th>
              <th scope="col" class="t-col2" style="width: 58%">Detail</th>
              <th scope="col" style="width: 16%; text-align: right">Events</th>
            </tr>
          </thead>
          <tbody>
            {#each rows.slice(0, MAX_ROWS) as r, i (i)}
              <tr>
                <td>{r.type}<span class="ty-in" style="color: #63625c">{r.detail}</span></td>
                <td class="t-col2">{r.detail}</td>
                <td class="n">{r.count}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if rows.length > MAX_ROWS}
          <p class="sub" style="padding: 12px 16px">And {rows.length - MAX_ROWS} more.</p>
        {/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    padding: 14px 16px;
    border: none;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .head:focus-visible {
    outline-offset: -2px;
  }
  .arrow {
    display: flex;
    transition: transform 0.15s;
  }
  .arrow.open {
    transform: rotate(180deg);
  }
</style>
