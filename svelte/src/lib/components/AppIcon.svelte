<script lang="ts">
  // The icon of an app, or its first letter when there is no usable image.
  let { name, url, size = 32, muted = false }: {
    name: string;
    url: string;
    size?: number;
    muted?: boolean;
  } = $props();

  const COLORS = ['#3652ba', '#1f9e8f', '#7a4fd0', '#b4530b', '#a12c62', '#3d7a2a'];
  let failedUrl = $state('');
  const color = $derived.by(() => {
    if (muted) return '#8a8983';
    const sum = [...name].reduce((n, c) => n + c.codePointAt(0)!, 0);
    return COLORS[sum % COLORS.length];
  });
  const radius = $derived(Math.round(size / 4));
</script>

{#if url && url !== failedUrl}
  <img
    src={url}
    alt=""
    width={size}
    height={size}
    referrerpolicy="no-referrer"
    onerror={() => (failedUrl = url)}
    style="flex: none; display: block; object-fit: cover; border-radius: {radius}px; {muted
      ? 'filter: grayscale(1); opacity: 0.7'
      : ''}"
  />
{:else}
  <span
    class="ic"
    aria-hidden="true"
    style="width: {size}px; height: {size}px; border-radius: {radius}px; font-size: {Math.round(
      size * 0.44,
    )}px; background: {color}">{[...name.replace(/^MS /, '')][0]?.toUpperCase() ?? '?'}</span
  >
{/if}
