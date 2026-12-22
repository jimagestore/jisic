<script lang="ts">
  import { type AppRow, errorText, listApps } from '../api.ts';
  import { plural, warningTexts, when } from '../format.ts';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';
  import KeyBadge from './KeyBadge.svelte';
  import Note from './Note.svelte';

  let apps = $state.raw<AppRow[] | null>(null);
  let error = $state('');

  listApps().then(
    (list) => (apps = list),
    (e) => (error = errorText(e)),
  );
</script>

<div class="row between">
  <p class="sub">
    Apps Jisic syncs from the Shopify Partner API. Archived apps stop syncing and are hidden from
    reports.
  </p>
  <a class="btn p" href="/settings/new-app"><Icon name="plus" stroke={2.2} />Add app</a>
</div>
{#if error}
  <Note kind="bad">{error}</Note>
{:else if !apps}
  <span class="sk" style="height: 200px; border-radius: 12px"></span>
{:else if !apps.length}
  <div class="card" style="align-items: center; padding: 40px 20px">
    <h2>No apps yet</h2>
    <p class="sub">Add the first app to start syncing its events.</p>
  </div>
{:else}
  <div class="card flush">
    <table class="t list" style="min-width: 860px">
      <thead>
        <tr>
          <th style="width: 30%">App</th><th>Status</th><th>Keys</th><th>Last sync</th>
          <th>Warnings</th><th><span class="vh">Open</span></th>
        </tr>
      </thead>
      <tbody>
        {#each apps as a (a.code)}
          {const href = $derived(`/settings/apps/${encodeURIComponent(a.code)}`)}
          {const warnings = $derived(warningTexts(a.warning_counts))}
          <tr>
            <td>
              <div class="row nowrap">
                <AppIcon name={a.name} url={a.icon_url} muted={a.status === 'archived'} />
                <div style="display: flex; flex-direction: column; min-width: 0">
                  <a {href} style="color: #1b1b18; font-weight: 600; text-decoration: none">{a.name}</a>
                  <span class="mono" style="color: #63625c">{a.code}</span>
                </div>
              </div>
            </td>
            <td>
              <span class={['badge', a.status === 'active' ? 'b-ok' : 'b-mute']}
                >{a.status === 'active' ? 'Active' : 'Archived'}</span
              >
            </td>
            <td>
              <div class="row nowrap" style="gap: 6px">
                {#each a.secrets as s (s.kind)}
                  <KeyBadge secret={s} prefix={s.kind === 'partner_token' ? 'Partner API' : 'Store-info'} />
                {/each}
              </div>
            </td>
            <td style="white-space: nowrap">{a.synced_at ? when(a.synced_at) : 'Not yet'}</td>
            <td>
              {#if a.sync_error}
                <span class="badge b-bad" title={a.sync_error}>Sync failed</span>
              {:else if warnings.length && a.status === 'active'}
                <span class="badge b-warn" title={warnings.join(' · ')}
                  >{plural(warnings.length, 'warning')}</span
                >
              {:else}
                <span style="color: #8a8983">—</span>
              {/if}
            </td>
            <td style="text-align: right">
              <a {href} class="btn s" aria-label="Open {a.name}">Open</a>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}
