<script lang="ts">
  // Confirmación antes de cambiar algo. El foco nunca empieza en la acción.
  import type { Snippet } from "svelte";
  import { tr } from "./prefs.svelte";

  let {
    title,
    action,
    danger = false,
    disabled = false,
    onconfirm,
    onclose,
    children,
  }: {
    title: string;
    action: string;
    danger?: boolean;
    disabled?: boolean;
    onconfirm: () => void;
    onclose: () => void;
    children: Snippet;
  } = $props();

  const id = $props.id();
  const modal = (dialog: HTMLDialogElement): void => dialog.showModal();
</script>

<dialog
  {@attach modal}
  aria-labelledby={id}
  {onclose}
  class="m-auto w-[440px] max-w-[90vw] rounded-lg border border-line-strong bg-surface p-5 text-text shadow-2xl backdrop:bg-black/50"
>
  <h2 {id} class="text-base font-semibold">{title}</h2>
  <div class="mt-2 text-[13px] text-muted">{@render children()}</div>
  <form method="dialog" class="mt-5 flex justify-end gap-2">
    <button class="button">{tr("Cancelar", "Cancel")}</button>
    <button class={["button", danger ? "danger" : "primary"]} {disabled} onclick={onconfirm}>{action}</button>
  </form>
</dialog>
