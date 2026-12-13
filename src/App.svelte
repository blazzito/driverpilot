<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "./lib/api";
  import AppUpdateDialog from "./lib/AppUpdateDialog.svelte";
  import AppUpdateNotice from "./lib/AppUpdateNotice.svelte";
  import Icon from "./lib/Icon.svelte";
  import { install } from "./lib/install.svelte";
  import { scan } from "./lib/scan.svelte";
  import type { IconName } from "./lib/icons";
  import { tr } from "./lib/prefs.svelte";
  import TitleBar from "./lib/TitleBar.svelte";
  import { appUpdates } from "./lib/update.svelte";
  import BackupsView from "./views/BackupsView.svelte";
  import ExclusionsView from "./views/ExclusionsView.svelte";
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

  onMount(() => {
    void api.windowReady();
    appUpdates.showNotesOnce();
    void appUpdates.checkOnStart();
    // Lleva a donde se ve qué se está haciendo.
    void api.onCloseBlocked(() => (tab = install.running || scan.running ? "scan" : "history"));
  });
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
      <AppUpdateNotice />
      {#if tab === "scan"}
        <ScanView />
      {:else if tab === "history"}
        <BackupsView />
      {:else if tab === "exclusions"}
        <ExclusionsView />
      {:else}
        <SettingsView />
      {/if}
    </main>
  </div>
</div>

<AppUpdateDialog />
