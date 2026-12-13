<script lang="ts">
  // Lo que ofrece Windows Update. Solo informa: aún no se puede instalar.
  import type { Device, DriverOffer } from "./api";
  import Icon from "./Icon.svelte";
  import { formatDate, formatSize, tr } from "./prefs.svelte";
  import { scan } from "./scan.svelte";

  const byId = $derived(new Map((scan.devices ?? []).map((d) => [d.instanceId, d])));
  const offers = $derived(
    (scan.wuResult?.offers ?? []).map((offer) => ({
      offer,
      devices: offer.deviceIds.map((id) => byId.get(id)).filter((d): d is Device => d !== undefined),
    })),
  );
  const present = $derived(offers.filter((o) => o.devices.length > 0));
  const absent = $derived(offers.filter((o) => o.devices.length === 0));

  const failure = $derived.by(() => {
    switch (scan.wuError?.code) {
      case undefined:
        return null;
      case "offline":
        return tr("Sin conexión con Windows Update. Revisa tu internet y vuelve a escanear.", "Can't reach Windows Update. Check your internet connection and scan again.");
      case "wuDisabled":
        return tr("Windows Update se deshabilitó antes de terminar la búsqueda.", "Windows Update was disabled before the search finished.");
      case "wuStatus":
        return tr("No se pudo leer el estado de Windows Update, así que no buscamos ahí.", "Could not read the Windows Update status, so we didn't search there.");
      default:
        return tr("Windows Update no pudo completar la búsqueda.", "Windows Update could not complete the search.");
    }
  });
</script>

{#snippet row(offer: DriverOffer, name: string, installed: string | null, more: number)}
  <li class="grid grid-cols-[minmax(0,1fr)_minmax(0,250px)_100px_80px] items-center gap-3 border-t border-line px-4 py-2.5">
    <div class="min-w-0">
      <p class="flex items-center gap-2">
        <span class="truncate font-medium" title={name}>{name}</span>
        {#if more > 0}<span class="flex-none text-[13px] text-muted">{tr(`y ${more} más`, `and ${more} more`)}</span>{/if}
        {#if offer.optional}
          <span class="flex-none rounded-full bg-accent/20 px-2 py-0.5 text-xs text-accent-text">{tr("Opcional", "Optional")}</span>
        {/if}
      </p>
      <p class="truncate text-xs text-muted" title={offer.title}>{offer.title}</p>
    </div>
    <span class="flex min-w-0 items-center gap-1.5 text-[13px] tabular-nums">
      {#if installed}
        <span class="truncate text-muted">{installed}</span>
        <span class="text-muted" aria-label={tr("a", "to")}>→</span>
      {/if}
      <span class="truncate font-medium">{offer.version ?? tr("Versión no indicada", "Version not stated")}</span>
    </span>
    <span class="text-right text-[13px] whitespace-nowrap text-muted">{offer.date ? formatDate(offer.date) : "—"}</span>
    <span class="text-right text-[13px] whitespace-nowrap text-muted">{offer.size === null ? "—" : formatSize(offer.size)}</span>
  </li>
{/snippet}

{#if scan.searching || scan.wuResult || failure}
  <section class="overflow-hidden rounded-lg border border-line bg-surface" aria-busy={scan.searching}>
    <h2 class="flex items-center gap-2.5 px-4 py-3 text-[13px] font-bold">
      <Icon name="download" size={18} />{tr("Drivers en Windows Update", "Drivers on Windows Update")}
      {#if scan.wuResult}<span class="font-normal text-muted">{present.length}</span>{/if}
    </h2>

    <div aria-live="polite">
      {#if scan.searching}
        <div class="border-t border-line px-4 py-3 text-[13px] text-muted">
          <p>{tr("Buscando… suele tardar alrededor de un minuto. Puedes revisar tus dispositivos mientras tanto.", "Searching… this usually takes about a minute. You can look at your devices meanwhile.")}</p>
          <div class="mt-2 h-1 overflow-hidden rounded-full bg-press"><div class="sweep h-full w-1/3 rounded-full bg-accent"></div></div>
        </div>
      {:else if failure}
        <div class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]">
          <span class="text-warn"><Icon name="warning" /></span>
          <div>
            <p>{failure}</p>
            <p class="text-xs break-all text-muted select-text">{scan.wuError?.detail}</p>
          </div>
        </div>
      {:else if present.length === 0}
        <p class="border-t border-line px-4 py-3 text-[13px] text-muted">
          {tr("No ofrece drivers nuevos para los dispositivos conectados.", "It has no new drivers for the connected devices.")}
        </p>
      {/if}
      {#if !scan.searching && scan.wuResult?.partial}
        <p class="border-t border-line px-4 py-3 text-[13px] text-warn">
          {tr("Windows Update avisó de errores: puede faltar alguno.", "Windows Update reported errors: some may be missing.")}
        </p>
      {/if}
    </div>

    {#if present.length > 0}
      <ul>
        {#each present as { offer, devices } (offer.updateId)}
          {@render row(offer, devices[0]?.name ?? offer.title, devices[0]?.driver?.version ?? null, devices.length - 1)}
        {/each}
      </ul>
    {/if}
    {#if absent.length > 0}
      <p class="border-t border-line bg-surface-2 px-4 pt-3 pb-2 text-xs text-muted">
        {tr("Para dispositivos que no están conectados ahora", "For devices that aren't connected right now")}
      </p>
      <ul class="bg-surface-2">
        {#each absent as { offer } (offer.updateId)}
          {@render row(offer, offer.model ?? offer.title, null, 0)}
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .sweep {
    animation: sweep 1.6s ease-in-out infinite;
  }

  @keyframes sweep {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(300%);
    }
  }
</style>
