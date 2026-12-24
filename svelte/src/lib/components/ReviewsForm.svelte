<script lang="ts">
  // App Store handles of the app and its competitors, and the reasons to look for in
  // bad reviews. Saved with the rest of the config.
  import type { AppConfig } from '../api.ts';
  import { checkHandle, listingOf } from '../appStore.svelte.ts';
  import { HANDLE, toHandle } from '../config.ts';
  import Icon from './Icon.svelte';

  let { reviews = $bindable(), errors }: {
    reviews: AppConfig['reviews'];
    errors: Record<string, string>;
  } = $props();
  const uid = $props.id();

  const REASON_FIELDS = [
    { key: 'name', label: 'Reason name', mono: false },
    { key: 'regex_pattern', label: 'Regex on review text', mono: true },
  ] as const;

  const CHECK_DELAY_MS = 500;
  const handles = $derived(
    [reviews.app_store_handle, ...reviews.competitors.map((c) => c.handle)]
      .map(toHandle)
      .filter((h) => HANDLE.test(h)),
  );
  $effect(() => {
    const list = handles;
    const timer = setTimeout(() => list.forEach(checkHandle), CHECK_DELAY_MS);
    return () => clearTimeout(timer);
  });
</script>

{#snippet extracted(text: string)}
  {#if text.trim() !== toHandle(text) && toHandle(text)}
    <span class="help"
      >Link pasted → handle extracted: <span class="code">{toHandle(text)}</span></span
    >
  {/if}
{/snippet}

{#snippet found(text: string, mark: string)}
  {const result = $derived(listingOf(toHandle(text)))}
  {#if result?.state === 'checking'}
    <span class="help">Checking the App Store…</span>
  {:else if result?.state === 'failed'}
    <span class="help">{result.message}</span>
  {:else if result?.state === 'found'}
    {const { name, rating, total } = $derived(result.listing)}
    <span class={mark ? 'ok' : 'name'}
      >{mark}{name}{rating ? ` · ${rating}★` : ''} · {total.toLocaleString('en-US')} {total === 1
        ? 'review'
        : 'reviews'}</span
    >
  {/if}
{/snippet}

{#snippet problem(message: string | undefined, id: string)}
  {#if message}
    <span class="emsg" {id}><Icon name="alert" size={14} />{message}</span>
  {/if}
{/snippet}

<div class="card">
  <div class="f">
    <label for="{uid}-own">App Store handle</label>
    <span class="help" id="{uid}-help"
      >Paste the handle or the full App Store link. Empty = this app’s reviews aren’t crawled.</span
    >
    {const error = $derived(errors['reviews.app_store_handle'])}
    <input
      id="{uid}-own"
      class={['in mono', error && 'err']}
      bind:value={reviews.app_store_handle}
      aria-invalid={error ? true : undefined}
      aria-describedby={error ? `${uid}-own-e` : `${uid}-help`}
      spellcheck="false"
      autocomplete="off"
    />
    {@render problem(error, `${uid}-own-e`)}
    {@render extracted(reviews.app_store_handle)}
    {@render found(reviews.app_store_handle, '✓ ')}
  </div>
  <div class="f" role="group" aria-labelledby="{uid}-list">
    <span class="title" id="{uid}-list">Competitors</span>
    <span class="help">Paste a handle or a full App Store link.</span>
    {#each reviews.competitors as competitor, i (competitor)}
      {const error = $derived(errors[`reviews.competitors[${i}].handle`])}
      <div class="item">
        <div class="f">
          <input
            class={['in mono', error && 'err']}
            bind:value={competitor.handle}
            aria-label="Competitor handle {i + 1}"
            aria-invalid={error ? true : undefined}
            aria-describedby={error ? `${uid}-${i}-e` : undefined}
            spellcheck="false"
            autocomplete="off"
          />
          {@render problem(error, `${uid}-${i}-e`)}
        </div>
        <div class="f about">
          {@render extracted(competitor.handle)}
          {@render found(competitor.handle, '')}
        </div>
        <button
          class="btn x"
          type="button"
          aria-label="Remove {toHandle(competitor.handle) || `competitor ${i + 1}`}"
          onclick={() => reviews.competitors.splice(i, 1)}>×</button
        >
      </div>
    {/each}
    <button
      class="btn s"
      type="button"
      style="align-self: flex-start; margin-top: 6px"
      onclick={() => reviews.competitors.push({ handle: '' })}>+ Add competitor</button
    >
    <span class="help"
      >Handles: lowercase letters, numbers and hyphens; no duplicates; not your own app.</span
    >
  </div>
</div>

<div class="card">
  <div class="f">
    <h2>Bad review reasons</h2>
    <span class="help"
      >Used to guess the reasons of ≤ 3★ reviews. A review with no reason counts as Other.</span
    >
  </div>
  {#if reviews.bad_reasons.length}
    <div style="overflow-x: auto">
      <table class="t list" style="min-width: 480px">
        <thead>
          <tr>
            <th style="width: 34%">Name</th>
            <th>Regex on review text</th>
            <th style="width: 46px"><span class="vh">Remove</span></th>
          </tr>
        </thead>
        <tbody>
          {#each reviews.bad_reasons as reason, i (reason)}
            <tr>
              {#each REASON_FIELDS as f (f.key)}
                {const error = $derived(errors[`reviews.bad_reasons[${i}].${f.key}`])}
                <td>
                  <input
                    class={['in', f.mono && 'mono', error && 'err']}
                    bind:value={reason[f.key]}
                    aria-label="{f.label}, reason {i + 1}"
                    aria-invalid={error ? true : undefined}
                    aria-describedby={error ? `${uid}-r${i}-${f.key}` : undefined}
                    spellcheck="false"
                    autocomplete="off"
                  />
                  {@render problem(error, `${uid}-r${i}-${f.key}`)}
                </td>
              {/each}
              <td>
                <button
                  class="btn x"
                  type="button"
                  aria-label="Remove {reason.name || `reason ${i + 1}`}"
                  onclick={() => reviews.bad_reasons.splice(i, 1)}>×</button
                >
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
  <button
    class="btn s"
    type="button"
    style="align-self: flex-start"
    onclick={() => reviews.bad_reasons.push({ code: '', name: '', regex_pattern: '' })}
    >+ Add reason</button
  >
</div>

<style>
  .t td {
    vertical-align: top;
  }
  .t .emsg {
    margin-top: 4px;
  }
  .title {
    font-size: 13px;
    font-weight: 500;
  }
  .ok {
    color: #1e6b40;
    font-size: 12px;
  }
  .name {
    font-size: 13px;
  }
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 32px;
    gap: 8px 12px;
    align-items: start;
    padding: 12px 0;
    border-bottom: 1px solid #ecebe6;
  }
  .about {
    grid-row: 2;
    grid-column: 1 / -1;
  }
  .about:empty {
    display: none;
  }
  @container col (min-width: 560px) {
    .item {
      grid-template-columns: minmax(0, 44fr) minmax(0, 56fr) 32px;
      padding: 12px;
    }
    .about {
      grid-row: 1;
      grid-column: 2;
      min-height: 32px;
      justify-content: center;
    }
    .x {
      grid-column: 3;
    }
  }
</style>
