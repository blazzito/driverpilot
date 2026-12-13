<script lang="ts">
  // Estado de Windows Update y qué hará la app, en lenguaje simple.
  import type { WuStatus } from "./api";
  import Icon from "./Icon.svelte";
  import { formatDate, tr } from "./prefs.svelte";

  let { status, allowed = false, onenable }: { status: WuStatus; allowed?: boolean; onenable?: () => void } = $props();

  const view = $derived.by(() => {
    if (status.state === "disabled") {
      return {
        tone: "border-bad/40 bg-[color-mix(in_srgb,var(--bad)_10%,var(--surface))]",
        icon: "block" as const,
        iconTone: "text-bad",
        title: tr("Windows Update está deshabilitado", "Windows Update is disabled"),
        text: status.blockedByPolicy
          ? tr("Lo bloquea una directiva de este PC, que no cambiaremos. Buscaremos solo en el Catalog de Microsoft.", "A policy on this PC blocks it, and we won't change it. We'll search only the Microsoft Catalog.")
          : allowed
            ? tr("Lo activaremos solo mientras haga falta y quedará deshabilitado otra vez.", "We'll turn it on only while needed, and it will be disabled again.")
            : tr("Buscaremos solo en el Catalog de Microsoft, que no lo necesita.", "We'll search only the Microsoft Catalog, which doesn't need it."),
      };
    }
    if (status.state === "paused") {
      const until = status.pausedUntil ? formatDate(status.pausedUntil.slice(0, 10)) : "";
      return {
        tone: "border-warn/40 bg-[color-mix(in_srgb,var(--warn)_10%,var(--surface))]",
        icon: "pause" as const,
        iconTone: "text-warn",
        title: tr(`Windows Update está en pausa hasta el ${until}`, `Windows Update is paused until ${until}`),
        text: tr("Buscaremos igualmente, sin quitar la pausa, y también en el Catalog de Microsoft.", "We'll still search without ending the pause, and also in the Microsoft Catalog."),
      };
    }
    return {
      tone: "border-line bg-surface",
      icon: "check" as const,
      iconTone: "text-ok",
      title: tr("Windows Update está activo", "Windows Update is active"),
      text: tr("Buscamos drivers ahí y en el Catalog de Microsoft. Solo se instala lo que marques.", "We search for drivers there and in the Microsoft Catalog. Only what you select gets installed."),
    };
  });
</script>

<div class="flex gap-3 rounded-lg border p-3 px-4 text-left {view.tone}">
  <span class="mt-0.5 {view.iconTone}"><Icon name={view.icon} size={18} /></span>
  <div class="min-w-0 flex-1 text-[13px]">
    <p class="font-semibold">{view.title}</p>
    <p class="text-muted">{view.text}</p>
    {#if status.driversExcluded}
      <p class="mt-1 text-warn">
        {tr("Una directiva excluye los drivers de Windows Update, así que puede que no aparezca ninguno.", "A policy excludes drivers from Windows Update, so none may show up.")}
      </p>
    {/if}
    {#if status.wsusServer}
      <p class="mt-1 text-warn">
        {tr("Este PC usa el servidor de actualizaciones de una organización:", "This PC uses an organization's update server:")}
        <span class="break-all select-text">{status.wsusServer}</span>
      </p>
    {/if}
  </div>
  {#if status.state === "disabled" && !status.blockedByPolicy && !allowed && onenable}
    <button type="button" class="button self-center" onclick={onenable}>{tr("Buscar también ahí", "Search there too")}</button>
  {/if}
</div>
