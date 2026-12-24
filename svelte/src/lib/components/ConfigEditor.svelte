<script lang="ts">
  import {
    ApiError, type AppConfig, type AppDetail, type Preview, errorText, isAbort, previewConfig,
    rollbackConfig, saveConfig,
  } from '../api.ts';
  import { listingOf } from '../appStore.svelte.ts';
  import { newRow, parsePrice, readConfig, toHandle, toUnit } from '../config.ts';
  import { dateTime, plural } from '../format.ts';
  import { clearCache } from '../loader.svelte.ts';
  import { setGuard } from '../router.svelte.ts';
  import AppInfoFields from './AppInfoFields.svelte';
  import BadReviewList from './BadReviewList.svelte';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import KeysForm from './KeysForm.svelte';
  import Note from './Note.svelte';
  import ReviewsForm from './ReviewsForm.svelte';
  import UnitTable from './UnitTable.svelte';

  // The parent makes a new editor for each config version.
  let { app, tab, onchange }: {
    app: AppDetail;
    tab: Tab;
    onchange: () => Promise<void>;
  } = $props();

  type Tab = 'config' | 'pricing' | 'reviews';
  const TAB_NAMES: Record<Tab, string> = {
    config: 'Basic Info',
    pricing: 'Pricing',
    reviews: 'Reviews & Competitors',
  };

  const PREVIEW_DELAY_MS = 350;
  const MAX_CHARGES = 60;

  // svelte-ignore state_referenced_locally
  let info = $state<AppConfig>(structuredClone(app.config));
  // svelte-ignore state_referenced_locally
  let plans = $state(app.config.pricing.subscriptions.map(newRow));
  // svelte-ignore state_referenced_locally
  let packs = $state(app.config.pricing.one_times.map(newRow));

  const config = $derived<AppConfig>({
    ...$state.snapshot(info),
    pricing: {
      yearly_regex_pattern: info.pricing.yearly_regex_pattern,
      subscriptions: plans.map(toUnit),
      one_times: packs.map(toUnit),
    },
  });
  const text = $derived(JSON.stringify(config));
  // svelte-ignore state_referenced_locally
  const original = text;
  const priceErrors = $derived.by(() => {
    const errors: Record<string, string> = {};
    for (const [list, rows] of [['subscriptions', plans], ['one_times', packs]] as const) {
      rows.forEach((row, i) => {
        if (parsePrice(row.price) === null)
          errors[`pricing.${list}[${i}].price`] = 'Enter a number.';
      });
    }
    return errors;
  });
  const handleErrors = $derived.by(() => {
    const errors: Record<string, string> = {};
    const check = (field: string, value: string) => {
      const handle = toHandle(value);
      if (listingOf(handle)?.state === 'missing') errors[field] = `No App Store app at ${handle}.`;
    };
    check('reviews.app_store_handle', info.reviews.app_store_handle);
    info.reviews.competitors.forEach((c, i) => check(`reviews.competitors[${i}].handle`, c.handle));
    return errors;
  });
  const dirty = $derived(text !== original);

  let preview = $state.raw<Preview | null>(null);
  let serverErrors = $state<Record<string, string>>({});
  let failure = $state('');
  let checking = $state(true);
  let busy = $state(false);
  let showAll = $state(false);
  const errors = $derived({ ...handleErrors, ...serverErrors, ...priceErrors });
  const errorCount = $derived(Object.keys(errors).length);
  /** Names the tabs to look at, unless every error is on this one. */
  const errorPlace = $derived.by(() => {
    const tabs = new Set(
      Object.keys(errors).map((field): Tab => {
        const group = field.split('.')[0];
        return group === 'pricing' || group === 'reviews' ? group : 'config';
      }),
    );
    if (tabs.size === 1 && tabs.has(tab)) return '';
    return ` in ${[...tabs].map((t) => TAB_NAMES[t]).join(' and ')}`;
  });

  $effect(() => {
    const body: AppConfig = JSON.parse(text);
    const abort = new AbortController();
    checking = true;
    const timer = setTimeout(async () => {
      try {
        preview = await previewConfig(app.code, body, abort.signal);
        serverErrors = {};
        failure = '';
      } catch (e) {
        if (isAbort(e)) return;
        if (e instanceof ApiError && e.status === 422) {
          serverErrors = e.fields;
          failure = e.fields[''] ?? '';
        } else failure = errorText(e);
      }
      checking = false;
    }, PREVIEW_DELAY_MS);
    return () => {
      clearTimeout(timer);
      abort.abort();
    };
  });

  $effect(() => {
    if (!dirty) return;
    const base = `/settings/apps/${encodeURIComponent(app.code)}`;
    const sameDraft = [base, ...Object.keys(TAB_NAMES).map((t) => `${base}/${t}`)];
    setGuard((to) => sameDraft.includes(to) || confirm('Discard the changes you did not save?'));
    const onUnload = (e: BeforeUnloadEvent) => e.preventDefault();
    addEventListener('beforeunload', onUnload);
    return () => {
      setGuard(null);
      removeEventListener('beforeunload', onUnload);
    };
  });

  function fill(next: AppConfig) {
    info = structuredClone(next);
    plans = next.pricing.subscriptions.map(newRow);
    packs = next.pricing.one_times.map(newRow);
  }

  async function run(action: () => Promise<unknown>) {
    if (busy) return;
    busy = true;
    failure = '';
    try {
      await action();
      clearCache();
      await onchange();
    } catch (e) {
      if (e instanceof ApiError && e.status === 422) serverErrors = e.fields;
      failure = errorText(e);
    } finally {
      busy = false;
    }
  }

  function restore(version: number) {
    if (dirty && !confirm(`Discard your changes and go back to v${version}?`)) return;
    run(() => rollbackConfig(app.code, version));
  }

  function exportJson() {
    const url = URL.createObjectURL(
      new Blob([`${JSON.stringify(config, null, 2)}\n`], { type: 'application/json' }),
    );
    const link = document.createElement('a');
    link.href = url;
    link.download = `${app.code}.json`;
    link.click();
    URL.revokeObjectURL(url);
  }

  let fileInput = $state<HTMLInputElement>();
  async function importJson() {
    const file = fileInput?.files?.[0];
    if (!file) return;
    try {
      fill(readConfig(await file.text()));
      failure = '';
    } catch (e) {
      failure = `Cannot import ${file.name}: ${errorText(e)}`;
    }
    fileInput!.value = '';
  }

  const nextVersion = $derived(Math.max(0, ...app.versions.map((v) => v.version)) + 1);
  const charges = $derived(preview?.charges ?? []);
  const shown = $derived(showAll ? charges : charges.slice(0, MAX_CHARGES));
</script>

{#snippet saveRow()}
  <button class="btn" type="button" disabled={!dirty || busy} onclick={() => fill(app.config)}
    >Discard</button
  >
  <button
    class="btn p"
    type="button"
    disabled={!dirty || busy || checking || errorCount > 0}
    onclick={() => run(() => saveConfig(app.code, config))}>Save as v{nextVersion}</button
  >
{/snippet}
{#snippet problems()}
  {#if errorCount}
    <span class="emsg end"
      ><Icon name="alert" size={14} />Fix {plural(errorCount, 'error')}{errorPlace} to save.</span
    >
  {/if}
  {#if failure}<Note kind="bad">{failure}</Note>{/if}
{/snippet}

{#if tab === 'pricing'}
  <p class="sub">
    Saved together with the app config as one version. Order = match priority: the first plan whose
    regex matches a charge name wins.
  </p>
{:else if tab === 'reviews'}
  <p class="sub">
    Saved together with the app config, so each save is a new config version you can restore. New
    handles are crawled right after saving.
  </p>
{/if}

{#if tab === 'reviews'}
  <div class="group" style="gap: 20px; max-width: 880px">
    <ReviewsForm bind:reviews={info.reviews} {errors} />
    <div class="row end">
      <span class="help" style="margin-right: auto">Current: config v{app.config_version}</span>
      {@render saveRow()}
    </div>
    {@render problems()}
    <BadReviewList code={app.code} choices={app.config.reviews.bad_reasons} />
  </div>
{:else}
  <div class="cols">
    <div class="group" style="gap: 20px; min-width: 0">
      {#if tab === 'pricing'}
        <div class="card">
          <div class="row between">
            <h2>Plans</h2>
            <span class="help">Monthly price. Price 0 = free plan, not counted as a sub.</span>
          </div>
          <UnitTable bind:rows={plans} noun="plan" path="pricing.subscriptions" {errors} />
        </div>
        <div class="card">
          <h2>One-time packs</h2>
          <UnitTable bind:rows={packs} noun="pack" path="pricing.one_times" {errors} />
        </div>
        <div class="card">
          <h2>Billing cycle</h2>
          <Field
            label="Yearly regex pattern"
            mono
            bind:value={info.pricing.yearly_regex_pattern}
            error={errors['pricing.yearly_regex_pattern']}
            help="A charge name matching this is a yearly plan; otherwise monthly."
          />
        </div>
      {:else}
        <div class="card">
          <h2>App info</h2>
          <AppInfoFields bind:info {errors} />
        </div>
        <KeysForm code={app.code} {onchange} />
        <div class="card">
          <h2>Rules</h2>
          <div class="grid2">
            <Field
              label="Exclude shops by"
              bind:value={info.excluding.excluding_field}
              error={errors['excluding.excluding_field']}
              readonly
            />
            <Field
              label="Exclude pattern"
              mono
              bind:value={info.excluding.excluding_pattern}
              error={errors['excluding.excluding_pattern']}
              help="Shops whose value matches are treated as internal / test."
            />
          </div>
          <label class="chk">
            <input type="checkbox" bind:checked={info.case_sensitive_regex} />
            <span
              >Case-sensitive regex<br /><span class="help"
                >Off: every pattern of this app (pricing, exclude rules, bad review reasons)
                ignores upper / lower case.</span
              ></span
            >
          </label>
        </div>
        <div class="card">
          <div class="row between">
            <h2>Versions</h2>
            <div class="row">
              <input
                type="file"
                accept="application/json,.json"
                hidden
                bind:this={fileInput}
                onchange={importJson}
              />
              <button class="btn s" type="button" onclick={() => fileInput?.click()}>Import JSON</button>
              <button class="btn s" type="button" onclick={exportJson}>Export JSON</button>
            </div>
          </div>
          <div style="overflow-x: auto">
            <table class="t list">
              <thead class="vh"><tr><th>Version</th><th>Saved</th><th>State</th><th>Action</th></tr></thead>
              <tbody>
                {#each app.versions as v (v.version)}
                  <tr>
                    <td style="width: 1%">v{v.version}</td>
                    <td style="min-width: 110px">{dateTime(v.created_at)} · {v.created_by}</td>
                    <td>{#if v.active}<span class="badge b-ok">Current</span>{/if}</td>
                    <td style="text-align: right">
                      {#if !v.active}
                        <button
                          class="btn s"
                          type="button"
                          aria-label="Restore v{v.version}"
                          disabled={busy}
                          onclick={() => restore(v.version)}>Restore</button
                        >
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      {/if}
    </div>

    <aside class="card" aria-label="Preview on live data">
      <div style="display: flex; flex-direction: column; gap: 4px">
        <h2>Preview on live data</h2>
        <span class="help">Updates as you edit. Nothing is saved until you press Save.</span>
      </div>
      {#if preview}
        <div class={['group', (checking || errorCount > 0) && 'stale']}>
          {#if tab === 'config'}
            <Note kind={preview.excluded === preview.excluded_now ? 'info' : 'warn'}
              ><b>{preview.excluded}</b>
              {preview.excluded === 1 ? 'shop' : 'shops'} excluded by the rule{preview.excluded ===
              preview.excluded_now
                ? ''
                : ` (was ${preview.excluded_now})`}.</Note
            >
          {:else}
            <div class="row" style="gap: 8px">
              <span class="badge b-mute">{plural(charges.length, 'charge name')}</span>
              <span class="badge b-ok">{charges.length - preview.unmatched} matched</span>
              {#if preview.unmatched}
                <span class="badge b-bad">{preview.unmatched} unmatched</span>
              {/if}
            </div>
            {#if charges.length}
              <ul>
                {#each shown as c (`${c.one_time}${c.name}`)}
                  <li class={[!c.matched && 'bad']}>
                    <span class="mono" title="{c.name} ({plural(c.events, 'event')})">{c.name}</span>
                    <span>{c.matched ?? 'Unmatched'}</span>
                  </li>
                {/each}
              </ul>
              {#if shown.length < charges.length}
                <span class="help">Showing {shown.length} of {charges.length} · unmatched first</span>
                <button class="btn s" type="button" onclick={() => (showAll = true)}
                  >Show all {charges.length}</button
                >
              {/if}
            {:else}
              <span class="help">No charge has been synced yet.</span>
            {/if}
          {/if}
        </div>
      {:else if !failure && !errorCount}
        <span class="sk" style="height: 160px"></span>
      {/if}
      {#if tab === 'config'}
        <span class="help">Charge-name matching is previewed in the Pricing tab.</span>
      {/if}
      <div class="foot">{@render saveRow()}</div>
      {@render problems()}
    </aside>
  </div>
{/if}

<style>
  .cols {
    display: grid;
    gap: 20px;
    align-items: start;
    grid-template-columns: minmax(0, 1fr);
  }
  @container col (min-width: 704px) {
    .cols {
      grid-template-columns: minmax(0, 1fr) 360px;
    }
    aside {
      position: sticky;
      top: 20px;
      max-height: calc(100vh - 40px);
      overflow-y: auto;
    }
  }
  aside {
    gap: 14px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 0;
    border-bottom: 1px solid #ecebe6;
    font-size: 13px;
  }
  li .mono {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li span:last-child {
    flex: none;
    color: #63625c;
  }
  li.bad,
  li.bad span:last-child {
    color: #a12c22;
  }
  li.bad span:last-child {
    font-weight: 600;
  }
  .foot {
    position: sticky;
    bottom: -12px;
    display: flex;
    justify-content: flex-end;
    gap: 12px;
    margin: 0 -12px -12px;
    padding: 12px;
    border-top: 1px solid #ecebe6;
    background: #ffffff;
  }
  .foot ~ :global(*) {
    margin-top: 6px;
  }
  .chk input {
    width: 18px;
    height: 18px;
    margin: 1px 0 0;
    accent-color: #3652ba;
  }
</style>
