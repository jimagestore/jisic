<script lang="ts">
  // One number, its change since the previous period, and for some a rate.
  import type { Snippet } from 'svelte';
  import { signed } from '../format.ts';
  import Delta from './Delta.svelte';
  import Tip from './Tip.svelte';

  interface Rate {
    now: number;
    prev: number | undefined;
    /** Nothing to divide by. */
    none: boolean;
    tip: string;
    /** On its own line when the content is narrow. */
    wrap?: boolean;
  }
  let { label, tip, area, now, prev, up = 'good', plus = false, center = false, rate, children }: {
    label: string;
    /** Explains the label. */
    tip?: string;
    area?: string;
    /** Undefined while loading. */
    now: number | undefined;
    /** Undefined when there is nothing to compare with. */
    prev: number | undefined;
    up?: 'good' | 'bad' | 'same';
    /** Shows the sign of a difference. */
    plus?: boolean;
    center?: boolean;
    rate?: Rate;
    children?: Snippet;
  } = $props();
</script>

<div
  class="stat"
  style:grid-area={area}
  style:justify-content={center ? 'center' : undefined}
>
  <span class="stat-l">{label}{#if tip}<Tip label="About {label}">{tip}</Tip>{/if}</span>
  {#if now === undefined}
    <span class="sk" style="width: 60%; height: 26px"></span>
  {:else}
    <span class="kv">
      <span class="stat-n">{plus ? signed(now) : now}</span>
      {#if prev !== undefined}<Delta {now} {prev} {up} />{/if}
      {#if rate}
        <span class={['rate', rate.wrap && 'wrap']}
          >Rate {#if rate.none}—{:else}<Delta
              now={rate.now}
              prev={rate.prev}
              {up}
              text="{rate.now.toFixed(1)}%"
            />{/if}<Tip label="How rate is calculated">{rate.tip}</Tip></span
        >
      {/if}
    </span>
  {/if}
  {@render children?.()}
</div>

<style>
  .rate {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: #63625c;
    font-size: 13px;
    white-space: nowrap;
  }
  .rate :global(.info) {
    margin-left: -4px;
  }
  @container col (max-width: 703.98px) {
    .wrap {
      flex-basis: 100%;
      font-size: 12px;
    }
  }
</style>
