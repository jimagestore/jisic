<script lang="ts">
  // Only for viewers with the Settings password: the server sends it to nobody else.
  import type { AppMeta, BadReviews } from '../api.ts';
  import { plural, since } from '../format.ts';
  import { dayLabel } from '../interval.ts';
  import Icon from './Icon.svelte';
  import Stars from './Stars.svelte';

  let { app, bad }: { app: AppMeta; bad: BadReviews } = $props();
  const mentions = $derived(bad.reasons.reduce((n, r) => n + r.count, 0));
</script>

<section aria-labelledby="bad">
  <div class="row between">
    <h2 id="bad">Bad reviews (≤ 3★)</h2>
    <span class="lock" title="Only with the Settings password"
      ><Icon name="lock" size={11} stroke={2.4} />Settings only</span
    >
  </div>

  <div class="card">
    <div class="row between">
      <h3>Unreplied reviews · {app.name} <span>· {bad.unreplied.length}</span></h3>
      <span class="help">≤ 3★ · all time · longest waiting first</span>
    </div>
    {#if bad.unreplied.length}
      <div>
        {#each bad.unreplied as r, i (i)}
          {const about = $derived([r.country, r.usage_text].filter(Boolean).join(' · '))}
          <article class="rv">
            <div class="row between" style="gap: 8px">
              <div class="row" style="gap: 10px">
                <Stars stars={r.stars} />
                <span class="who"><b>{r.shop_name}</b>{about && ` · ${about}`}</span>
              </div>
              <span class="help"
                >{#if r.posted_estimated}<span
                    title="The review was edited, so the App Store no longer shows this day">About </span
                  >{/if}{dayLabel(r.posted, true)} ·
                <span style="color: #a12c22">waiting {since(r.posted)}</span></span
              >
            </div>
            {#if r.body}<p>{r.body}</p>{:else}<p class="sub">No text</p>{/if}
          </article>
        {/each}
      </div>
    {:else}
      <p class="sub">{bad.bad_total ? 'Every bad review has a reply.' : 'No bad reviews.'}</p>
    {/if}
  </div>

  <div class="card">
    <div class="row between">
      <h3>Reasons for bad reviews · {app.name}</h3>
      <span class="row" style="gap: 4px 12px">
        {#if bad.bad_total}
          <span class="help"
            >{plural(mentions, 'mention')} in {plural(bad.bad_total, 'bad review')} · a review can have several
            reasons</span
          >
        {/if}
        <a class="edit" href="/settings/apps/{encodeURIComponent(app.code)}/reviews">Edit reasons</a>
      </span>
    </div>
    {#if bad.reasons.length}
      <ul>
        {#each bad.reasons as r, i (i)}
          <li>
            <span class="reason">
              <span>{r.name}</span>
              {#if r.quote}<span class="help quote" title={r.quote}>“{r.quote}”</span>{/if}
            </span>
            <span class="bar" aria-hidden="true"
              ><span style="width: {(r.count / mentions) * 100}%"></span></span
            >
            <span class="count">{r.count}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="sub">No bad reviews.</p>
    {/if}
  </div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 {
    font-size: 18px;
    font-weight: 600;
  }
  h3 {
    font-size: 15px;
    font-weight: 500;
  }
  h3 span {
    color: #63625c;
  }
  .lock {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: #8f261d;
    font-size: 11px;
    font-weight: 500;
  }
  .who {
    color: #63625c;
    font-size: 13px;
  }
  .who b {
    color: #1b1b18;
    font-weight: 500;
  }
  .edit {
    font-size: 13px;
    font-weight: 500;
    text-decoration: none;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 160px 40px;
    gap: 12px;
    align-items: center;
    padding: 10px 0;
    border-bottom: 1px solid #ecebe6;
  }
  li:last-child {
    border-bottom: none;
  }
  .reason {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .quote {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 10px;
    border-radius: 999px;
    background: #ecebe6;
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: #e15759;
  }
  .count {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  @container col (max-width: 559.98px) {
    li {
      grid-template-columns: minmax(0, 1fr) 64px 28px;
      gap: 8px;
    }
  }
</style>
