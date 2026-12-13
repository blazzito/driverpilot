<script lang="ts">
  // Comparación entre lo instalado y lo que ofrecen las dos fuentes. Solo
  // las recomendadas se pueden marcar.
  import type { CommandError, Device, DriverOffer } from "./api";
  import { errorText } from "./errors";
  import Icon from "./Icon.svelte";
  import { install } from "./install.svelte";
  import InstallConfirm from "./InstallConfirm.svelte";
  import { tr } from "./prefs.svelte";
  import { safety } from "./safety.svelte";
  import { scan } from "./scan.svelte";
  import UpdateRow from "./UpdateRow.svelte";

  const byId = $derived(new Map((scan.devices ?? []).map((d) => [d.instanceId, d])));
  const devicesOf = (ids: string[]): Device[] => ids.map((id) => byId.get(id)).filter((d): d is Device => d !== undefined);

  const recommended = $derived(install.offered);
  const count = $derived(install.chosen.length);
  let confirming = $state(false);
  const older = $derived(scan.proposals.filter((p) => p.verdict === "olderMoreSpecific" && p.excluded === null));
  const excluded = $derived(scan.proposals.filter((p) => p.excluded !== null));

  // De Windows Update: lo que es para algo no conectado, y lo que no pasa
  // nuestras reglas (más antiguo, o genérico frente al del fabricante).
  const wuOffers = $derived(scan.wuResult?.offers ?? []);
  const absent = $derived(wuOffers.filter((o) => o.deviceIds.length === 0));
  const isProposed = (offer: DriverOffer): boolean =>
    scan.proposals.some(
      (p) => p.offer.updateId === offer.updateId || (offer.version !== null && p.offer.version === offer.version && p.deviceIds.some((id) => offer.deviceIds.includes(id))),
    );
  const rejected = $derived(wuOffers.filter((o) => o.deviceIds.length > 0 && !isProposed(o)));

  const catalogPercent = $derived(
    scan.catalogProgress && scan.catalogProgress.total > 0 ? (scan.catalogProgress.done / scan.catalogProgress.total) * 100 : 0,
  );
  const pauseMinutes = $derived(Math.ceil((scan.catalogProgress?.pauseLeft ?? 0) / 60));
  const started = $derived(scan.searching || scan.wuResult !== null || scan.catalogResult !== null || scan.wuError !== null || scan.catalogError !== null);
</script>

{#snippet notice(error: CommandError)}
  <div class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]">
    <span class="text-warn"><Icon name="warning" /></span>
    <div>
      <p>{errorText(error)}</p>
      <p class="text-xs break-all text-muted select-text">{error.detail}</p>
    </div>
  </div>
{/snippet}

{#snippet heading(text: string)}
  <p class="border-t border-line bg-surface-2 px-4 pt-3 pb-2 text-xs text-muted">{text}</p>
{/snippet}

{#if started}
  <section class="card overflow-hidden rounded-lg border border-line bg-surface">
    <h2 class="flex items-center gap-2.5 px-4 py-3 text-[13px] font-bold">
      <span class="text-ok"><Icon name="download" size={18} /></span>{tr("Actualizaciones disponibles", "Available updates")}
      <span class="font-normal text-muted tabular-nums">{recommended.length}</span>
      {#if recommended.length > 0}
        <label class="ml-auto flex items-center gap-2 font-normal">
          <input
            type="checkbox"
            class="size-4 accent-(--accent)"
            checked={count === recommended.length}
            indeterminate={count > 0 && count < recommended.length}
            disabled={install.running}
            onchange={(e) => install.toggleAll(e.currentTarget.checked)}
          />{tr("Todas", "All")}
        </label>
        <button type="button" class="button primary" disabled={count === 0 || install.running || scan.running || safety.busy !== null} onclick={() => (confirming = true)}>
          {scan.running ? tr("Espera a que termine la búsqueda", "Wait for the search to finish") : count === 0 ? tr("Actualizar", "Update") : tr(`Actualizar (${count})`, `Update (${count})`)}
        </button>
      {/if}
    </h2>

    {#if scan.searching}
      <div class="grid gap-2.5 border-t border-line px-4 py-3 text-[13px]" aria-live="polite">
        {#if scan.searchingWu}
          <div>
            <p class="text-muted">{tr("Windows Update: buscando…", "Windows Update: searching…")}</p>
            <div class="mt-1.5 h-1 overflow-hidden rounded-full bg-press"><div class="sweep h-full w-1/3 rounded-full bg-accent"></div></div>
          </div>
        {/if}
        {#if scan.searchingCatalog}
          <div>
            <p class="text-muted">
              {tr("Catalog de Microsoft:", "Microsoft Catalog:")}
              {#if scan.catalogProgress}
                <span class="tabular-nums">{tr(`${scan.catalogProgress.done} de ${scan.catalogProgress.total} dispositivos`, `${scan.catalogProgress.done} of ${scan.catalogProgress.total} devices`)}</span>
              {/if}
            </p>
            <div
              class="mt-1.5 h-1 overflow-hidden rounded-full bg-press"
              role="progressbar"
              aria-label={tr("Búsqueda en el Catalog", "Catalog search")}
              aria-valuenow={Math.round(catalogPercent)}
              aria-valuemin="0"
              aria-valuemax="100"
            >
              <div class="h-full rounded-full bg-accent transition-[width]" style:width="{catalogPercent}%"></div>
            </div>
            {#if pauseMinutes > 0}
              <p class="mt-1.5 flex items-center gap-1.5 text-warn">
                <Icon name="pause" size={14} />{tr(
                  `Microsoft pidió una pausa. Seguimos solos en ${pauseMinutes} min o menos.`,
                  `Microsoft asked for a pause. We'll continue on our own in ${pauseMinutes} min or less.`,
                )}
              </p>
            {/if}
          </div>
        {/if}
        <p class="text-xs text-muted">
          {tr("La primera vez puede tardar más de 10 minutos, porque Microsoft limita la frecuencia de las búsquedas. Los resultados aparecen según llegan; las siguientes veces será más rápido.", "The first time can take over 10 minutes, because Microsoft limits how often we can search. Results show up as they arrive, and next time will be faster.")}
        </p>
      </div>
    {/if}

    {#if recommended.length > 0}
      <ul>
        {#each recommended as p (p.offer.updateId + p.deviceIds[0])}
          <UpdateRow offer={p.offer} sources={p.sources} matchedId={p.matchedId} devices={devicesOf(p.deviceIds)} selectable />
        {/each}
      </ul>
    {:else if !scan.searching && (scan.wuResult || scan.catalogResult)}
      <p class="border-t border-line px-4 py-3 text-[13px] text-muted">
        {excluded.length > 0
          ? tr("Solo hay actualizaciones para lo que tienes excluido.", "The only updates are for things you've excluded.")
          : tr("No encontramos drivers más nuevos para los dispositivos conectados.", "We found no newer drivers for the connected devices.")}
      </p>
    {/if}

    {#if scan.wuError}{@render notice(scan.wuError)}{/if}
    {#if scan.catalogError}{@render notice(scan.catalogError)}{/if}
    {#if scan.catalogResult && scan.catalogResult.failed > 0}
      <p class="border-t border-line px-4 py-3 text-[13px] text-warn">
        {tr(
          `No se pudieron consultar ${scan.catalogResult.failed} de ${scan.catalogResult.searched} dispositivos en el Catalog. Puede faltar alguna actualización.`,
          `${scan.catalogResult.failed} of ${scan.catalogResult.searched} devices could not be looked up in the Catalog. Some updates may be missing.`,
        )}
      </p>
    {/if}
    {#if scan.catalogResult && scan.catalogResult.truncated > 0}
      <p class="border-t border-line px-4 py-3 text-[13px] text-muted">
        {tr(
          `En ${scan.catalogResult.truncated} dispositivos el Catalog tiene más resultados de los que revisamos: podría haber algo más.`,
          `For ${scan.catalogResult.truncated} devices the Catalog has more results than we check: there could be more.`,
        )}
      </p>
    {/if}
    {#if scan.wuResult?.serviceLeftOn}
      <p class="border-t border-line px-4 py-3 text-[13px] text-bad">
        {errorText({ code: "wuServiceRestore", detail: "" })}
      </p>
    {/if}
    {#if scan.wuResult?.partial}
      <p class="border-t border-line px-4 py-3 text-[13px] text-warn">
        {tr("Windows Update avisó de errores: puede faltar alguno.", "Windows Update reported errors: some may be missing.")}
      </p>
    {/if}

    {#if older.length > 0 || rejected.length > 0}
      {@render heading(tr("No recomendados: más antiguos que el instalado, o genéricos", "Not recommended: older than the installed one, or generic"))}
      <ul class="bg-surface-2">
        {#each older as p (p.offer.updateId + p.deviceIds[0])}
          <UpdateRow offer={p.offer} sources={p.sources} matchedId={p.matchedId} devices={devicesOf(p.deviceIds)} />
        {/each}
        {#each rejected as offer (offer.updateId)}
          <UpdateRow {offer} sources={[offer.source]} devices={devicesOf(offer.deviceIds)} />
        {/each}
      </ul>
    {/if}
    {#if excluded.length > 0}
      {@render heading(tr("Excluidos: cámbialo en la pestaña Exclusiones", "Excluded: change this in the Exclusions tab"))}
      <ul class="bg-surface-2">
        {#each excluded as p (p.offer.updateId + p.deviceIds[0])}
          <UpdateRow offer={p.offer} sources={p.sources} matchedId={p.matchedId} devices={devicesOf(p.deviceIds)} excluded={p.excluded} />
        {/each}
      </ul>
    {/if}
    {#if absent.length > 0}
      {@render heading(tr("Para dispositivos que no están conectados ahora", "For devices that aren't connected right now"))}
      <ul class="bg-surface-2">
        {#each absent as offer (offer.updateId)}
          <UpdateRow {offer} sources={[offer.source]} devices={[]} />
        {/each}
      </ul>
    {/if}
  </section>
{/if}

{#if confirming}<InstallConfirm onclose={() => (confirming = false)} />{/if}

<style>
  .card {
    border-top: 3px solid var(--ok);
  }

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
