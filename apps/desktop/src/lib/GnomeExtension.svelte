<script lang="ts" module>
  import { invoke } from "@tauri-apps/api/core";

  /** Zustand der GNOME-Erweiterung „StarCLX-Leisten“ (siehe gnome_ext.rs) */
  export const gnomeExt = $state({ status: "unavailable" as "unavailable" | "missing" | "installed" | "enabled" | "active", notice: "" });

  export async function loadGnomeExt() {
    gnomeExt.status = await invoke<typeof gnomeExt.status>("gnome_extension_status").catch(() => "unavailable" as const);
  }
</script>

<script lang="ts">
  // Unter GNOME mit Wayland legt erst die Erweiterung VIP-Leiste und
  // Schnellwahl an den Rand; hier Zustand und Knopf zum Installieren.
  import { t } from "./i18n.svelte";

  let busy = $state(false);

  async function install() {
    busy = true;
    gnomeExt.notice = "";
    try {
      gnomeExt.status = await invoke<typeof gnomeExt.status>("gnome_extension_install");
    } catch (e) {
      gnomeExt.notice = String(e);
    }
    busy = false;
  }
</script>

{#if gnomeExt.status !== "unavailable"}
  <div class="ext">
    {#if gnomeExt.status === "active"}
      <p class="small muted">{t("GNOME-Erweiterung „StarCLX-Leisten“ ist aktiv und legt die Leisten an den Bildschirmrand.")}</p>
    {:else if gnomeExt.status === "enabled"}
      <p class="small">{t("GNOME-Erweiterung „StarCLX-Leisten“ ist installiert. Sie wirkt nach dem nächsten Ab- und Anmelden.")}</p>
    {:else}
      <p class="small">{t("GNOME mit Wayland lässt Programme ihre Fenster nicht selbst an den Bildschirmrand legen. Das übernimmt die mitgelieferte GNOME-Erweiterung „StarCLX-Leisten“ für VIP-Leiste und Schnellwahl.")}</p>
      <button class="add" disabled={busy} onclick={install}>{gnomeExt.status === "missing" ? t("Erweiterung installieren") : t("Erweiterung einschalten")}</button>
    {/if}
    {#if gnomeExt.notice}<p class="small notice">{gnomeExt.notice}</p>{/if}
  </div>
{/if}

<style>
  .ext { margin: 0.3rem 0; }
  .small { font-size: 0.85rem; }
  .muted { color: var(--muted); }
  .notice { color: var(--accent-text); }
</style>
