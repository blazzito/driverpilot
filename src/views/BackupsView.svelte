<script lang="ts">
  import { onMount } from "svelte";
  import { api, toCommandError, type Backup } from "../lib/api";
  import Confirm from "../lib/Confirm.svelte";
  import { errorText } from "../lib/errors";
  import History from "../lib/History.svelte";
  import Icon from "../lib/Icon.svelte";
  import { install } from "../lib/install.svelte";
  import { formatDate, formatDateTime, formatSize, tr } from "../lib/prefs.svelte";
  import { safety } from "../lib/safety.svelte";

  type Question = { kind: "restore" } | { kind: "backup"; drivers: number; size: number } | { kind: "delete"; backup: Backup };

  let question = $state.raw<Question | null>(null);
  let estimating = $state(false);
  let open = $state<string | null>(null);

  // Al volver de la ventana de Windows, la protección pudo cambiar.
  const refresh = (): void => {
    if (!safety.busy) void safety.refresh();
  };
  onMount(refresh);

  const status = $derived(safety.restore);
  const elevated = $derived(status?.elevated ?? false);
  const busy = $derived(safety.busy !== null || install.running || estimating);
  const lastPoint = $derived(status?.points?.[0] ?? null);

  async function askBackup(): Promise<void> {
    estimating = true;
    safety.backupError = null;
    try {
      const estimate = await api.estimateBackup();
      if (!question && !safety.busy) question = { kind: "backup", ...estimate };
    } catch (e) {
      safety.backupError = toCommandError(e);
    } finally {
      estimating = false;
    }
  }
</script>

<svelte:window onfocus={refresh} />

{#snippet problem(text: string)}
  <p role="alert" class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]">
    <span class="text-bad"><Icon name="warning" /></span>{text}
  </p>
{/snippet}

<div class="min-h-0 flex-1 space-y-3 overflow-y-auto px-5 pb-5">
  {#if status && !elevated}
    <div class="flex max-w-3xl gap-3 rounded-lg border border-warn/40 bg-[color-mix(in_srgb,var(--warn)_10%,var(--surface))] p-3 px-4 text-[13px]">
      <span class="mt-0.5 text-warn"><Icon name="warning" size={18} /></span>
      <div>
        <p class="font-semibold">{tr("La app no tiene permisos de administrador", "The app doesn't have administrator rights")}</p>
        <p class="text-muted">{tr("Windows los pide para crear puntos de restauración y respaldos. Ciérrala y ábrela como administrador.", "Windows requires them to create restore points and backups. Close it and open it as administrator.")}</p>
      </div>
    </div>
  {/if}

  <History />

  <section class="max-w-3xl overflow-hidden rounded-lg border border-line bg-surface">
    <div class="flex items-center gap-3 px-4 py-3">
      <span class="text-accent-text"><Icon name="shield" size={20} /></span>
      <div class="min-w-0 flex-1">
        <h2 class="font-semibold">{tr("Punto de restauración de Windows", "Windows restore point")}</h2>
        <p class="text-[13px] text-muted">
          {tr("Guarda el estado del sistema para volver atrás si algo falla. No toca tus archivos personales.", "Saves the system state so you can go back if something fails. It doesn't touch your personal files.")}
        </p>
      </div>
      <button
        type="button"
        class="button primary"
        disabled={!elevated || status?.protection !== "on" || busy}
        onclick={() => (question = { kind: "restore" })}
      >
        {safety.busy === "restore" ? tr("Creando…", "Creating…") : tr("Crear punto", "Create point")}
      </button>
    </div>
    {#if status?.protection === "off"}
      <div class="flex items-center gap-3 border-t border-line px-4 py-3 text-[13px]">
        <span class="text-warn"><Icon name="warning" /></span>
        <p class="flex-1">
          {tr("Protección del sistema está desactivada: sin ella, Windows no crea puntos de restauración. Actívala para la unidad del sistema.", "System Protection is off: without it, Windows doesn't create restore points. Turn it on for the system drive.")}
        </p>
        <button type="button" class="button" disabled={!elevated} onclick={() => safety.openSystemProtection()}>{tr("Abrir ajuste de Windows", "Open Windows setting")}</button>
      </div>
    {:else if status?.protection === "blockedByPolicy"}
      <p class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]">
        <span class="text-warn"><Icon name="warning" /></span>{tr("Una directiva de este PC desactiva los puntos de restauración.", "A policy on this PC turns restore points off.")}
      </p>
    {/if}
    {#if safety.busy === "restore"}
      <p class="border-t border-line px-4 py-3 text-[13px] text-muted" aria-live="polite">{tr("Windows puede tardar un par de minutos. La app no se cerrará hasta terminar.", "Windows can take a couple of minutes. The app won't close until it's done.")}</p>
    {:else if safety.restoreError}
      {@render problem(errorText(safety.restoreError))}
    {:else if safety.created}
      <p class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]" aria-live="polite">
        <span class="text-ok"><Icon name="check" /></span>{tr("Punto de restauración creado y comprobado.", "Restore point created and verified.")}
      </p>
    {/if}
    {#if lastPoint}
      <p class="border-t border-line px-4 py-3 text-[13px] text-muted">
        {tr("Último:", "Latest:")}
        <span class="text-text">{lastPoint.description}</span>{#if lastPoint.created}&nbsp;· {formatDateTime(lastPoint.created)}{/if}
      </p>
    {:else if status?.points}
      <p class="border-t border-line px-4 py-3 text-[13px] text-muted">{tr("Windows no tiene ningún punto de restauración.", "Windows has no restore points.")}</p>
    {/if}
  </section>

  <section class="max-w-3xl overflow-hidden rounded-lg border border-line bg-surface">
    <div class="flex items-center gap-3 px-4 py-3">
      <span class="text-accent-text"><Icon name="archive" size={20} /></span>
      <div class="min-w-0 flex-1">
        <h2 class="font-semibold">{tr("Respaldo de drivers", "Driver backup")}</h2>
        <p class="text-[13px] text-muted">
          {tr("Copia los drivers de fabricante que usas ahora. Los que vienen con Windows ya están siempre en el sistema.", "Copies the manufacturer drivers you use now. The ones that come with Windows are always in the system.")}
        </p>
      </div>
      <button type="button" class="button primary" disabled={!elevated || busy} onclick={askBackup}>
        {safety.busy === "backup" ? tr("Respaldando…", "Backing up…") : estimating ? tr("Calculando…", "Calculating…") : tr("Respaldar todos", "Back up all")}
      </button>
    </div>
    {#if safety.busy === "backup"}
      <div class="border-t border-line px-4 py-3 text-[13px] text-muted" aria-live="polite">
        {#if safety.progress}
          {@const percent = (safety.progress.done / safety.progress.total) * 100}
          <p class="tabular-nums">{tr(`${safety.progress.done} de ${safety.progress.total} drivers`, `${safety.progress.done} of ${safety.progress.total} drivers`)}</p>
          <div
            class="mt-1.5 h-1 overflow-hidden rounded-full bg-press"
            role="progressbar"
            aria-label={tr("Respaldo de drivers", "Driver backup")}
            aria-valuenow={Math.round(percent)}
            aria-valuemin="0"
            aria-valuemax="100"
          >
            <div class="h-full rounded-full bg-accent transition-[width]" style:width="{percent}%"></div>
          </div>
        {:else}
          {tr("Preparando…", "Preparing…")}
        {/if}
      </div>
    {:else if safety.backupError}
      {@render problem(errorText(safety.backupError))}
    {/if}

    {#if safety.listError}{@render problem(errorText(safety.listError))}{/if}

    {#each safety.backups ?? [] as backup (backup.id)}
      <div class="border-t border-line">
        <div class="flex items-center gap-3 pr-4">
          <button
            type="button"
            class="flex min-w-0 flex-1 items-center gap-3 px-4 py-2.5 text-left hover:bg-hover focus-visible:outline-offset-[-2px]"
            aria-expanded={open === backup.id}
            onclick={() => (open = open === backup.id ? null : backup.id)}
          >
            <span class={["text-muted transition-transform", open === backup.id && "rotate-90"]}><Icon name="chevron" size={14} /></span>
            <span class="min-w-0">
              <span class="block font-medium">{formatDateTime(backup.created)}</span>
              <span class="block text-[13px] text-muted">
                {backup.drivers.length === 1 ? "1 driver" : `${backup.drivers.length} drivers`} · {formatSize(backup.size)}
                {#if backup.failed.length > 0}
                  <span class="text-warn">· {tr("incompleto", "incomplete")}</span>
                {/if}
              </span>
            </span>
          </button>
          <button
            type="button"
            class="button"
            disabled={!elevated || busy}
            aria-label={tr(`Borrar el respaldo del ${formatDateTime(backup.created)}`, `Delete the backup from ${formatDateTime(backup.created)}`)}
            onclick={() => (question = { kind: "delete", backup })}>{tr("Borrar", "Delete")}</button
          >
        </div>
        {#if open === backup.id}
          <ul class="bg-surface-2 py-2 pr-4 pl-11 text-[13px] select-text">
            {#each backup.drivers as driver (driver.infName)}
              <li class="py-1">
                {driver.devices.join(", ")}
                <span class="block text-xs text-muted">{[driver.provider, driver.version, driver.date && formatDate(driver.date), driver.originalInf].filter(Boolean).join(" · ")}</span>
              </li>
            {/each}
            {#if backup.failed.length > 0}
              <li class="py-1 text-warn">{tr("Sin respaldo:", "Not backed up:")} {backup.failed.join(", ")}</li>
            {/if}
          </ul>
        {/if}
      </div>
    {:else}
      {#if safety.backups}
        <p class="border-t border-line px-4 py-3 text-[13px] text-muted">{tr("Todavía no hay respaldos.", "There are no backups yet.")}</p>
      {/if}
    {/each}
  </section>
</div>

{#if question?.kind === "restore"}
  <Confirm title={tr("¿Crear un punto de restauración?", "Create a restore point?")} action={tr("Crear punto", "Create point")} onconfirm={() => safety.createRestorePoint()} onclose={() => (question = null)}>
    {tr("Windows guardará el estado actual del sistema. Si se queda sin espacio para esto, borra los puntos más antiguos.", "Windows will save the current system state. If it runs out of space for this, it deletes the oldest points.")}
  </Confirm>
{:else if question?.kind === "backup"}
  <Confirm title={tr("¿Respaldar los drivers?", "Back up the drivers?")} action={tr("Respaldar", "Back up")} onconfirm={() => safety.createBackup()} onclose={() => (question = null)}>
    {tr(`Son ${question.drivers} drivers y ocuparán unos ${formatSize(question.size)}. Solo se copian: no cambia nada de lo instalado.`, `${question.drivers} drivers, about ${formatSize(question.size)}. They're only copied: nothing installed changes.`)}
  </Confirm>
{:else if question?.kind === "delete"}
  {@const backup = question.backup}
  <Confirm title={tr("¿Borrar este respaldo?", "Delete this backup?")} action={tr("Borrar", "Delete")} danger onconfirm={() => safety.deleteBackup(backup.id)} onclose={() => (question = null)}>
    {tr(`Es del ${formatDateTime(backup.created)} y ocupa ${formatSize(backup.size)}. No se puede recuperar. Las actualizaciones que lo usan quizá no se puedan revertir.`, `It's from ${formatDateTime(backup.created)} and takes ${formatSize(backup.size)}. It can't be recovered. Updates that rely on it may no longer be revertible.`)}
  </Confirm>
{/if}
