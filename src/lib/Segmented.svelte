<script lang="ts" generics="T extends string">
  let {
    label,
    options,
    value,
    onchange,
  }: {
    label: string;
    options: readonly { id: T; text: string }[];
    value: T;
    onchange: (id: T) => void;
  } = $props();
</script>

<div role="group" aria-label={label} class="flex flex-none rounded-md border border-line bg-surface-2 p-0.5">
  {#each options as option (option.id)}
    <button
      type="button"
      aria-pressed={value === option.id}
      class={[
        "rounded px-3 py-1 text-[13px] whitespace-nowrap transition-colors",
        value === option.id ? "bg-accent/25 font-semibold text-text" : "text-muted hover:bg-hover hover:text-text",
      ]}
      onclick={() => onchange(option.id)}
    >
      {option.text}
    </button>
  {/each}
</div>
