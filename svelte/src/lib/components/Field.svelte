<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';

  type Props = Omit<HTMLInputAttributes, 'value'> & {
    label: string;
    value: string;
    help?: string;
    error?: string;
    mono?: boolean;
  };
  let { label, value = $bindable(), help, error, mono = false, ...rest }: Props = $props();
  const id = $props.id();
</script>

<div class="f">
  <label for={id}>{label}</label>
  <input
    {id}
    class={['in', mono && 'mono', error && 'err']}
    bind:value
    aria-invalid={error ? true : undefined}
    aria-describedby={error || help ? `${id}-d` : undefined}
    spellcheck={mono ? false : undefined}
    autocomplete="off"
    {...rest}
  />
  {#if error}
    <span class="emsg" id="{id}-d"><Icon name="alert" size={14} />{error}</span>
  {:else if help}
    <span class="help" id="{id}-d">{help}</span>
  {/if}
</div>
