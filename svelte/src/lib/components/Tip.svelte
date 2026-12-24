<script lang="ts">
  import type { Snippet } from 'svelte';
  let { label, children }: { label: string; children: Snippet } = $props();
  const id = $props.id();

  const WIDTH = 220;
  const EDGE = 8;
  /** Keeps the text inside the scroll area, which cuts it off at both sides. */
  function place(e: Event) {
    const button = e.currentTarget as HTMLElement;
    const { left, width } = button.getBoundingClientRect();
    const area = button.closest('.page') ?? document.documentElement;
    const areaLeft = area.getBoundingClientRect().left;
    const start = left + width / 2 - WIDTH / 2;
    const end = areaLeft + area.clientWidth - WIDTH - EDGE;
    const shift = Math.max(areaLeft + EDGE, Math.min(end, start)) - start;
    button.style.setProperty('--shift', `${shift}px`);
  }
</script>

<button
  type="button"
  class="info"
  aria-label={label}
  aria-describedby={id}
  onpointerenter={place}
  onfocus={place}
  ><svg
    width="14"
    height="14"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
    ><circle cx="12" cy="12" r="9.25" /><path d="M12 11v5.5" /><circle
      cx="12"
      cy="7.75"
      r="0.6"
      fill="currentColor"
    /></svg
  ><span class="tip" role="tooltip" {id}>{@render children()}</span></button
>
