<script lang="ts">
  import { onMount } from "svelte";
  import { errorText } from "../lib/errors";
  import { exclusions, reasonText } from "../lib/exclusions.svelte";
  import Icon from "../lib/Icon.svelte";
  import { tr } from "../lib/prefs.svelte";
  import { scan } from "../lib/scan.svelte";

  onMount(() => void exclusions.load());

  const rules = $derived([
    {
      id: "nvidiaDisplay" as const,
      text: tr("Se actualizan mejor desde la app de NVIDIA.", "They're better updated from the NVIDIA app."),
    },
    {
      id: "nvidiaAudio" as const,
      text: tr("Viene con el driver gráfico. Conviene no separarlos.", "It ships with the graphics driver. Best kept together."),
    },
    {
      id: "firmware" as const,
      text: tr("Un firmware no siempre se puede revertir, ni con un punto de restauración.", "Firmware can't always be rolled back, not even with a restore point."),
    },
  ]);

  let provider = $state("");
  const current = $derived(exclusions.current);
  const providers = $derived(
    [...new Set((scan.devices ?? []).map((d) => d.driver?.provider).filter((p): p is string => Boolean(p)))]
      .filter((p) => !current?.providers.includes(p))
      .sort((a, b) => a.localeCompare(b)),
  );

  async function addProvider(): Promise<void> {
    const name = provider;
    await exclusions.change(({ providers }) => ({ providers: [...providers, name] }));
    provider = "";
  }
</script>

{#snippet removable(name: string, detail: string | null, remove: () => void)}
  <li class="flex items-center gap-3 border-t border-line px-4 py-2.5">
    <div class="min-w-0 flex-1">
      <p class="truncate">{name}</p>
      {#if detail}<p class="truncate font-mono text-xs text-muted select-text" title={detail}>{detail}</p>{/if}
    </div>
    <button type="button" class="button" disabled={exclusions.saving} onclick={remove} aria-label={tr(`Quitar ${name} de las exclusiones`, `Remove ${name} from exclusions`)}>
      {tr("Quitar", "Remove")}
    </button>
  </li>
{/snippet}

<div class="min-h-0 flex-1 space-y-3 overflow-y-auto px-5 pb-5">
  <p class="max-w-2xl text-[13px] text-muted">
    {tr(
      "Lo excluido se sigue buscando, pero sale aparte y no se ofrece para instalar.",
      "Excluded items are still searched for, but they're listed apart and not offered for installation.",
    )}
  </p>
  {#if exclusions.error}
    <p role="alert" class="max-w-2xl rounded-lg border border-bad/40 bg-bad/10 p-3 text-[13px]">{errorText(exclusions.error)}</p>
  {/if}

  {#if current}
    <section class="max-w-2xl rounded-lg border border-line bg-surface">
      <h2 class="px-4 py-3 text-[13px] font-bold">{tr("Recomendadas", "Recommended")}</h2>
      {#each rules as rule (rule.id)}
        <label class="flex items-center gap-3 border-t border-line px-4 py-3">
          <input
            type="checkbox"
            class="size-4 flex-none accent-(--accent)"
            checked={current[rule.id]}
            disabled={exclusions.saving}
            onchange={async (e) => {
              const box = e.currentTarget;
              await exclusions.change(() => ({ [rule.id]: box.checked }));
              // Si no se pudo guardar, la casilla vuelve a lo que hay.
              box.checked = exclusions.current?.[rule.id] ?? true;
            }}
          />
          <span>
            <span class="block font-medium">{tr("No actualizar:", "Don't update:")} {reasonText(rule.id)}</span>
            <span class="block text-[13px] text-muted">{rule.text}</span>
          </span>
        </label>
      {/each}
    </section>

    <section class="max-w-2xl rounded-lg border border-line bg-surface">
      <h2 class="px-4 py-3 text-[13px] font-bold">{tr("Proveedores", "Providers")}</h2>
      <ul>
        {#each current.providers as name (name)}
          {@render removable(name, null, () => void exclusions.change(({ providers }) => ({ providers: providers.filter((p) => p !== name) })))}
        {/each}
      </ul>
      <div class="flex items-center gap-3 border-t border-line px-4 py-3">
        {#if scan.devices === null}
          <p class="text-[13px] text-muted">{tr("Escanea primero para elegir un proveedor de tu PC.", "Scan first to pick a provider from your PC.")}</p>
        {:else}
          <select
            class="min-w-0 flex-1 rounded-md border border-line bg-surface-2 px-2 py-1.5 text-[13px]"
            aria-label={tr("Proveedor", "Provider")}
            bind:value={provider}
          >
            <option value="" disabled>{tr("Elige un proveedor", "Choose a provider")}</option>
            {#each providers as name (name)}<option value={name}>{name}</option>{/each}
          </select>
          <button type="button" class="button" disabled={provider === "" || exclusions.saving} onclick={addProvider}>{tr("Excluir", "Exclude")}</button>
        {/if}
      </div>
    </section>

    <section class="max-w-2xl rounded-lg border border-line bg-surface">
      <h2 class="px-4 py-3 text-[13px] font-bold">{tr("Dispositivos", "Devices")}</h2>
      <ul>
        {#each current.devices as device (device.id)}
          {@render removable(device.name, device.id, () => void exclusions.change(({ devices }) => ({ devices: devices.filter((d) => d.id !== device.id) })))}
        {/each}
      </ul>
      {#if current.devices.length === 0}
        <p class="flex items-center gap-2 border-t border-line px-4 py-3 text-[13px] text-muted">
          <Icon name="block" size={14} />{tr(
            "Para excluir uno, abre su actualización en Escanear y elige «No actualizar este dispositivo».",
            "To exclude one, open its update in Scan and choose “Don't update this device”.",
          )}
        </p>
      {/if}
    </section>
  {/if}
</div>
