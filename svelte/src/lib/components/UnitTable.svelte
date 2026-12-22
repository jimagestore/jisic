<script lang="ts">
  // Editable plans or packs. Order matters: the first match wins.
  import { type Row, newRow } from '../config.ts';
  import Icon from './Icon.svelte';

  let { rows = $bindable(), noun, path, errors }: {
    rows: Row[];
    noun: 'plan' | 'pack';
    /** Where these rows are in the config, as in the server's field names. */
    path: string;
    errors: Record<string, string>;
  } = $props();

  const COLUMNS = [
    { field: 'code', label: 'Code', mono: true, width: '15%' },
    { field: 'name', label: 'Name', mono: false, width: '22%' },
    { field: 'regex_pattern', label: 'Regex on charge name', mono: true, width: 'auto' },
    { field: 'price', label: 'Price', mono: true, width: '11%' },
    { field: 'currency', label: 'Currency', mono: true, width: '11%' },
  ] as const;
</script>

{#if rows.length}
  <div style="overflow-x: auto">
    <table class="t list" style="min-width: 640px">
      <thead>
        <tr>
          {#each COLUMNS as c (c.field)}<th style="width: {c.width}">{c.label}</th>{/each}
          <th style="width: 46px"><span class="vh">Remove</span></th>
        </tr>
      </thead>
      <tbody>
        {#each rows as row, i (row.key)}
          <tr>
            {#each COLUMNS as c (c.field)}
              {const error = $derived(errors[`${path}[${i}].${c.field}`])}
              <td style="vertical-align: top">
                <input
                  class={['in', c.mono && 'mono', error && 'err']}
                  bind:value={row[c.field]}
                  aria-label="{c.label}, {noun} {i + 1}"
                  aria-invalid={error ? true : undefined}
                  inputmode={c.field === 'price' ? 'decimal' : undefined}
                  spellcheck="false"
                  autocomplete="off"
                  style="height: 34px; padding: 0 9px{c.field === 'price' ? '; text-align: right' : ''}"
                />
                {#if error}
                  <div class="emsg" style="margin-top: 4px"><Icon name="alert" size={14} />{error}</div>
                {/if}
              </td>
            {/each}
            <td style="vertical-align: top">
              <button
                class="btn x"
                type="button"
                aria-label="Remove {row.name || `${noun} ${i + 1}`}"
                onclick={() => rows.splice(i, 1)}>×</button
              >
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}
<button
  class="btn s"
  type="button"
  style="align-self: flex-start"
  onclick={() => rows.push(newRow())}>+ Add {noun}</button
>

<style>
  .x {
    width: 34px;
    height: 34px;
    padding: 0;
    justify-content: center;
    color: #63625c;
  }
</style>
