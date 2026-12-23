<script lang="ts">
  import type { Snippet } from 'svelte';
  import { overlay } from '../focus.ts';

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } =
    $props();
  const id = $props.id();
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && onclose()} />

<div class="back" {@attach overlay}>
  <div class="scrim2" role="presentation" onclick={onclose}></div>
  <div class="card" role="dialog" aria-modal="true" aria-labelledby={id}>
    <h2 {id} style="font-size: 18px">{title}</h2>
    {@render children()}
  </div>
</div>

<style>
  .back {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }
  .scrim2 {
    position: absolute;
    inset: 0;
    background: rgba(27, 27, 24, 0.48);
  }
  .card {
    position: relative;
    width: min(480px, 100%);
    gap: 18px;
    box-shadow: 0 20px 48px rgba(0, 0, 0, 0.22);
  }
</style>
