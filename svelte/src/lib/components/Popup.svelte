<script lang="ts">
  // A popover next to its button, or a bottom sheet when the content area is narrow.
  // Both the button and this component must be direct children of the same element.
  import type { Snippet } from 'svelte';
  import { overlay, trapFocus } from '../focus.ts';
  import { layout } from '../layout.svelte.ts';

  let { onclose, children }: { onclose: () => void; children: Snippet } = $props();
  let popover = $state<HTMLElement>();

  function onPointerDown(e: PointerEvent) {
    const area = popover?.parentElement;
    if (area && !area.contains(e.target as Node)) onclose();
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} onpointerdown={onPointerDown} />

{#if layout.narrow}
  <div class="sheet" {@attach overlay}>
    <div class="dp-scrim" role="presentation" onclick={onclose}></div>
    {@render children()}
  </div>
{:else}
  <div style="display: contents" bind:this={popover} {@attach trapFocus}>{@render children()}</div>
{/if}
