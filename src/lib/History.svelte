<script lang="ts">
  // Lo que se actualizó, con la opción de volver al driver anterior.
  import type { DriverVersion, HistoryEntry } from "./api";
  import Confirm from "./Confirm.svelte";
  import { problemText } from "./categories";
  import { errorText } from "./errors";
  import Icon from "./Icon.svelte";
  import { install } from "./install.svelte";
  import { formatDate, formatDateTime, prefs, tr } from "./prefs.svelte";
  import Restart from "./Restart.svelte";
  import { safety } from "./safety.svelte";
  import { scan } from "./scan.svelte";

  const FIRST = 10;

  let asking = $state.raw<HistoryEntry | null>(null);
  let wanted = $state(prefs.restorePoint);
  let open = $state<string | null>(null);
  let all = $state(false);

  const elevated = $derived(safety.restore?.elevated ?? false);
  const canRestore = $derived(safety.restore?.protection === "on");
  const busy = $derived(safety.busy !== null || install.running || scan.running);
  const entries = $derived(safety.history ?? []);
  const shown = $derived(all ? entries : entries.slice(0, FIRST));

  const keyOf = (e: HistoryEntry): string => `${e.date} ${e.updateId}`;
  const nameOf = (e: HistoryEntry): string => e.changes[0]?.name ?? e.title;
  const version = (d: DriverVersion | null): string => d?.version ?? tr("sin driver", "no driver");
  const detail = (d: DriverVersion | null): string => (d ? [d.version, d.provider, d.date && formatDate(d.date)].filter(Boolean).join(" · ") : tr("Sin driver", "No driver"));

  // Una más nueva del mismo dispositivo: hay que deshacer primero esa.
  const revertible = (e: HistoryEntry): boolean =>
    e.changes.length > 0 &&
    e.state !== "reverted" &&
    !entries
      .slice(0, entries.indexOf(e))
      .some((newer) => newer.state !== "reverted" && newer.changes.some((c) => e.changes.some((own) => own.instanceId === c.instanceId)));

  function stateOf(e: HistoryEntry): { text: string; tone: string } {
    switch (e.state) {
      case "installed":
        return { text: tr("Instalado", "Installed"), tone: "text-ok" };
      case "reverted":
        return { text: e.reverted ? tr(`Revertido el ${formatDateTime(e.reverted)}`, `Reverted on ${formatDateTime(e.reverted)}`) : tr("Revertido", "Reverted"), tone: "text-muted" };
      case "failed":
        return { text: tr("No se instaló bien", "Didn't install correctly"), tone: "text-bad" };
      default:
        return { text: tr("Se interrumpió", "Interrupted"), tone: "text-warn" };
    }
  }

  const stageText = $derived.by(() => {
    switch (safety.stage?.stage) {
      case "restorePoint":
        return tr("Creando el punto de restauración. Windows puede tardar un par de minutos.", "Creating the restore point. Windows can take a couple of minutes.");
      case "backup":
        return tr("Respaldando el driver que se va a quitar…", "Backing up the driver being removed…");
      case "reverting":
        return tr("Volviendo al driver anterior… El dispositivo puede dejar de responder un momento.", "Going back to the previous driver… The device may stop responding for a moment.");
      default:
        return tr("Comprobando el driver anterior…", "Checking the previous driver…");
    }
  });

  function ask(entry: HistoryEntry): void {
    wanted = prefs.restorePoint;
    asking = entry;
  }
</script>

<section class="max-w-3xl overflow-hidden rounded-lg border border-line bg-surface">
  <div class="flex items-center gap-3 px-4 py-3">
    <span class="text-accent-text"><Icon name="history" size={20} /></span>
    <div>
      <h2 class="font-semibold">{tr("Drivers actualizados", "Updated drivers")}</h2>
      <p class="text-[13px] text-muted">{tr("Si algo empezó a fallar tras actualizar, aquí puedes volver al driver anterior.", "If something started failing after an update, you can go back to the previous driver here.")}</p>
    </div>
  </div>

  {#if safety.busy === "revert"}
    <p class="border-t border-line px-4 py-3 text-[13px] text-muted" aria-live="polite">{stageText}</p>
  {:else if safety.revertError}
    <div role="alert" class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]">
      <span class="text-bad"><Icon name="warning" /></span>
      <div>
        <p>{errorText(safety.revertError)}</p>
        <p class="mt-1 text-xs break-all text-muted select-text">{safety.revertError.detail}</p>
      </div>
    </div>
  {:else if safety.reverted}
    <div class="flex gap-2.5 border-t border-line px-4 py-3 text-[13px]" aria-live="polite">
      <span class="text-ok"><Icon name="check" /></span>
      <div>
        <p>{tr("Volviste al driver anterior.", "You're back on the previous driver.")}</p>
        {#if safety.reverted.problem}<p class="text-warn">{tr("Windows avisa de un problema:", "Windows reports a problem:")} {problemText(safety.reverted.problem)}</p>{/if}
      </div>
    </div>
    {#if safety.reverted.reboot}<Restart />{/if}
  {/if}

  {#each shown as entry (keyOf(entry))}
    {@const state = stateOf(entry)}
    {@const expanded = open === keyOf(entry)}
    <div class="border-t border-line">
      <div class="flex items-center gap-3 pr-4 transition-colors hover:bg-hover">
        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-3 px-4 py-2.5 text-left focus-visible:outline-offset-[-2px]"
          aria-expanded={expanded}
          onclick={() => (open = expanded ? null : keyOf(entry))}
        >
          <span class={["text-muted transition-transform", expanded && "rotate-90"]}><Icon name="chevron" size={14} /></span>
          <span class="min-w-0">
            <span class="block truncate font-medium" title={nameOf(entry)}>{nameOf(entry)}{#if entry.changes.length > 1}<span class="text-muted">&nbsp;{tr(`y ${entry.changes.length - 1} más`, `and ${entry.changes.length - 1} more`)}</span>{/if}</span>
            <span class="block text-[13px] text-muted tabular-nums">
              {#if entry.changes[0]}{version(entry.changes[0].before)} → {version(entry.changes[0].after)} ·{/if}
              <span class={state.tone}>{state.text}</span>
            </span>
          </span>
        </button>
        <span class="flex-none text-[13px] text-muted">{formatDateTime(entry.date)}</span>
        {#if revertible(entry)}
          <button type="button" class="button" disabled={!elevated || busy} aria-label={tr(`Volver al driver anterior de ${nameOf(entry)}`, `Go back to the previous driver of ${nameOf(entry)}`)} onclick={() => ask(entry)}>{tr("Revertir", "Revert")}</button>
        {/if}
      </div>
      {#if expanded}
        <div class="space-y-2 bg-surface-2 py-3 pr-4 pl-11 text-[13px] select-text">
          {#each entry.changes as change (change.instanceId)}
            <div>
              <p>{change.name}</p>
              <p class="text-xs text-muted">{tr("Antes:", "Before:")} {detail(change.before)}</p>
              <p class="text-xs text-muted">{tr("Después:", "After:")} {detail(change.after)}</p>
            </div>
          {:else}
            <p class="text-muted">{tr("No cambió ningún driver.", "No driver changed.")}</p>
          {/each}
          <p class="text-xs text-muted">
            {entry.source === "catalog" ? tr("Del Catalog de Microsoft", "From the Microsoft Catalog") : tr("De Windows Update", "From Windows Update")}{#if entry.restorePoint !== null}&nbsp;· {tr(`Punto de restauración n.º ${entry.restorePoint}`, `Restore point no. ${entry.restorePoint}`)}{/if}
          </p>
        </div>
      {/if}
    </div>
  {:else}
    {#if safety.history}
      <p class="border-t border-line px-4 py-3 text-[13px] text-muted">{tr("Todavía no has actualizado ningún driver.", "You haven't updated any drivers yet.")}</p>
    {/if}
  {/each}
  {#if !all && entries.length > FIRST}
    <button type="button" class="w-full border-t border-line px-4 py-2.5 text-[13px] text-accent-text hover:bg-hover focus-visible:outline-offset-[-2px]" onclick={() => (all = true)}>{tr(`Ver los ${entries.length}`, `Show all ${entries.length}`)}</button>
  {/if}
</section>

{#if asking}
  {@const entry = asking}
  <Confirm title={tr("¿Volver al driver anterior?", "Go back to the previous driver?")} action={tr("Revertir", "Revert")} onconfirm={() => safety.revert(entry, wanted && canRestore)} onclose={() => (asking = null)}>
    <ul class="max-h-48 space-y-1 overflow-y-auto rounded-md border border-line bg-surface-2 px-3 py-2 text-text">
      {#each entry.changes as change (change.instanceId)}
        <li class="flex justify-between gap-3"><span class="truncate">{change.name}</span><span class="flex-none tabular-nums">{version(change.after)} → {version(change.before)}</span></li>
      {/each}
    </ul>
    <label class={["mt-3 flex gap-2.5", canRestore ? "text-text" : "opacity-70"]}>
      <input type="checkbox" class="mt-0.5 size-4 flex-none accent-(--accent)" checked={wanted && canRestore} disabled={!canRestore} onchange={(e) => (wanted = e.currentTarget.checked)} />
      {tr("Crear antes un punto de restauración de Windows (recomendado)", "Create a Windows restore point first (recommended)")}
    </label>
    <p class="mt-2">{tr("El driver que se quita se respalda antes. Para que la app no vuelva a ofrecerlo, excluye el dispositivo desde la lista de actualizaciones.", "The driver being removed is backed up first. To stop the app from offering it again, exclude the device from the updates list.")}</p>
  </Confirm>
{/if}
