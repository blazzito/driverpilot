<script lang="ts">
  // Barra de título propia: arrastrar mueve la ventana; doble clic maximiza.
  import { onMount } from "svelte";
  import { api } from "./api";
  import { APP_NAME } from "./app";
  import Icon from "./Icon.svelte";
  import { tr } from "./prefs.svelte";

  let maximized = $state(false);

  onMount(() => {
    api.windowIsMaximized().then(
      (m) => (maximized = m),
      () => {},
    );
    const unlisten = api.onMaximized((m) => (maximized = m));
    return () => void unlisten.then((stop) => stop());
  });

  function onmousedown(e: MouseEvent): void {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    if (e.detail === 2) void api.windowToggleMaximize();
    else if (e.detail === 1) void api.windowStartDrag();
  }

  const control =
    "grid w-[46px] place-items-center hover:bg-press focus-visible:outline-offset-[-2px]";
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<!-- Solo para el mouse; con teclado, Windows ya ofrece Win+Flechas. -->
<header class="flex h-9 flex-none items-center gap-2 pl-3 text-xs" {onmousedown}>
  <span class="grid size-[22px] place-items-center rounded-md bg-accent/20 text-accent-text">
    <Icon name="chip" size={14} />
  </span>
  <span class="flex-1 font-semibold tracking-wide">{APP_NAME}</span>
  <div class="flex self-stretch">
    <button type="button" class="{control} text-accent-text" aria-label={tr("Minimizar", "Minimize")} onclick={() => api.windowMinimize()}>
      <Icon name="minimize" />
    </button>
    <button
      type="button"
      class="{control} text-ok"
      aria-label={maximized ? tr("Restaurar", "Restore") : tr("Maximizar", "Maximize")}
      onclick={() => api.windowToggleMaximize()}
    >
      <Icon name={maximized ? "restore" : "maximize"} />
    </button>
    <button type="button" class="{control} text-bad" aria-label={tr("Cerrar", "Close")} onclick={() => api.windowClose()}>
      <Icon name="close" />
    </button>
  </div>
</header>
