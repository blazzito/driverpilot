<script lang="ts">
  // Último paso antes de cambiar drivers: qué se instala y con qué protección.
  import Confirm from "./Confirm.svelte";
  import { install, jobsOf } from "./install.svelte";
  import { prefs, tr } from "./prefs.svelte";
  import { safety } from "./safety.svelte";
  import { scan } from "./scan.svelte";

  let { onclose }: { onclose: () => void } = $props();

  const jobs = $derived(jobsOf(install.chosen));
  const elevated = $derived(safety.restore?.elevated ?? false);
  const canRestore = $derived(safety.restore?.protection === "on");
  let wanted = $state(prefs.restorePoint);
  const restorePoint = $derived(wanted && canRestore);

  // Los componentes de audio de un fabricante se publican por separado, pero
  // van juntos.
  const isAudio = (ids: string[]): boolean => scan.devices?.some((d) => d.category === "audio" && ids.includes(d.instanceId)) ?? false;
  const splitAudio = $derived(
    install.offered.some(
      (p) =>
        !install.selected.has(p.offer.updateId) &&
        isAudio(p.deviceIds) &&
        install.chosen.some((c) => isAudio(c.deviceIds) && c.offer.provider === p.offer.provider),
    ),
  );
</script>

<Confirm
  title={jobs.length === 1 ? tr("¿Actualizar este driver?", "Update this driver?") : tr(`¿Actualizar estos ${jobs.length} drivers?`, `Update these ${jobs.length} drivers?`)}
  action={tr("Actualizar", "Update")}
  disabled={!elevated}
  onconfirm={() => install.run(restorePoint)}
  {onclose}
>
  <ul class="max-h-48 space-y-1 overflow-y-auto rounded-md border border-line bg-surface-2 px-3 py-2 text-text">
    {#each jobs as job (job.updateId)}
      <li class="flex justify-between gap-3"><span class="truncate">{job.name}</span><span class="flex-none tabular-nums">{job.version ?? "—"}</span></li>
    {/each}
  </ul>

  <label class={["mt-3 flex gap-2.5", canRestore ? "text-text" : "opacity-70"]}>
    <input type="checkbox" class="mt-0.5 size-4 flex-none accent-(--accent)" checked={restorePoint} disabled={!canRestore} onchange={(e) => (wanted = e.currentTarget.checked)} />
    {tr("Crear antes un punto de restauración de Windows (recomendado)", "Create a Windows restore point first (recommended)")}
  </label>
  {#if elevated && !canRestore}
    <p class="mt-2 text-warn">
      {tr("Protección del sistema está desactivada, así que se actualizará sin punto de restauración. Puedes activarla en «Historial y respaldos».", "System Protection is off, so the update will run without a restore point. You can turn it on in “History and backups”.")}
    </p>
  {/if}
  <p class="mt-2">{tr("Los drivers de fabricante que uses ahora se respaldan siempre.", "The manufacturer drivers you use now are always backed up.")}</p>
  {#if splitAudio}
    <p class="mt-2 text-warn">
      {tr("Hay más componentes de audio del mismo fabricante sin marcar. Conviene actualizarlos juntos.", "There are more audio components from the same manufacturer left unselected. It's best to update them together.")}
    </p>
  {/if}
  {#if !elevated}
    <p class="mt-2 text-bad">{tr("Para instalar hay que abrir la app como administrador.", "To install, the app needs to be opened as administrator.")}</p>
  {/if}
</Confirm>
