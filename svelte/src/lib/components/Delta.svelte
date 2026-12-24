<script lang="ts">
  // Change since the period just before, which has the same length. Without a
  // `text` it says how much; a rate shows its own value in the same colors.
  import { changeText } from '../format.ts';
  import Icon from './Icon.svelte';

  let { now, prev, up = 'good', text }: {
    now: number;
    prev: number | undefined;
    /** What a higher number means. */
    up?: 'good' | 'bad' | 'same';
    text?: string;
  } = $props();

  const diff = $derived(prev === undefined ? 0 : now - prev);
  const look = $derived(
    diff === 0 || up === 'same' ? 'same' : diff > 0 === (up === 'good') ? 'good' : 'bad',
  );
  const icon = $derived(diff > 0 ? 'arrowUp' : diff < 0 ? 'arrowDown' : 'minus');
  const word = $derived(diff > 0 ? 'Up' : diff < 0 ? 'Down' : 'No change');
</script>

{#if prev === undefined}
  {#if text}<b>{text}</b>{/if}
{:else if text}
  <b class={look}>{text}<Icon name={icon} size={12} stroke={2.5} /></b><span class="vh"
    >, {word.toLowerCase()} vs previous period</span
  >
{:else}
  <span class={['dl', look]}
    ><Icon name={icon} size={14} stroke={2.5} /><span class="vh">{word}</span>
    {changeText(now, prev)}<span class="vh"> vs previous period</span></span
  >
{/if}

<style>
  .dl,
  b {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .dl {
    font-size: 13px;
    font-weight: 500;
  }
  b {
    font-weight: 600;
  }
</style>
