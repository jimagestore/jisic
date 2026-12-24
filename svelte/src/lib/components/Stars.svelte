<script lang="ts">
  let { stars }: { stars: number } = $props();
</script>

<span class="stars" role="img" aria-label="{stars} out of 5 stars"
  >{'★'.repeat(stars)}<span>{'★'.repeat(5 - stars)}</span></span
>
