<script lang="ts">
  import type { PlanChange, PlanInfo } from '../api.ts';

  let { changes, plans }: { changes: PlanChange[] | null; plans: PlanInfo[] } = $props();
  const uid = $props.id();

  const planName = (i: number) => {
    const p = plans[i];
    return p ? `${p.name} (${p.cycle})` : '?';
  };
  const TYPES = {
    upgrade: ['Upgrade', '#27409b'],
    downgrade: ['Downgrade', '#b4530b'],
    same_price: ['Same price', '#63625c'],
    cycle: ['Cycle only', '#63625c'],
  } as const;
</script>

<section class="tcard" aria-labelledby={uid}>
  <h4 class="tcard-title" id={uid}>Plan changes</h4>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="tcard-scroll" tabindex="0" role="region" aria-labelledby={uid}>
    {#if !changes}
      <div style="padding: 12px"><span class="sk" style="height: 80px"></span></div>
    {:else if !changes.length}
      <p class="sub" style="padding: 12px">No plan changes in this period.</p>
    {:else}
      <table class="t" aria-labelledby={uid}>
        <thead>
          <tr>
            <th scope="col" style="width: 60%">From → To</th>
            <th scope="col" class="t-col2" style="width: 22%">Type</th>
            <th scope="col" style="width: 18%; text-align: right">Merchants</th>
          </tr>
        </thead>
        <tbody>
          {#each changes as c (`${c.from}-${c.to}`)}
            {const [type, color] = $derived(TYPES[c.kind])}
            <tr>
              <td
                >{planName(c.from)} → {planName(c.to)}<span class="ty-in" style="color: {color}"
                  >{type}</span
                ></td
              >
              <td class="t-col2" style="color: {color}">{type}</td>
              <td class="n">{c.merchants}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>
</section>
