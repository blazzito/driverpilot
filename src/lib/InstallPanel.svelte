<script lang="ts">
  // Progreso de la instalación y resumen final.
  import type { InstallProgress } from "./api";
  import { problemText } from "./categories";
  import { errorText } from "./errors";
  import Icon from "./Icon.svelte";
  import { install } from "./install.svelte";
  import { formatSize, tr } from "./prefs.svelte";
  import Restart from "./Restart.svelte";

  const results = $derived(new Map(install.report?.items.map((i) => [i.updateId, i])));
  const failed = $derived(install.report?.items.filter((i) => i.error !== null).length ?? 0);
  const done = $derived((install.report?.items.length ?? 0) - failed);

  // Segundos a partir de los que se explica la espera.
  const SLOW_CHECK = 30;
  const SLOW_INSTALL = 300;

  /** La que se está descargando o comprobando: todavía se puede dejar. */
  const skippable = (step: InstallProgress | undefined): boolean =>
    install.cancellable && step !== undefined && step.updateId === install.current && (step.stage === "downloading" || step.stage === "verifying");

  function stepText(step: InstallProgress | undefined): string {
    if (step?.stage === "discarded") return tr("No se instalará. El motivo saldrá en el resumen.", "Won't be installed. The reason will be in the summary.");
    // Ya se pasó a otra: lo suyo terminó, aunque falte el resumen.
    if (step && step.updateId !== install.current) {
      return step.stage === "installing" ? tr("Terminado", "Finished") : tr("Descargado y comprobado. En espera.", "Downloaded and checked. Waiting.");
    }
    switch (step?.stage) {
      case "downloading":
        return step.total ? tr(`Descargando ${formatSize(step.done)} de ${formatSize(step.total)}`, `Downloading ${formatSize(step.done)} of ${formatSize(step.total)}`) : tr("Descargando…", "Downloading…");
      case "verifying":
        return install.waited < SLOW_CHECK
          ? tr("Comprobando la firma y la compatibilidad…", "Checking the signature and compatibility…")
          : tr("La comprobación está tardando. Si pasa de 3 minutos, se saltará y seguirán las demás.", "The check is taking a while. If it goes over 3 minutes, it's skipped and the rest continue.");
      case "installing":
        if (install.waited >= SLOW_INSTALL) {
          return tr("Windows sigue instalándolo y está tardando más de lo normal. No apagues el PC: cortarlo a medias puede dejar el dispositivo sin driver.", "Windows is still installing it and it's taking longer than usual. Don't turn off your PC: stopping halfway can leave the device without a driver.");
        }
        return tr("Instalando… La pantalla, el sonido o la red pueden cortarse un momento.", "Installing… The screen, sound or network may drop for a moment.");
      default:
        return tr("En espera", "Waiting");
    }
  }

  const percent = (step: InstallProgress | undefined): number | null =>
    step?.stage === "downloading" && step.total ? Math.min(100, (step.done / step.total) * 100) : null;
</script>

{#if install.running || install.report || install.error}
  <section class="overflow-hidden rounded-lg border border-line bg-surface" aria-live="polite">
    <div class="flex items-center gap-2.5 px-4 py-3">
      {#if install.running}
        <span class="text-accent-text"><Icon name="download" size={18} /></span>
        <h2 class="flex-1 text-[13px] font-bold">{tr("Actualizando drivers. La app no se cerrará hasta terminar.", "Updating drivers. The app won't close until it's done.")}</h2>
        {#if install.cancellable}
          <button type="button" class="button" disabled={install.cancelling} onclick={() => install.cancel()}>{install.cancelling ? tr("Cancelando…", "Cancelling…") : tr("Cancelar", "Cancel")}</button>
        {/if}
      {:else}
        <span class={install.error || failed > 0 ? "text-warn" : "text-ok"}><Icon name={install.error || failed > 0 ? "warning" : "check"} size={18} /></span>
        <h2 class="flex-1 text-[13px] font-bold">
          {#if install.error}
            {tr("No se actualizó nada", "Nothing was updated")}
          {:else if failed === 0}
            {done === 1 ? tr("1 driver actualizado", "1 driver updated") : tr(`${done} drivers actualizados`, `${done} drivers updated`)}
          {:else}
            {tr(`Actualizados: ${done}. Sin actualizar: ${failed}.`, `Updated: ${done}. Not updated: ${failed}.`)}
          {/if}
        </h2>
        <button type="button" class="button" onclick={() => install.dismiss()}>{tr("Cerrar resumen", "Close summary")}</button>
      {/if}
    </div>

    {#if install.common}
      {@const { stage, done, total } = install.common}
      <p class="border-t border-line px-4 py-3 text-[13px] text-muted tabular-nums">
        {#if stage === "restorePoint"}
          {tr("Creando el punto de restauración. Windows puede tardar un par de minutos.", "Creating the restore point. Windows can take a couple of minutes.")}
        {:else}
          {tr("Respaldando los drivers actuales", "Backing up the current drivers")}{#if total}: {tr(`${done} de ${total}`, `${done} of ${total}`)}{/if}
        {/if}
      </p>
    {/if}

    {#if install.error}
      <div class="border-t border-line px-4 py-3 text-[13px]">
        <p>{errorText(install.error)}</p>
        <p class="mt-1 text-xs break-all text-muted select-text">{install.error.detail}</p>
      </div>
    {:else}
      <ul>
        {#each install.jobs as job (job.updateId)}
          {@const step = install.steps.get(job.updateId)}
          {@const result = results.get(job.updateId)}
          {@const progress = install.running ? percent(step) : null}
          <li class="border-t border-line px-4 py-2.5">
            <div class="flex items-center gap-3">
              <div class="min-w-0 flex-1">
                <p class="truncate font-medium">{job.name}</p>
                <p class="text-[13px] text-muted">
                  {#if result?.error}
                    <span class="text-bad">{errorText(result.error)}</span>
                  {:else if result}
                    {tr("Actualizado", "Updated")}{#if job.version}&nbsp;{tr("a la", "to")} {job.version}{/if}{#if result.reboot}. {tr("Falta reiniciar.", "Restart needed.")}{/if}
                  {:else}
                    {stepText(step)}
                  {/if}
                </p>
                {#if result?.error && result.error.code !== "skipped"}<p class="text-xs break-all text-muted select-text">{result.error.detail}</p>{/if}
                {#if result?.problem}
                  <p class="text-[13px] text-warn">{tr("Windows avisa de un problema:", "Windows reports a problem:")} {problemText(result.problem)}</p>
                {/if}
              </div>
              {#if install.running && skippable(step)}
                <button type="button" class="button" disabled={install.cancelling || install.skipped.has(job.updateId)} onclick={() => install.skip(job.updateId)}>
                  {install.skipped.has(job.updateId) ? tr("Omitiendo…", "Skipping…") : tr("Omitir", "Skip")}
                </button>
              {/if}
              {#if result}
                <span class={result.error ? "text-bad" : "text-ok"}><Icon name={result.error ? "close" : "check"} size={18} /></span>
              {/if}
            </div>
            {#if progress !== null}
              <div
                class="mt-1.5 h-1 overflow-hidden rounded-full bg-press"
                role="progressbar"
                aria-label={job.name}
                aria-valuenow={Math.round(progress)}
                aria-valuemin="0"
                aria-valuemax="100"
              >
                <div class="h-full rounded-full bg-accent" style:width="{progress}%"></div>
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}

    {#if install.report?.reboot}<Restart />{/if}
    {#if install.report?.serviceError}
      <p class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]">
        <span class="text-bad"><Icon name="warning" /></span>{errorText(install.report.serviceError)}
      </p>
    {/if}
  </section>
{/if}
