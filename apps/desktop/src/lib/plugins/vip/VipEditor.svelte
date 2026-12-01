<script lang="ts">
  // VIPs der VIP-Leiste bearbeiten: Kollegen und Gruppen aus der Suche der
  // Anlage oder eine Rufnummer mit Namen. Reihenfolge per Pfeil; gespeichert
  // wird mit den übrigen Einstellungen.
  import Icon from "../../Icon.svelte";
  import { t } from "../../i18n.svelte";
  import type { Vip } from "../../prefs.svelte";
  import { searchTargets, type Candidate } from "../favorites/favorites-state.svelte";

  let { list = $bindable(), disabled = false }: { list: Vip[] | null; disabled?: boolean } = $props();

  const vips = $derived(list ?? []);
  let mode = $state<"search" | "number">("search");
  let term = $state("");
  let hits = $state<Candidate[]>([]);
  let number = $state("");
  let name = $state("");
  let notice = $state("");

  const keyOf = (v: Vip) => `${v.kind}:${v.id || v.number}`;
  const kindLabel = (k: Vip["kind"]) => ({ user: t("Benutzer"), group: t("Gruppe"), number: t("Rufnummer") })[k];

  let timer: ReturnType<typeof setTimeout> | undefined;
  function search() {
    clearTimeout(timer);
    const now = term.trim();
    if (!now) {
      hits = [];
      return;
    }
    timer = setTimeout(async () => {
      try {
        const found = await searchTargets(now);
        if (term.trim() === now) hits = found;
        notice = "";
      } catch (e) {
        notice = String(e);
      }
    }, 250);
  }

  function push(v: Vip) {
    if (vips.some((x) => keyOf(x) === keyOf(v))) {
      notice = t("{name} ist schon VIP.", { name: v.name || v.number });
      return;
    }
    list = [...vips, v];
    notice = "";
  }

  function pick(c: Candidate) {
    push({ kind: c.kind, id: c.id, name: c.name, number: c.number });
    term = "";
    hits = [];
  }

  function addNumber() {
    const n = number.trim();
    if (!n) return;
    push({ kind: "number", id: "", name: name.trim(), number: n });
    number = "";
    name = "";
  }

  function remove(i: number) {
    list = vips.filter((_, j) => j !== i);
  }

  function move(i: number, by: number) {
    const j = i + by;
    if (j < 0 || j >= vips.length) return;
    const next = [...vips];
    [next[i], next[j]] = [next[j], next[i]];
    list = next;
  }
</script>

<ul class="vips">
  {#each vips as v, i (keyOf(v))}
    <li>
      <span class="kind"><Icon name={v.kind === "group" ? "groups" : v.kind === "number" ? "call" : "person"} size={16} /></span>
      <span class="txt"><strong>{v.name || v.number}</strong><small>{kindLabel(v.kind)}{v.number ? ` · ${v.number}` : ""}</small></span>
      <button class="icon" title={t("Nach oben")} aria-label={t("Nach oben")} disabled={disabled || i === 0} onclick={() => move(i, -1)}><Icon name="up" size={16} /></button>
      <button class="icon" title={t("Nach unten")} aria-label={t("Nach unten")} disabled={disabled || i === vips.length - 1} onclick={() => move(i, 1)}><Icon name="down" size={16} /></button>
      <button class="icon" title={t("Entfernen")} aria-label={t("Entfernen")} {disabled} onclick={() => remove(i)}><Icon name="trash" size={16} /></button>
    </li>
  {:else}
    <li class="muted">{t("Noch keine VIPs.")}</li>
  {/each}
</ul>

{#if !disabled}
  <div class="modes">
    <label><input type="radio" bind:group={mode} value="search" /> {t("Benutzer oder Gruppe")}</label>
    <label><input type="radio" bind:group={mode} value="number" /> {t("Rufnummer")}</label>
  </div>
  {#if mode === "search"}
    <input type="search" placeholder={t("Name suchen …")} bind:value={term} oninput={search} />
    {#if hits.length}
      <ul class="hits">
        {#each hits as c (c.kind + c.id)}
          <li>
            <button onclick={() => pick(c)}>
              <Icon name={c.kind === "group" ? "groups" : "person"} size={16} />
              <span>{c.name}</span>
              {#if c.number}<small>{c.number}</small>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {:else}
    <div class="row">
      <input placeholder={t("Rufnummer")} bind:value={number} onkeydown={(e) => e.key === "Enter" && addNumber()} />
      <input placeholder={t("Name (optional)")} bind:value={name} onkeydown={(e) => e.key === "Enter" && addNumber()} />
      <button class="add" disabled={!number.trim()} onclick={addNumber}><Icon name="plus" size={16} /> {t("Hinzufügen")}</button>
    </div>
  {/if}
{/if}
{#if notice}<p class="small notice">{notice}</p>{/if}

<style>
  .vips, .hits { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
  .vips li { display: flex; align-items: center; gap: 0.5rem; padding: 0.3rem 0.4rem; border: 1px solid var(--line); border-radius: 6px; background: var(--panel-2); }
  .vips li.muted { border: 0; background: none; color: var(--muted); padding: 0; }
  .kind { display: grid; color: var(--muted); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .txt strong { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt small { color: var(--muted); font-size: 0.78rem; }
  .icon { padding: 0.2rem; background: none; border: 0; color: var(--muted); display: grid; }
  .icon:hover:not(:disabled) { color: var(--text); }
  .icon:disabled { opacity: 0.35; }
  .modes { display: flex; gap: 1rem; margin: 0.6rem 0 0.4rem; }
  .modes label { display: flex; align-items: center; gap: 0.3rem; }
  .modes input { padding: 0; }
  input[type="search"] { width: 100%; box-sizing: border-box; }
  .hits { margin-top: 0.3rem; max-height: 12rem; overflow: auto; }
  .hits button { width: 100%; display: flex; align-items: center; gap: 0.5rem; text-align: left; background: none; }
  .hits button:hover { border-color: var(--accent); }
  .hits small { margin-left: auto; color: var(--muted); }
  .row { display: flex; gap: 0.4rem; flex-wrap: wrap; }
  .row input { flex: 1; min-width: 8rem; }
  .add { display: flex; align-items: center; gap: 0.3rem; }
  .small { font-size: 0.85rem; }
  .notice { color: var(--accent-text); margin: 0.4rem 0 0; }
</style>
