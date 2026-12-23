<script lang="ts">
  import {
    ApiError, type SecretInfo, type SecretKind, errorText, getSecrets, setSecret,
  } from '../api.ts';
  import { dateTime } from '../format.ts';
  import Field from './Field.svelte';
  import KeyBadge from './KeyBadge.svelte';
  import Note from './Note.svelte';

  let { code, onchange }: { code: string; onchange: () => Promise<void> } = $props();

  const TITLES: Record<SecretKind, string> = {
    partner_token: 'Partner API token',
    store_info_secret: 'Store-info shared secret',
  };

  let secrets = $state.raw<SecretInfo[] | null>(null);
  let failure = $state('');
  let values = $state<Record<SecretKind, string>>({ partner_token: '', store_info_secret: '' });
  let errors = $state<Partial<Record<SecretKind, string>>>({});
  let saved = $state<SecretKind | null>(null);
  let busy = $state<SecretKind | null>(null);

  async function load() {
    try {
      secrets = await getSecrets(code);
    } catch (e) {
      failure = errorText(e);
    }
  }
  load();

  async function save(e: SubmitEvent, kind: SecretKind) {
    e.preventDefault();
    if (busy) return;
    busy = kind;
    saved = null;
    errors = {};
    try {
      await setSecret(code, kind, values[kind]);
      values[kind] = '';
      saved = kind;
      await Promise.all([load(), onchange()]);
    } catch (e) {
      const field = e instanceof ApiError ? Object.values(e.fields)[0] : undefined;
      errors = { [kind]: field ?? errorText(e) };
    } finally {
      busy = null;
    }
  }
</script>

<p class="sub">
  Jisic tests a key against the API before saving it. Saved keys are never shown again.
</p>
{#if failure}<Note kind="bad">{failure}</Note>{/if}
<div class="group narrow" style="gap: 20px">
  {#each secrets ?? [] as s (s.kind)}
    <form class="card" onsubmit={(e) => save(e, s.kind)}>
      <div class="row between">
        <h2>{TITLES[s.kind]}</h2>
        <KeyBadge secret={s} prefix="Source" />
      </div>
      {#if s.source !== 'missing'}
        <div class="row" style="gap: 28px">
          <div class="f">
            <span class="help">Current key</span>
            <span class="mono" style="font-size: 14px">•••• {s.last4}</span>
          </div>
          <div class="f">
            <span class="help">Updated</span>
            <span>{s.updated_at ? dateTime(s.updated_at) : '—'}</span>
          </div>
        </div>
      {/if}
      <div class="row nowrap" style="align-items: flex-start">
        <div style="flex: 1; min-width: 0">
          <Field
            label="New key"
            type="password"
            reveal
            autocomplete="off"
            aria-label="New {TITLES[s.kind]}"
            bind:value={values[s.kind]}
            error={errors[s.kind]}
            required
          />
        </div>
        <button class="btn p" style="margin-top: 22px" disabled={busy !== null}
          >{busy === s.kind ? 'Testing…' : 'Test & save'}</button
        >
      </div>
      {#if saved === s.kind}
        <Note kind="ok">Key works. Saved.</Note>
      {:else if s.source === 'env'}
        <Note kind="warn"
          >Using the environment variable <span class="code">{s.env_name}</span> as a test fallback.
          Save a key to store it in the database.</Note
        >
      {:else if s.source === 'missing'}
        <Note kind="bad"
          >{s.kind === 'partner_token'
            ? 'Without this key Jisic cannot sync events.'
            : 'Without this key Jisic cannot read shop emails, so internal shops are counted too.'}</Note
        >
      {/if}
    </form>
  {/each}
</div>
