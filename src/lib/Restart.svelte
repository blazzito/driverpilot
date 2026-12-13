<script lang="ts">
  // Aviso de que falta reiniciar, con un botón para hacerlo ya.
  import { api, toCommandError, type CommandError } from "./api";
  import Confirm from "./Confirm.svelte";
  import { errorText } from "./errors";
  import Icon from "./Icon.svelte";
  import { install } from "./install.svelte";
  import { tr } from "./prefs.svelte";
  import { safety } from "./safety.svelte";

  let asking = $state(false);
  let error = $state.raw<CommandError | null>(null);

  async function restart(): Promise<void> {
    error = null;
    try {
      await api.restartWindows();
    } catch (e) {
      error = toCommandError(e);
    }
  }
</script>

<div class="flex items-center gap-2.5 border-t border-line px-4 py-3 text-[13px]">
  <span class="text-warn"><Icon name="warning" /></span>
  <p class="flex-1">
    {tr("Falta reiniciar el PC para terminar de aplicar los cambios.", "Your PC needs a restart to finish applying the changes.")}
    {#if error}<span class="block text-bad">{errorText(error)}</span>{/if}
  </p>
  <button type="button" class="button primary" disabled={install.running || safety.busy !== null} onclick={() => (asking = true)}>{tr("Reiniciar ahora", "Restart now")}</button>
</div>

{#if asking}
  <Confirm title={tr("¿Reiniciar el PC ahora?", "Restart your PC now?")} action={tr("Reiniciar", "Restart")} onconfirm={restart} onclose={() => (asking = false)}>
    {tr("Guarda antes tu trabajo: se cerrarán todas las aplicaciones. Si alguna tiene cambios sin guardar, Windows te avisará.", "Save your work first: all apps will close. If any has unsaved changes, Windows will let you know.")}
  </Confirm>
{/if}
