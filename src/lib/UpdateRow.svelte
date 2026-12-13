<script lang="ts">
  import type { Device, DriverOffer, ExclusionReason, Source } from "./api";
  import { exclusions, reasonText } from "./exclusions.svelte";
  import { errorText } from "./errors";
  import Icon from "./Icon.svelte";
  import { install } from "./install.svelte";
  import { formatDate, formatSize, tr } from "./prefs.svelte";

  let { offer, sources, devices, matchedId, excluded = null, selectable = false }: { offer: DriverOffer; sources: Source[]; devices: Device[]; matchedId?: string; excluded?: ExclusionReason | null; selectable?: boolean } = $props();
  let open = $state(false);
  const id = $props.id();

  const installed = $derived(devices[0]?.driver ?? null);
  const name = $derived(devices[0]?.name ?? offer.model ?? offer.title);
  const version = $derived(offer.version ?? tr("Versión no indicada", "Version not stated"));

  const facts = $derived(
    [
      [tr("Instalado", "Installed"), installed ? [installed.provider, installed.version, installed.date && formatDate(installed.date)].filter(Boolean).join(" · ") : null],
      [tr("Disponible", "Available"), [offer.provider, offer.version, offer.date && formatDate(offer.date)].filter(Boolean).join(" · ")],
      [tr("Ficha", "Entry"), offer.title],
      [tr("Coincide por", "Matched by"), matchedId],
      [tr("ID de actualización", "Update ID"), offer.updateId],
    ].filter((f): f is [string, string] => Boolean(f[1])),
  );
</script>

<li class="border-t border-line">
  <div class="flex items-stretch transition-colors hover:bg-hover">
    {#if selectable}
      <label class="flex flex-none items-center pl-4">
        <input
          type="checkbox"
          class="size-4 accent-(--accent)"
          aria-label={tr(`Actualizar ${name}`, `Update ${name}`)}
          checked={install.selected.has(offer.updateId)}
          disabled={install.running}
          onchange={(e) => install.toggle(offer.updateId, e.currentTarget.checked)}
        />
      </label>
    {/if}
    <button
      type="button"
      class="grid min-w-0 flex-1 grid-cols-[16px_minmax(0,1fr)_minmax(0,230px)_90px_70px] items-center gap-3 px-4 py-2.5 text-left focus-visible:outline-offset-[-2px]"
      aria-expanded={open}
      aria-controls={id}
      onclick={() => (open = !open)}
    >
      <span class={["text-muted transition-transform", open && "rotate-90"]}><Icon name="chevron" size={14} /></span>
      <span class="min-w-0">
        <span class="flex items-center gap-2">
          <span class="truncate font-medium" title={name}>{name}</span>
          {#if devices.length > 1}<span class="flex-none text-[13px] text-muted">×{devices.length}</span>{/if}
        </span>
        <span class="mt-0.5 flex items-center gap-1.5 text-xs text-muted">
          {#each sources as source (source)}
            <span class="flex-none rounded-full bg-press px-2 py-px">{source === "catalog" ? "Catalog" : "Windows Update"}</span>
          {/each}
          {#if offer.optional}<span class="flex-none rounded-full bg-accent/20 px-2 py-px text-accent-text">{tr("Opcional", "Optional")}</span>{/if}
          {#if excluded}<span class="flex-none rounded-full bg-press px-2 py-px">{reasonText(excluded)}</span>{/if}
          <span class="truncate">{offer.provider}</span>
        </span>
      </span>
      <span class="min-w-0 text-[13px] tabular-nums">
        <span class="block truncate font-medium" title={version}>{version}</span>
        {#if installed?.version}
          <span class="block truncate text-xs text-muted" title={installed.version}>{tr("Tienes", "You have")} {installed.version}</span>
        {/if}
      </span>
      <span class="text-right text-[13px] whitespace-nowrap text-muted">{offer.date ? formatDate(offer.date) : "—"}</span>
      <span class="text-right text-[13px] whitespace-nowrap text-muted">{offer.size === null ? "—" : formatSize(offer.size)}</span>
    </button>
  </div>

  {#if open}
    <div {id} class="bg-surface-2 py-3 pr-4 pl-11 text-[13px]">
      <dl class="grid grid-cols-[150px_minmax(0,1fr)] gap-x-3 gap-y-1 select-text">
        {#each facts as [term, value] (term)}
          <dt class="text-muted">{term}</dt>
          <dd class="break-words">{value}</dd>
        {/each}
      </dl>
      {#if devices[0] && !excluded}
        {@const device = devices[0]}
        <button type="button" class="button mt-3" disabled={exclusions.saving} onclick={() => exclusions.addDevice(device)}>
          <Icon name="block" size={14} />{tr("No actualizar este dispositivo", "Don't update this device")}
        </button>
        {#if exclusions.error}<p role="alert" class="mt-2 text-bad">{errorText(exclusions.error)}</p>{/if}
      {/if}
    </div>
  {/if}
</li>
