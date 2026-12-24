<script lang="ts">
  // Four numbers of our own app, then the same numbers of every app.
  import type { StarGroup } from '../api.ts';
  import Icon from './Icon.svelte';
  import NumberCard from './NumberCard.svelte';

  let { stars, title, apps }: {
    stars: StarGroup['stars'];
    title: string;
    /** Null while loading. */
    apps: StarGroup['apps'] | null;
  } = $props();
  const uid = $props.id();

  /** More bad reviews are bad. A review with 3 or 4 stars is neither. */
  const more = $derived(({ '5': 'good', '3-4': 'same', '1-2': 'bad' } as const)[stars]);
  const fewer = $derived(({ '5': 'bad', '3-4': 'same', '1-2': 'good' } as const)[stars]);
  const own = $derived(apps?.find((a) => a.own));
  /** Apps with the same numbers stay in the order of the config. */
  const sorted = $derived(apps?.toSorted((a, b) => b.current.gain - a.current.gain) ?? []);

  const CARDS = [
    { key: 'gain', label: 'Gain', tip: 'New + Back from archived' },
    { key: 'new', label: 'New', tip: 'Reviews posted in the period' },
    {
      key: 'back',
      label: 'Back from archived',
      tip: 'Reviews archived before that reappeared in the period',
    },
    {
      key: 'archived',
      label: 'Archived',
      tip: 'Reviews that disappeared from the App Store by the end of the period',
    },
  ] as const;
</script>

<section aria-labelledby={uid}>
  <h2 id={uid}>{title}</h2>
  <div class="kp4">
    {#each CARDS as c (c.key)}
      <NumberCard
        area={c.key}
        label={c.label}
        tip={c.tip}
        up={c.key === 'archived' ? fewer : more}
        now={own?.current[c.key]}
        prev={own?.prev[c.key]}
      />
    {/each}
  </div>
  <div class="tcard">
    {#if apps}
      <table class="t" aria-labelledby={uid}>
        <thead>
          <tr>
            <th scope="col">App</th>
            <th scope="col" class="num sorted" aria-sort="descending"
              ><span>Gain<Icon name="arrowDown" size={12} stroke={2.5} /></span></th
            >
            <th scope="col" class="num">New</th>
            <th scope="col" class="num">Back</th>
            <th scope="col" class="num">Archived</th>
          </tr>
        </thead>
        <tbody>
          {#each sorted as a (a.handle)}
            <tr class={[a.own && 'own']}>
              <td class="app">{a.name}</td>
              <td class="num">{a.current.gain}</td>
              <td class="num">{a.current.new}</td>
              <td class="num">{a.current.back}</td>
              <td class="num">{a.current.archived}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {:else}
      <div style="padding: 12px"><span class="sk" style="height: 140px"></span></div>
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
  .kp4 {
    display: grid;
    gap: 12px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-areas: 'gain gain' 'new back' 'archived archived';
  }
  @container col (min-width: 704px) {
    .kp4 {
      grid-template-columns: repeat(4, minmax(0, 1fr));
      grid-template-areas: 'gain new back archived';
    }
  }
  /* This table keeps its heading and all of its columns at every width. */
  .tcard thead {
    position: static;
    width: auto;
    height: auto;
    overflow: visible;
    clip-path: none;
  }
  .t .num {
    width: 64px;
    text-align: right;
    white-space: nowrap;
  }
  .sorted {
    color: #1b1b18;
  }
  .sorted span {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  .own {
    font-weight: 600;
  }
  .app {
    overflow-wrap: anywhere;
  }
  @container col (max-width: 559.98px) {
    .t th,
    .t td {
      padding: 10px 8px;
    }
    .t .num {
      width: 48px;
    }
  }
</style>
