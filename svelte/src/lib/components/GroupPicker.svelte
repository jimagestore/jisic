<script lang="ts">
  import { moveFocus } from '../focus.ts';
  import { type Group, type Range, GROUPS, groupAllowed, groupName } from '../interval.ts';
  import Icon from './Icon.svelte';
  import Popup from './Popup.svelte';

  let { range, value, onpick }: {
    range: Range;
    value: Group;
    onpick: (group: Group) => void;
  } = $props();

  let open = $state(false);
  const label = $derived(GROUPS.find((g) => g.id === value)!.label);

  function pick(group: Group) {
    if (!groupAllowed(range, group)) return;
    open = false;
    onpick(group);
  }
</script>

<div class="gb-wrap">
  <button
    type="button"
    class="dp-btn"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-label="Group by: {groupName(value)}"
    onclick={() => (open = !open)}
  >
    <Icon name="bars" />
    <span class="dp-lbl">{label}</span>
    <Icon name="down" size={14} />
  </button>
  {#if open}
    <Popup onclose={() => (open = false)}>
      <div
        class="gm"
        role="listbox"
        tabindex="-1"
        aria-label="Group by"
        onkeydown={(e) => moveFocus(e, '[role=option]:not([aria-disabled=true])')}
      >
        <div class="gm-h" aria-hidden="true">Group by</div>
        {#each GROUPS as g (g.id)}
          {const allowed = $derived(groupAllowed(range, g.id))}
          <div
            role="option"
            class="gm-opt"
            tabindex={g.id === value ? 0 : -1}
            data-autofocus={g.id === value ? '' : undefined}
            aria-selected={g.id === value}
            aria-disabled={!allowed}
            onclick={() => pick(g.id)}
            onkeydown={(e) => {
              if (e.key !== 'Enter' && e.key !== ' ') return;
              e.preventDefault();
              pick(g.id);
            }}
          >
            <span class="gm-ck" aria-hidden="true">{g.id === value ? '✓' : ''}</span>{g.label}
          </div>
        {/each}
      </div>
    </Popup>
  {/if}
</div>
