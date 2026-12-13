<script lang="ts">
  // Aviso de que hay una versión nueva de la app, encontrada al abrirla.
  import { APP_NAME } from "./app";
  import Icon from "./Icon.svelte";
  import { tr } from "./prefs.svelte";
  import { appUpdates } from "./update.svelte";
</script>

{#if appUpdates.found && !appUpdates.dismissed}
  <div role="status" class="mx-5 mb-3 flex flex-none items-center gap-3 rounded-lg border border-accent/40 bg-[color-mix(in_srgb,var(--accent)_12%,var(--surface))] p-3 px-4 text-[13px]">
    <span class="text-accent-text"><Icon name="download" size={18} /></span>
    <div class="min-w-0 flex-1">
      <p class="font-semibold">{tr(`Hay una versión nueva de ${APP_NAME}: ${appUpdates.found.version}`, `There's a new version of ${APP_NAME}: ${appUpdates.found.version}`)}</p>
      <p class="text-muted">{tr(`Tienes la ${appUpdates.current}. Verás las novedades antes de instalarla.`, `You have ${appUpdates.current}. You'll see what's new before installing it.`)}</p>
    </div>
    <button type="button" class="button primary" onclick={() => (appUpdates.step = "available")}>{tr("Ver y actualizar", "View and update")}</button>
    <button
      type="button"
      class="grid size-7 flex-none place-items-center rounded-md text-muted hover:bg-hover hover:text-text"
      title={tr("Ahora no: volverá a avisar al abrir la app", "Not now: you'll be told again when the app opens")}
      aria-label={tr("Ahora no", "Not now")}
      onclick={() => (appUpdates.dismissed = true)}><Icon name="close" size={14} /></button
    >
  </div>
{/if}
