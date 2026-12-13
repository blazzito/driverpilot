<script lang="ts">
  // Estado de Windows Update y qué hará la app, en lenguaje simple.
  import type { WuStatus } from "./api";
  import Icon from "./Icon.svelte";
  import { formatDate, tr } from "./prefs.svelte";

  let { status }: { status: WuStatus } = $props();

  const view = $derived.by(() => {
    if (status.state === "disabled") {
      return {
        tone: "border-bad/40 bg-[color-mix(in_srgb,var(--bad)_10%,var(--surface))]",
        icon: "block" as const,
        iconTone: "text-bad",
        title: tr("Windows Update está deshabilitado", "Windows Update is disabled"),
        text: status.blockedByPolicy
          ? tr("Lo bloquea una directiva de este PC. No buscaremos drivers ahí ni cambiaremos esa directiva.", "A policy on this PC blocks it. We won't search for drivers there or change that policy.")
          : tr("No buscaremos drivers ahí y seguirá deshabilitado: la app no lo activa.", "We won't search for drivers there and it will stay disabled: the app doesn't turn it on."),
      };
    }
    if (status.state === "paused") {
      const until = status.pausedUntil ? formatDate(status.pausedUntil.slice(0, 10)) : "";
      return {
        tone: "border-warn/40 bg-[color-mix(in_srgb,var(--warn)_10%,var(--surface))]",
        icon: "pause" as const,
        iconTone: "text-warn",
        title: tr(`Windows Update está en pausa hasta el ${until}`, `Windows Update is paused until ${until}`),
        text: tr("Buscaremos drivers igualmente, sin quitar la pausa. Puede que no aparezca ninguno.", "We'll still search for drivers without ending the pause. None may show up."),
      };
    }
    return {
      tone: "border-line bg-surface",
      icon: "check" as const,
      iconTone: "text-ok",
      title: tr("Windows Update está activo", "Windows Update is active"),
      text: tr("Buscaremos ahí drivers para tu PC, sin instalar nada.", "We'll search there for drivers for your PC, without installing anything."),
    };
  });
</script>

<div class="flex gap-3 rounded-lg border p-3 px-4 text-left {view.tone}">
  <span class="mt-0.5 {view.iconTone}"><Icon name={view.icon} size={18} /></span>
  <div class="text-[13px]">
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
</div>
