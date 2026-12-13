<script lang="ts">
  // Búsqueda, novedades e instalación de una versión nueva de la app. Las
  // notas se muestran como texto, nunca como HTML.
  import { APP_NAME } from "./app";
  import { errorText } from "./errors";
  import { install } from "./install.svelte";
  import { tr } from "./prefs.svelte";
  import { safety } from "./safety.svelte";
  import { appUpdates } from "./update.svelte";

  const id = $props.id();
  const modal = (dialog: HTMLDialogElement): void => dialog.showModal();
  const focus = (button: HTMLButtonElement): void => button.focus();

  /** Sin negritas y con las líneas partidas del CHANGELOG unidas. */
  const plain = (text: string): string => text.replaceAll("**", "").replace(/([^\r\n])\r?\n[ \t]*(?![ \t\r\n]|[-*#] )/g, "$1 ");

  // Para instalar se cierra la app: no a mitad de otra operación.
  const occupied = $derived(install.running || safety.busy !== null);

  const title = $derived.by(() => {
    switch (appUpdates.step) {
      case "checking":
        return tr("Buscando una versión nueva…", "Checking for a new version…");
      case "upToDate":
        return tr(`${APP_NAME} está al día`, `${APP_NAME} is up to date`);
      case "available":
        return tr(`Versión ${appUpdates.found?.version} disponible`, `Version ${appUpdates.found?.version} available`);
      case "downloading":
        return tr("Descargando la versión nueva…", "Downloading the new version…");
      case "notes":
        return tr(`Novedades de ${APP_NAME} ${appUpdates.current}`, `What's new in ${APP_NAME} ${appUpdates.current}`);
      default:
        return tr("No se pudo actualizar", "Couldn't update");
    }
  });
</script>

{#snippet notes(text: string)}
  {#if text}
    <pre class="mt-3 max-h-72 overflow-y-auto rounded-md border border-line bg-surface-2 p-3 font-sans text-[13px] leading-relaxed wrap-anywhere whitespace-pre-wrap text-text select-text">{plain(text)}</pre>
  {/if}
{/snippet}

{#if appUpdates.step}
  <dialog
    {@attach modal}
    aria-labelledby={id}
    aria-busy={appUpdates.busy}
    oncancel={(e) => {
      if (appUpdates.busy) e.preventDefault();
    }}
    onclose={(e) => {
      // WebView2 puede cerrar con Esc aunque se cancele: se vuelve a abrir.
      if (appUpdates.busy) e.currentTarget.showModal();
      else appUpdates.close();
    }}
    class="m-auto w-[480px] max-w-[90vw] rounded-lg border border-line-strong bg-surface p-5 text-text shadow-2xl backdrop:bg-black/50"
  >
    <h2 {id} class="text-base font-semibold">{title}</h2>
    <div class="mt-2 text-[13px] text-muted" aria-live="polite">
      {#if appUpdates.step === "checking"}
        <p>{tr("Consultando GitHub, donde se publican las versiones.", "Looking on GitHub, where versions are published.")}</p>
      {:else if appUpdates.step === "upToDate"}
        <p>{tr(`Tienes la última versión, la ${appUpdates.current}.`, `You have the latest version, ${appUpdates.current}.`)}</p>
      {:else if appUpdates.step === "available"}
        <p>{tr(`Tienes la ${appUpdates.current}. La app se cerrará, instalará la nueva y se volverá a abrir.`, `You have ${appUpdates.current}. The app will close, install the new one and open again.`)}</p>
        {@render notes(appUpdates.foundNotes)}
        {#if occupied}<p class="mt-3 text-warn">{tr("Espera a que termine la operación en curso.", "Wait for the current operation to finish.")}</p>{/if}
      {:else if appUpdates.step === "downloading"}
        <p>{tr("Al terminar se comprobará su firma y la app se cerrará para instalarla.", "When it finishes, its signature is checked and the app closes to install it.")}</p>
        <div
          class="mt-3 h-1 overflow-hidden rounded-full bg-press"
          role="progressbar"
          aria-label={tr("Descarga", "Download")}
          aria-valuenow={appUpdates.progress ?? undefined}
          aria-valuemin="0"
          aria-valuemax="100"
        >
          <div class={["h-full rounded-full bg-accent transition-[width]", appUpdates.progress === null && "animate-pulse"]} style:width="{appUpdates.progress ?? 100}%"></div>
        </div>
      {:else if appUpdates.step === "notes"}
        {@render notes(appUpdates.notes)}
      {:else if appUpdates.error}
        <p>{errorText(appUpdates.error)}</p>
        <p class="mt-1 text-xs break-all select-text">{appUpdates.error.detail}</p>
      {/if}
    </div>
    {#if !appUpdates.busy}
      <form method="dialog" class="mt-5 flex justify-end gap-2">
        <button class="button" {@attach focus}>
          {appUpdates.step === "available" ? tr("Ahora no", "Not now") : appUpdates.step === "notes" ? tr("Entendido", "Got it") : tr("Cerrar", "Close")}
        </button>
        {#if appUpdates.step === "available"}
          <button type="button" class="button primary" disabled={occupied} onclick={() => appUpdates.install()}>{tr("Actualizar", "Update")}</button>
        {:else if appUpdates.step === "error"}
          <button type="button" class="button primary" onclick={() => (appUpdates.found ? appUpdates.install() : appUpdates.check())}>{tr("Reintentar", "Retry")}</button>
        {/if}
      </form>
    {/if}
  </dialog>
{/if}
