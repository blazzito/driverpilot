<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./lib/api";
  import Icon from "./lib/Icon.svelte";
  import type { IconName } from "./lib/icons";
  import { tr } from "./lib/prefs.svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import ScanView from "./views/ScanView.svelte";
  import SettingsView from "./views/SettingsView.svelte";

  type Tab = "scan" | "history" | "exclusions" | "settings";

  let tab = $state<Tab>("scan");

  const tabs: { id: Tab; icon: IconName; text: string }[] = $derived([
    { id: "scan", icon: "scan", text: tr("Escanear", "Scan") },
    { id: "history", icon: "history", text: tr("Historial y respaldos", "History and backups") },
    { id: "exclusions", icon: "block", text: tr("Exclusiones", "Exclusions") },
    { id: "settings", icon: "gear", text: tr("Ajustes", "Settings") },
  ]);

  onMount(() => void api.windowReady());
</script>

<div class="flex h-full flex-col">
  <TitleBar />
  <div class="flex min-h-0 flex-1 pt-2">
    <nav class="flex w-52 flex-none flex-col gap-1 pl-3" aria-label={tr("Secciones", "Sections")}>
      {#each tabs as item (item.id)}
        <button
          type="button"
          aria-current={tab === item.id ? "page" : undefined}
          class={[
            "flex items-center gap-3 rounded-md px-3 py-2 text-left transition-colors",
            tab === item.id ? "bg-accent/25 font-semibold" : "text-muted hover:bg-hover hover:text-text",
          ]}
          onclick={() => (tab = item.id)}
        >
          <Icon name={item.icon} />{item.text}
        </button>
      {/each}
    </nav>
    <main class="flex min-w-0 flex-1 flex-col">
      {#if tab === "scan"}
        <ScanView />
      {:else if tab === "settings"}
        <SettingsView />
      {:else}
        <p class="m-auto max-w-sm p-8 text-center text-muted">
          {tab === "history"
            ? tr("Aquí verás lo instalado y podrás revertirlo. Todavía no está disponible.", "You'll see what was installed and be able to revert it here. Not available yet.")
            : tr("Aquí elegirás qué dispositivos no actualizar. Todavía no está disponible.", "You'll choose which devices not to update here. Not available yet.")}
        </p>
      {/if}
    </main>
  </div>
</div>
