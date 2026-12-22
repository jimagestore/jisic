<script lang="ts">
  import { moveFocus, trapFocus } from '../focus.ts';
  import { type Group, type Range, GROUPS, groupAllowed, groupName } from '../interval.ts';
  import Icon from './Icon.svelte';

  let { range, value, open = $bindable(false), onpick }: {
    range: Range;
    value: Group;
    open?: boolean;
    onpick: (group: Group) => void;
  } = $props();

  function pick(group: Group) {
    if (!groupAllowed(range, group)) return;
    open = false;
    onpick(group);
  }
</script>

<svelte:window onkeydown={(e) => open && e.key === 'Escape' && (open = false)} />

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
    <span class="dp-lbl">By {groupName(value)}</span>
    <Icon name="down" size={14} />
  </button>
  {#if open}
    <div class="dp-scrim" role="presentation" onclick={() => (open = false)}></div>
    <div
      class="gm"
      role="listbox"
      tabindex="-1"
      aria-label="Group by"
      onkeydown={(e) => moveFocus(e, '[role=option]:not([aria-disabled=true])')}
      {@attach trapFocus}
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
  {/if}
</div>
