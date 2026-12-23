<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';

  type Props = Omit<HTMLInputAttributes, 'value'> & {
    label: string;
    value: string;
    help?: string;
    error?: string;
    mono?: boolean;
    /** Adds a button that shows what is typed in a password field. */
    reveal?: boolean;
  };
  let { label, value = $bindable(), help, error, mono = false, reveal = false, ...rest }: Props = $props();
  const id = $props.id();
  let shown = $state(false);
  // Lines after the first one are the raw answer of an API.
  const [message, ...raw] = $derived((error ?? '').split('\n'));
</script>

<div class="f">
  <label for={id}>{label}</label>
  <div class="box">
    <input
      {id}
      class={['in', (mono || shown) && 'mono', error && 'err', reveal && 'has-eye']}
      bind:value
      aria-invalid={error ? true : undefined}
      aria-describedby={error || help ? `${id}-d` : undefined}
      spellcheck={mono || reveal ? false : undefined}
      autocomplete="off"
      {...rest}
      {...shown ? { type: 'text' } : {}}
    />
    {#if reveal}
      <button
        type="button"
        class="eye"
        aria-label="{shown ? 'Hide' : 'Show'} {rest['aria-label'] ?? label}"
        aria-controls={id}
        onclick={() => (shown = !shown)}><Icon name={shown ? 'hide' : 'traffic'} size={16} /></button
      >
    {/if}
  </div>
  {#if error}
    <div id="{id}-d">
      <span class="emsg"><Icon name="alert" size={14} />{message}</span>
      {#if raw.length}<pre>{raw.join('\n')}</pre>{/if}
    </div>
  {:else if help}
    <span class="help" id="{id}-d">{help}</span>
  {/if}
</div>

<style>
  .box {
    position: relative;
  }
  .has-eye {
    padding-right: 36px;
  }
  .eye {
    position: absolute;
    top: 0;
    right: 0;
    width: 32px;
    height: 32px;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 8px;
    background: none;
    color: #63625c;
    cursor: pointer;
  }
  .eye:hover {
    color: #1b1b18;
  }
  pre {
    margin: 6px 0 0;
    padding: 8px 10px;
    max-height: 200px;
    overflow-y: auto;
    border-radius: 8px;
    background: #fbe9e7;
    color: #8f261d;
    font: 400 12px/1.5 var(--mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
