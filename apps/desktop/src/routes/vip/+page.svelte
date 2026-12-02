<script lang="ts">
  // VIP-Leiste: schmale, feste Leiste am oberen Bildschirmrand. Links die
  // selbst gewählten VIPs als Symbole (Bild oder Initialen, Farbe wie beim
  // Besetztlampenfeld), mit Abzeichen für ungelesene Chats und verpasste
  // Anrufe; rechts die Hinweise für alle anderen. Klick auf ein VIP ruft an
  // (holt heran, wenn es dort klingelt; im Gespräch: Rückfrage), Klick auf
  // ein Abzeichen öffnet Chat bzw. Rufliste im Hauptfenster.
  import { invoke } from "@tauri-apps/api/core";
  import { emit, listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import Icon from "#lib/Icon.svelte";
  import { connection, initConnection } from "#lib/connection.svelte.ts";
  import { initPhone, phone, run } from "#lib/plugins/call/phone.svelte.ts";
  import { avatarOf, consultAndTransfer, resetAvatars, retryAvatars, type UserState } from "#lib/plugins/fkeys/fkeys.svelte.ts";
  import { loadPrefs, prefs, type Vip } from "#lib/prefs.svelte.ts";
  import { searchable } from "#lib/numbers.ts";
  import { t } from "#lib/i18n.svelte.ts";

  type Entry = { id: string; name: string; number: string; incoming: boolean; missed: boolean; start: number; group_id: string; called_back: boolean };

  const vips = $derived((prefs.value?.vips ?? []) as Vip[]);
  let presence = $state<Record<string, UserState>>({});
  let unread = $state<Record<string, number>>({});
  let entries = $state<Entry[]>([]);
  /** Chat-Adresse je Kollege (User-ID) */
  let jids = $state<Record<string, string>>({});

  // Gesehen bis: verpasste Anrufe davor zählen nicht mehr (je VIP und gesamt)
  const SEEN = "vip-seen";
  let seen = $state<Record<string, number>>(readSeen());
  function readSeen(): Record<string, number> {
    try {
      return JSON.parse(localStorage.getItem(SEEN) ?? "{}") ?? {};
    } catch {
      return {};
    }
  }
  function markSeen(key: string) {
    seen = { ...seen, [key]: Date.now() };
    try {
      localStorage.setItem(SEEN, JSON.stringify(seen));
    } catch {
      // ohne Speicher gilt es bis zum Neustart
    }
  }

  const keyOf = (v: Vip) => `${v.kind}:${v.id || v.number}`;

  function sameNumber(a: string, b: string) {
    const x = a.replace(/\D/g, "");
    const y = b.replace(/\D/g, "");
    if (!x || !y) return false;
    return x.length > 6 && y.length > 6 ? searchable(x) === searchable(y) : x === y;
  }

  const open = (e: Entry) => e.incoming && e.missed && !e.called_back;

  function missedOf(v: Vip): Entry[] {
    const since = Math.max(seen[keyOf(v)] ?? 0, seen.all ?? 0);
    return entries.filter(
      (e) =>
        open(e) &&
        e.start > since &&
        (v.kind === "group" ? e.group_id === v.id : sameNumber(e.number, v.number) || (v.kind === "user" && !!e.name && e.name === v.name)),
    );
  }
  const missedAll = $derived(entries.filter((e) => open(e) && e.start > (seen.all ?? 0)).length);
  const unreadAll = $derived(Object.values(unread).reduce((a, b) => a + b, 0));
  const chatOf = (v: Vip) => (v.kind === "user" && jids[v.id] ? unread[jids[v.id]] ?? 0 : 0);

  /** Farbe wie beim Besetztlampenfeld */
  function color(v: Vip): string {
    const s = v.kind === "number" ? undefined : presence[v.id];
    if (!s) return "";
    if (s.telephony === "ringing") return "ringing";
    if (s.telephony === "active") return "busy";
    if (s.telephony === "queue_pause") return "wrapup";
    if (s.dnd) return "dnd";
    return s.telephony === "unavailable" ? "off" : "free";
  }
  const initials = (name: string) =>
    name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase())
      .join("");
  const stateText = (c: string) => ({ busy: t("im Gespräch"), ringing: t("klingelt"), wrapup: t("Nachbearbeitung"), free: t("frei"), off: t("nicht erreichbar"), dnd: t("Bitte nicht stören") })[c] ?? "";

  function title(v: Vip) {
    const m = missedOf(v).length;
    const c = chatOf(v);
    return [
      v.name || v.number,
      v.name ? v.number : "",
      stateText(color(v)),
      m ? t("{n} verpasste Anrufe", { n: m }) : "",
      c ? t("{n} ungelesene Nachrichten", { n: c }) : "",
    ]
      .filter(Boolean)
      .join(" · ");
  }

  /** Klick: heranholen, wenn es klingelt; im Gespräch Rückfrage; sonst anrufen */
  async function press(v: Vip) {
    const active = phone.status.calls.find((c) => c.phase === "connected" && !c.consultation_of);
    if (v.kind !== "number" && presence[v.id]?.telephony === "ringing" && !active) {
      await run("fkey_grab", { userId: v.id });
      return;
    }
    if (!v.number) return;
    if (active) {
      await consultAndTransfer(active, v.number);
      return;
    }
    markSeen(keyOf(v));
    await run("phone_dial", { number: v.number });
  }

  async function openChat(v?: Vip) {
    let peer: string | undefined = v ? jids[v.id] : Object.keys(unread).find((p) => unread[p] > 0);
    if (v && !peer) {
      peer = await invoke<string>("favorite_chat_jid", { userId: v.id }).catch(() => undefined);
    }
    invoke("vip_open", { tab: "chat", peer: peer ?? null });
  }

  function openJournal(key: string) {
    markSeen(key);
    invoke("vip_open", { tab: "journal", peer: null });
  }

  // Präsenz und Chat-Adressen der Kollegen und Gruppen holen
  async function watch() {
    const list = vips;
    const users = list.filter((v) => v.kind === "user").map((v) => v.id);
    const groups = list.filter((v) => v.kind === "group").map((v) => v.id);
    try {
      await invoke("vip_watch", { users, groups });
      presence = await invoke<Record<string, UserState>>("fkey_presence");
    } catch {
      // nicht angemeldet; beim nächsten "session" wieder
    }
    for (const id of users) {
      if (jids[id]) continue;
      invoke<string>("favorite_chat_jid", { userId: id }).then((j) => (jids[id] = j), () => {});
    }
  }

  async function loadJournal() {
    entries = await invoke<Entry[]>("journal_entries").catch(() => []);
  }

  $effect(() => {
    // Neu verfolgen, wenn sich die VIPs ändern
    void JSON.stringify(vips);
    watch();
  });

  onMount(() => {
    initPhone();
    initConnection();
    loadPrefs().catch(() => {});
    loadJournal();
    const offs = [
      listen<Record<string, UserState>>("fkey-presence", (e) => (presence = e.payload)),
      listen<Entry[]>("journal", (e) => (entries = e.payload)),
      // Ungelesen führt das Hauptfenster; es meldet jede Änderung
      listen<Record<string, number>>("chat-unread", (e) => (unread = e.payload)),
      listen("prefs-saved", () => loadPrefs().catch(() => {})),
      listen("session", () => { jids = {}; resetAvatars(); watch(); loadJournal(); }),
      listen("resumed", () => { retryAvatars(); watch(); loadJournal(); }),
      listen("logged-out", () => { resetAvatars(); presence = {}; unread = {}; entries = []; jids = {}; }),
    ];
    emit("chat-unread-query");
    return () => offs.forEach((p) => p.then((off) => off()));
  });
</script>

<main class="bar">
  <div class="vips">
    {#each vips as v (keyOf(v))}
      {@const c = color(v)}
      {@const m = missedOf(v).length}
      {@const n = chatOf(v)}
      <div class="vip {c}">
        <button class="pic" title={title(v)} aria-label={title(v)} onclick={() => press(v)}>
          {#if v.kind === "group"}
            <Icon name="groups" size={16} />
          {:else if v.kind === "number"}
            <Icon name="call" size={15} />
          {:else}
            {@const img = avatarOf(v.id)}
            {#if img}<img src={img} alt="" />{:else}{initials(v.name || v.number)}{/if}
          {/if}
        </button>
        {#if m}
          <button class="badge missed" title={t("{n} verpasste Anrufe", { n: m })} onclick={() => openJournal(keyOf(v))}>{m > 9 ? "9+" : m}</button>
        {/if}
        {#if n}
          <button class="badge chat" title={t("{n} ungelesene Nachrichten", { n })} onclick={() => openChat(v)}>{n > 9 ? "9+" : n}</button>
        {/if}
      </div>
    {:else}
      <span class="muted">{t("Keine VIPs. Hinzufügen unter Einstellungen → Personalisierung → VIP-Leiste.")}</span>
    {/each}
  </div>
  <div class="info">
    {#if !connection.online}<span class="offline" title={t("Keine Verbindung zur Anlage")}></span>{/if}
    <button class="note" class:on={unreadAll > 0} title={t("{n} ungelesene Nachrichten", { n: unreadAll })} onclick={() => openChat()}>
      <Icon name="chat" size={16} />{#if unreadAll}<span>{unreadAll}</span>{/if}
    </button>
    <button class="note missed" class:on={missedAll > 0} title={t("{n} verpasste Anrufe", { n: missedAll })} onclick={() => openJournal("all")}>
      <Icon name="missed" size={16} />{#if missedAll}<span>{missedAll}</span>{/if}
    </button>
  </div>
</main>

<style>
  :global(html), :global(body) { margin: 0; height: 100%; overflow: hidden; background: var(--bar); }
  .bar { height: 100vh; box-sizing: border-box; display: flex; align-items: center; gap: 0.5rem; padding: 0 0.5rem; border-bottom: 1px solid var(--line); user-select: none; }
  /* Volle Höhe und etwas Rand: Ring und Abzeichen ragen über das Bild hinaus und würden sonst abgeschnitten */
  .vips { flex: 1; min-width: 0; align-self: stretch; display: flex; align-items: center; gap: 0.5rem; padding: 0 5px; overflow: hidden; }
  .vip { position: relative; flex: none; width: 30px; height: 30px; }
  .pic {
    width: 30px; height: 30px; padding: 0; border-radius: 50%; overflow: hidden; display: grid; place-items: center;
    background: #c9ccd0; color: #555b62; font-size: 0.7rem; font-weight: 600; border: 0;
    box-shadow: 0 0 0 2px #69737d;
  }
  .pic img { width: 100%; height: 100%; object-fit: cover; }
  .free .pic { box-shadow: 0 0 0 2px var(--green); }
  .busy .pic { box-shadow: 0 0 0 2px var(--red); }
  .ringing .pic { box-shadow: 0 0 0 2px var(--yellow); animation: ring 0.9s ease-in-out infinite; }
  .wrapup .pic { box-shadow: 0 0 0 2px var(--accent); }
  .dnd .pic { box-shadow: 0 0 0 2px var(--red); opacity: 0.8; }
  .off .pic { opacity: 0.55; }
  @keyframes ring { 50% { box-shadow: 0 0 0 4px var(--yellow); } }
  .badge {
    position: absolute; min-width: 14px; height: 14px; padding: 0 3px; border-radius: 7px; border: 1px solid var(--bar);
    font-size: 9px; line-height: 12px; font-weight: 700; color: #fff; box-sizing: border-box;
  }
  .badge.missed { right: -5px; top: -4px; background: var(--red); }
  .badge.chat { right: -5px; bottom: -4px; background: #2f80ed; }
  .info { flex: none; display: flex; align-items: center; gap: 0.35rem; }
  .note { display: flex; align-items: center; gap: 0.2rem; padding: 0.15rem 0.4rem; border: 0; background: none; color: var(--muted); font-size: 0.75rem; font-weight: 600; }
  .note.on { color: #fff; background: #2f80ed; border-radius: 10px; }
  .note.missed.on { background: var(--red); }
  .offline { width: 8px; height: 8px; border-radius: 50%; background: var(--red); }
  .muted { color: var(--muted); font-size: 0.75rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
