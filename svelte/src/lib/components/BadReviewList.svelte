<script lang="ts">
  // Pick the reasons of each bad review by hand. Every click is saved at once and is
  // not a part of the config versions.
  import {
    type BadReason, type BadReview, errorText, getBadReviews, setReviewReasons,
  } from '../api.ts';
  import { dayLabel } from '../interval.ts';
  import { clearCache } from '../loader.svelte.ts';
  import Note from './Note.svelte';
  import Stars from './Stars.svelte';

  let { code, choices }: {
    code: string;
    /** From the saved config: a reason that is not saved yet cannot be picked. */
    choices: BadReason[];
  } = $props();

  let reviews = $state.raw<BadReview[] | null>(null);
  let failure = $state('');
  /** The review being saved. */
  let busy = $state<number | null>(null);

  async function load() {
    reviews = await getBadReviews(code);
  }
  load().catch((e) => (failure = errorText(e)));

  async function save(review: BadReview, reasons: string[] | null) {
    if (busy !== null) return;
    busy = review.review_id;
    failure = '';
    const before = reviews;
    if (reasons) {
      const next = { ...review, reasons, picked: true };
      reviews = before?.map((r) => (r === review ? next : r)) ?? null;
    }
    try {
      await setReviewReasons(code, review.review_id, reasons);
      // The report counts these reasons.
      clearCache();
      if (!reasons) await load();
    } catch (e) {
      reviews = before;
      failure = errorText(e);
    } finally {
      busy = null;
    }
  }

  const toggle = (review: BadReview, reason: string) =>
    save(
      review,
      review.reasons.includes(reason)
        ? review.reasons.filter((r) => r !== reason)
        : [...review.reasons, reason],
    );
</script>

<div class="card" style="gap: 4px">
  <div class="f">
    <h2>
      Bad reviews (≤ 3★)
      {#if reviews}<span style="color: #63625c; font-weight: 500">· {reviews.length}</span>{/if}
    </h2>
    <span class="help"
      >Saved right away, not part of config versions. Picked reasons replace the guess.</span
    >
  </div>
  {#if failure}<Note kind="bad">{failure}</Note>{/if}
  {#if reviews?.length}
    <div>
      {#each reviews as r (r.review_id)}
        <article class="rv">
          <div class="row between" style="gap: 4px 12px">
            <div class="row" style="gap: 10px">
              <Stars stars={r.stars} />
              <span style="font-size: 13px; font-weight: 500">{r.shop_name}</span>
            </div>
            <span class="help">{dayLabel(r.posted, true)}</span>
          </div>
          {#if r.body}<p>{r.body}</p>{:else}<p class="sub">No text</p>{/if}
          <div class="row" style="gap: 8px" aria-busy={busy === r.review_id}>
            {#each choices as c (c.code)}
              {const on = $derived(r.reasons.includes(c.code))}
              <button
                type="button"
                class={['chip', on && 'on']}
                aria-pressed={on}
                onclick={() => toggle(r, c.code)}>{c.name}</button
              >
            {:else}
              <span class="help">Add a reason above and save it to pick it here.</span>
            {/each}
            <span class="row" style="gap: 8px; margin-left: auto">
              <span class="help">{r.picked ? 'Picked' : 'Auto'}</span>
              {#if r.picked}
                <button
                  type="button"
                  class="reset"
                  aria-label="Reset the reasons of {r.shop_name}"
                  onclick={() => save(r, null)}>Reset</button
                >
              {/if}
            </span>
          </div>
        </article>
      {/each}
    </div>
  {:else if reviews}
    <p class="sub" style="padding-top: 8px">No bad reviews yet.</p>
  {:else if !failure}
    <span class="sk" style="height: 120px; margin-top: 8px"></span>
  {/if}
</div>

<style>
  .rv {
    padding: 12px 0;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    height: 32px;
    padding: 0 12px;
    border: 1px solid #d6d5ce;
    border-radius: 999px;
    background: #ffffff;
    color: #3e3d38;
    font: 400 13px var(--sans);
    white-space: nowrap;
    cursor: pointer;
  }
  .chip.on {
    border-color: #3652ba;
    background: #3652ba;
    color: #ffffff;
    font-weight: 500;
  }
  .reset {
    height: 32px;
    padding: 0;
    border: none;
    background: none;
    color: #27409b;
    font: 500 13px var(--sans);
    cursor: pointer;
  }
</style>
