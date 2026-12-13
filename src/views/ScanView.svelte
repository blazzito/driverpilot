<script lang="ts">
  import { onMount } from "svelte";
  import type { Device } from "../lib/api";
  import { CATEGORIES } from "../lib/categories";
  import CategoryCard from "../lib/CategoryCard.svelte";
  import Confirm from "../lib/Confirm.svelte";
  import Icon from "../lib/Icon.svelte";
  import { install } from "../lib/install.svelte";
  import InstallPanel from "../lib/InstallPanel.svelte";
  import { tr } from "../lib/prefs.svelte";
  import { scan } from "../lib/scan.svelte";
  import { safety } from "../lib/safety.svelte";
  import Segmented from "../lib/Segmented.svelte";
  import WuBanner from "../lib/WuBanner.svelte";
  import Updates from "../lib/Updates.svelte";

  type Filter = "all" | "physical" | "problem";

  let filter = $state<Filter>("all");
  let query = $state("");
  let enabling = $state(false);

  onMount(() => {
    if (!scan.running) void scan.refreshStatus();
    // Para saber, al instalar, si hay permisos y puntos de restauración.
    if (!safety.busy) void safety.refresh();
  });

  const MATCH: Record<Filter, (d: Device) => boolean> = {
    all: () => true,
    physical: (d) => d.physical,
    problem: (d) => d.problem !== null,
  };

  const all = $derived(scan.devices ?? []);
  const visible = $derived.by(() => {
    const text = query.trim().toLowerCase();
    return all.filter(
      (d) =>
        MATCH[filter](d) &&
        (text === "" ||
          [d.name, d.manufacturer, d.driver?.provider, d.driver?.infName, ...d.hardwareIds].some((v) =>
            v?.toLowerCase().includes(text),
          )),
    );
  });
  const groups = $derived(
    CATEGORIES.map((category) => ({
      category,
      devices: visible.filter((d) => d.category === category.id),
    })).filter((g) => g.devices.length > 0),
  );
  const filters = $derived([
    { id: "all" as const, text: `${tr("Todos", "All")} (${all.length})` },
    { id: "physical" as const, text: `${tr("Hardware real", "Real hardware")} (${all.filter(MATCH.physical).length})` },
    { id: "problem" as const, text: `${tr("Con avisos", "With warnings")} (${all.filter(MATCH.problem).length})` },
  ]);
</script>

{#snippet failure()}
  {#if scan.error}
    <div role="alert" class="flex gap-3 rounded-lg border border-bad/40 bg-bad/10 p-4 text-left">
      <span class="text-bad"><Icon name="warning" size={18} /></span>
      <div>
        <p class="font-semibold">{tr("No se pudo leer la lista de dispositivos", "Could not read the device list")}</p>
        <p class="mt-1 text-[13px] text-muted select-text">{scan.error.detail}</p>
      </div>
    </div>
  {/if}
{/snippet}

{#if scan.devices === null}
  <div class="m-auto flex max-w-md flex-col items-center gap-5 p-8 text-center">
    <span class="grid size-20 place-items-center rounded-3xl bg-accent/20 text-accent-text"><Icon name="chip" size={40} /></span>
    <div>
      <h1 class="text-2xl font-semibold">{tr("Revisa los drivers de tu PC", "Check your PC's drivers")}</h1>
      <p class="mt-2 text-muted">
        {tr(
          "Verás cada dispositivo con su driver, versión y fecha. Escanear solo lee: no cambia nada.",
          "You'll see each device with its driver, version and date. Scanning only reads: it changes nothing.",
        )}
      </p>
    </div>
    <button
      type="button"
      class="flex items-center gap-2.5 rounded-lg bg-accent px-8 py-3.5 text-base font-semibold text-on-accent transition hover:brightness-110 disabled:opacity-60"
      disabled={scan.running || install.running}
      onclick={() => scan.run()}
    >
      <Icon name="scan" size={20} />{scan.running ? tr("Escaneando…", "Scanning…") : tr("Escanear", "Scan")}
    </button>
    {@render failure()}
    {#if scan.wuStatus}<WuBanner status={scan.wuStatus} allowed={scan.allowService} onenable={() => (enabling = true)} />{/if}
  </div>
{:else}
  <div class="flex flex-none flex-wrap items-center gap-3 px-5 pb-4">
    <Segmented label={tr("Filtrar dispositivos", "Filter devices")} options={filters} value={filter} onchange={(f) => (filter = f)} />
    <label class="flex min-w-40 flex-1 items-center gap-2 rounded-md border border-line bg-surface-2 px-3 text-muted focus-within:border-accent">
      <Icon name="search" size={14} />
      <input
        type="search"
        class="w-full bg-transparent py-1.5 text-[13px] text-text outline-none placeholder:text-muted"
        placeholder={tr("Buscar por nombre, proveedor o Hardware ID", "Search by name, provider or Hardware ID")}
        aria-label={tr("Buscar dispositivos", "Search devices")}
        bind:value={query}
      />
    </label>
    <button
      type="button"
      class="flex items-center gap-2 rounded-md bg-accent px-4 py-1.5 font-semibold text-on-accent transition hover:brightness-110 disabled:opacity-60"
      disabled={scan.running || install.running}
      onclick={() => scan.run()}
    >
      <Icon name="scan" />{scan.running ? tr("Escaneando…", "Scanning…") : tr("Volver a escanear", "Scan again")}
    </button>
  </div>

  <div class="min-h-0 flex-1 space-y-3 overflow-y-auto px-5 pb-5">
    {@render failure()}
    {#if scan.wuStatus}<WuBanner status={scan.wuStatus} allowed={scan.allowService} onenable={() => (enabling = true)} />{/if}
    <InstallPanel />
    <Updates />
    {#each groups as group (group.category.id)}
      <CategoryCard category={group.category} devices={group.devices} />
    {:else}
      <p class="py-16 text-center text-muted">{tr("Ningún dispositivo coincide.", "No devices match.")}</p>
    {/each}
  </div>
{/if}

{#if enabling}
  <Confirm
    title={tr("¿Activar Windows Update un momento?", "Turn on Windows Update for a moment?")}
    action={tr("Activar mientras haga falta", "Turn on while needed")}
    onconfirm={() => void scan.enableWindowsUpdate()}
    onclose={() => (enabling = false)}
  >
    <p>
      {tr("Está deshabilitado en este PC. Lo activaremos solo mientras buscamos o instalamos drivers, y después quedará deshabilitado otra vez, aunque la app se cierre de golpe.", "It's disabled on this PC. We'll turn it on only while searching for or installing drivers, and then disable it again, even if the app closes unexpectedly.")}
    </p>
    <p class="mt-2">
      {tr("Mientras esté activo, Windows podría buscar otras actualizaciones por su cuenta. Si prefieres que no, seguimos solo con el Catalog de Microsoft.", "While it's on, Windows might check for other updates on its own. If you'd rather not, we'll carry on with just the Microsoft Catalog.")}
    </p>
  </Confirm>
{/if}
