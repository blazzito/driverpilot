<script lang="ts">
  import { prefs, setCheckUpdates, setLanguage, setRestorePoint, setTheme, tr } from "../lib/prefs.svelte";
  import Segmented from "../lib/Segmented.svelte";
  import { appUpdates } from "../lib/update.svelte";

  const themes = $derived([
    { id: "system" as const, text: tr("Según Windows", "Match Windows") },
    { id: "light" as const, text: tr("Claro", "Light") },
    { id: "dark" as const, text: tr("Oscuro", "Dark") },
  ]);
  const languages = [
    { id: "es", text: "Español" },
    { id: "en", text: "English" },
  ] as const;
</script>

<div class="mx-5 max-w-2xl rounded-lg border border-line bg-surface">
  <div class="flex items-center justify-between gap-4 p-4">
    <span class="font-medium">{tr("Tema", "Theme")}</span>
    <Segmented label={tr("Tema", "Theme")} options={themes} value={prefs.theme} onchange={setTheme} />
  </div>
  <div class="flex items-center justify-between gap-4 border-t border-line p-4">
    <span class="font-medium">{tr("Idioma", "Language")}</span>
    <Segmented label={tr("Idioma", "Language")} options={languages} value={prefs.language} onchange={setLanguage} />
  </div>
  <label class="flex items-center justify-between gap-4 border-t border-line p-4">
    <span>
      <span class="block font-medium">{tr("Punto de restauración antes de actualizar", "Restore point before updating")}</span>
      <span class="block text-[13px] text-muted">{tr("Se puede cambiar en cada actualización.", "You can change this for each update.")}</span>
    </span>
    <input type="checkbox" class="size-4 flex-none accent-(--accent)" checked={prefs.restorePoint} onchange={(e) => setRestorePoint(e.currentTarget.checked)} />
  </label>
</div>

<div class="mx-5 mt-3 max-w-2xl rounded-lg border border-line bg-surface">
  <div class="flex items-center justify-between gap-4 p-4">
    <span>
      <span class="block font-medium">{tr("Versión", "Version")} {appUpdates.current}</span>
      <span class="block text-[13px] text-muted">{tr("Las versiones nuevas se publican en GitHub.", "New versions are published on GitHub.")}</span>
    </span>
    <span class="flex flex-none gap-2">
      <button type="button" class="button" onclick={() => (appUpdates.step = "notes")}>{tr("Ver novedades", "See what's new")}</button>
      <button type="button" class="button" onclick={() => appUpdates.check()}>{tr("Buscar actualizaciones", "Check for updates")}</button>
    </span>
  </div>
  <label class="flex items-center justify-between gap-4 border-t border-line p-4">
    <span>
      <span class="block font-medium">{tr("Avisar si hay una versión nueva", "Tell me about new versions")}</span>
      <span class="block text-[13px] text-muted">{tr("La busca en GitHub al abrir la app. No descarga nada sin tu permiso.", "Looks on GitHub when the app opens. Nothing is downloaded without your permission.")}</span>
    </span>
    <input type="checkbox" class="size-4 flex-none accent-(--accent)" checked={prefs.checkUpdates} onchange={(e) => setCheckUpdates(e.currentTarget.checked)} />
  </label>
</div>
