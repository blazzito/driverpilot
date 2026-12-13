<script lang="ts">
  import type { Device } from "./api";
  import { problemText } from "./categories";
  import Icon from "./Icon.svelte";
  import { formatDate, tr } from "./prefs.svelte";

  // Dispositivos idénticos (p. ej. los núcleos del procesador) en una fila.
  let { devices }: { devices: [Device, ...Device[]] } = $props();
  const device = $derived(devices[0]);
  let open = $state(false);
  const id = $props.id();

  const facts = $derived(
    [
      [tr("Fabricante", "Manufacturer"), device.manufacturer],
      [tr("Clase", "Class"), device.class],
      [tr("Archivo .inf", ".inf file"), device.driver?.infName],
      [tr("ID que usó Windows", "ID matched by Windows"), device.driver?.matchingId],
    ].filter((f): f is [string, string] => Boolean(f[1])),
  );
</script>

<li class="border-t border-line first:border-t-0">
  <button
    type="button"
    class="grid w-full grid-cols-[16px_minmax(0,1fr)_minmax(0,190px)_130px_100px] items-center gap-3 px-4 py-2.5 text-left transition-colors hover:bg-hover focus-visible:outline-offset-[-2px]"
    aria-expanded={open}
    aria-controls={id}
    onclick={() => (open = !open)}
  >
    <span class={["text-muted transition-transform", open && "rotate-90"]}><Icon name="chevron" size={14} /></span>
    <span class="flex min-w-0 items-center gap-2">
      <span class="truncate font-medium" title={device.name}>{device.name}</span>
      {#if devices.length > 1}
        <span class="flex-none text-[13px] text-muted tabular-nums">×{devices.length}</span>
      {/if}
      {#if device.problem !== null}
        <span class="flex flex-none items-center gap-1 rounded-full bg-warn/15 px-2 py-0.5 text-xs text-warn">
          <Icon name="warning" size={12} />{problemText(device.problem)}
        </span>
      {/if}
    </span>
    <span class="truncate text-[13px] text-muted" title={device.driver?.provider}>
      {device.driver?.provider ?? tr("Sin driver", "No driver")}
    </span>
    <span class="truncate text-[13px] tabular-nums" title={device.driver?.version}>{device.driver?.version ?? "—"}</span>
    <span class="text-right text-[13px] whitespace-nowrap text-muted tabular-nums">
      {device.driver?.date ? formatDate(device.driver.date) : "—"}
    </span>
  </button>

  {#if open}
    <div {id} class="grid gap-3 bg-surface-2 py-3 pr-4 pl-11 text-[13px] select-text">
      <dl class="grid grid-cols-[170px_minmax(0,1fr)] gap-x-3 gap-y-1">
        {#each facts as [term, value] (term)}
          <dt class="text-muted">{term}</dt>
          <dd class="break-all">{value}</dd>
        {/each}
      </dl>
      {#each [{ title: "Hardware IDs", ids: device.hardwareIds }, { title: tr("IDs compatibles", "Compatible IDs"), ids: device.compatibleIds }, { title: tr("ID de instancia", "Instance ID"), ids: devices.map((d) => d.instanceId) }] as group (group.title)}
        {#if group.ids.length > 0}
          <div>
            <p class="mb-1 text-muted">{group.title}</p>
            <ul class="font-mono text-xs leading-5">
              {#each group.ids as value, i (i)}
                <li class="break-all">{value}</li>
              {/each}
            </ul>
          </div>
        {/if}
      {/each}
    </div>
  {/if}
</li>
