<script lang="ts">
  import type { Device } from "./api";
  import { categoryName, type CATEGORIES } from "./categories";
  import DeviceRow from "./DeviceRow.svelte";
  import Icon from "./Icon.svelte";

  let { category, devices }: { category: (typeof CATEGORIES)[number]; devices: Device[] } = $props();
  let open = $state(true);
  const id = $props.id();

  const rows = $derived.by(() => {
    const groups = new Map<string, [Device, ...Device[]]>();
    for (const d of devices) {
      const key = JSON.stringify([d.name, d.hardwareIds[0] ?? d.instanceId, d.driver, d.problem]);
      const group = groups.get(key);
      if (group) group.push(d);
      else groups.set(key, [d]);
    }
    return [...groups.values()];
  });
</script>

<section class="card overflow-hidden rounded-lg border border-line bg-surface" style:--cat={category.color}>
  <h2>
    <button
      type="button"
      class="head flex w-full items-center gap-2.5 px-4 py-3 text-left focus-visible:outline-offset-[-2px]"
      aria-expanded={open}
      aria-controls={id}
      onclick={() => (open = !open)}
    >
      <Icon name={category.icon} size={18} />
      <span class="text-[13px] font-bold">{categoryName(category.id)}</span>
      <span class="text-[13px] text-muted tabular-nums">{devices.length}</span>
      <span class={["ml-auto text-muted transition-transform", open && "rotate-90"]}><Icon name="chevron" size={14} /></span>
    </button>
  </h2>
  {#if open}
    <ul {id} class="border-t border-line">
      {#each rows as row (row[0].instanceId)}
        <DeviceRow devices={row} />
      {/each}
    </ul>
  {/if}
</section>

<style>
  /* Cabecera teñida con el color de la categoría, como las columnas de Mixer. */
  .card {
    border-top: 3px solid var(--cat);
  }

  .head {
    background: linear-gradient(to bottom, color-mix(in srgb, var(--cat) 16%, transparent), transparent);
    color: color-mix(in srgb, var(--cat) var(--cat-mix), #000);
  }
</style>
