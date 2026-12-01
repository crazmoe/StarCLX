// StarCLX-Leisten: legt die VIP-Leiste und die angedockte Schnellwahl von
// StarCLX unter GNOME (Wayland) an den Bildschirmrand, hält sie über anderen
// Fenstern und reserviert ihren Platz wie ein Panel. GNOME erlaubt das einem
// Programm selbst nicht; die Erweiterung tut es für StarCLX.
//
// StarCLX schreibt je laufender Instanz eine Datei
// $XDG_RUNTIME_DIR/starclx-dock/<pid>.json mit dem gewünschten Stand:
//   { pid, monitor: {x, y}, vip: {on, height, title},
//     quick: {edge, autohide, delay, width, strip, title} }
// Grössen sind logische Pixel. Die Erweiterung sucht die Fenster der Instanz
// (Prozess und Titel) und legt sie an ihren Platz.
//
// Diese Datei hat keine Importe; die Bibliotheken kommen über `lib`. StarCLX
// ergänzt beim Installieren je nach GNOME-Version die passende Hülle.

var StarclxDock = class {
    constructor(lib) {
        this._lib = lib;
        /** Stand je Instanz (pid) */
        this._states = new Map();
        /** Platzhalter je Instanz und Leiste, die den Platz freihalten */
        this._struts = new Map();
        /** Schnellwahl je Instanz: ausgefahren, Maus drin/draussen seit */
        this._quick = new Map();
        /** VIP-Leiste je Instanz: Lage (für die Schnellwahl darüber) */
        this._vipRect = new Map();
        this._signals = [];
        this._windowSignals = new Map();
        this._placing = false;
        /** Zuletzt verlangte Lage je Fenster */
        this._asked = new WeakMap();
    }

    enable() {
        const {Gio, GLib, Main} = this._lib;
        this._dir = GLib.build_filenamev([GLib.get_user_runtime_dir(), 'starclx-dock']);
        GLib.mkdir_with_parents(this._dir, 0o700);
        this._monitor = Gio.File.new_for_path(this._dir).monitor_directory(Gio.FileMonitorFlags.NONE, null);
        this._monitorId = this._monitor.connect('changed', () => this._queueReload());
        this._signals.push([global.display, global.display.connect('window-created', (_d, w) => this._track(w))]);
        this._signals.push([Main.layoutManager, Main.layoutManager.connect('monitors-changed', () => this._layoutAll())]);
        this._signals.push([global.display, global.display.connect('workareas-changed', () => this._queueLayout())]);
        for (const actor of global.get_window_actors())
            this._track(actor.meta_window);
        this._reload();
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 120, () => {
            this._poll();
            return GLib.SOURCE_CONTINUE;
        });
    }

    disable() {
        const {GLib, Main} = this._lib;
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = 0;
        for (const id of [this._reloadId, this._layoutId])
            if (id)
                GLib.source_remove(id);
        this._reloadId = this._layoutId = 0;
        if (this._monitor) {
            this._monitor.disconnect(this._monitorId);
            this._monitor.cancel();
            this._monitor = null;
        }
        for (const [obj, id] of this._signals)
            obj.disconnect(id);
        this._signals = [];
        for (const [w, ids] of this._windowSignals)
            for (const id of ids)
                w.disconnect(id);
        this._windowSignals.clear();
        for (const actor of this._struts.values()) {
            Main.layoutManager.removeChrome(actor);
            actor.destroy();
        }
        this._struts.clear();
        this._states.clear();
        this._quick.clear();
        this._vipRect.clear();
    }

    // ── Stand von StarCLX lesen ────────────────────────────────────────────

    _queueReload() {
        const {GLib} = this._lib;
        if (this._reloadId)
            return;
        this._reloadId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 150, () => {
            this._reloadId = 0;
            this._reload();
            return GLib.SOURCE_REMOVE;
        });
    }

    _reload() {
        const {Gio, GLib} = this._lib;
        const next = new Map();
        try {
            const en = Gio.File.new_for_path(this._dir).enumerate_children('standard::name', Gio.FileQueryInfoFlags.NONE, null);
            let info;
            while ((info = en.next_file(null))) {
                const name = info.get_name();
                if (!/^\d+\.json$/.test(name))
                    continue;
                const pid = Number(name.slice(0, -5));
                // Abgestürzte Instanz: Datei liegen lassen, aber nicht beachten
                if (!GLib.file_test(`/proc/${pid}`, GLib.FileTest.EXISTS))
                    continue;
                try {
                    const [, bytes] = GLib.file_get_contents(GLib.build_filenamev([this._dir, name]));
                    const st = JSON.parse(new TextDecoder().decode(bytes));
                    st.pid = pid;
                    next.set(pid, st);
                } catch (e) {
                    // halb geschrieben; der nächste Wechsel liest sie wieder
                }
            }
            en.close(null);
        } catch (e) {
            logError(e, 'StarCLX-Leisten: Ordner nicht lesbar');
        }
        this._states = next;
        // Weggefallene Instanzen: Platz freigeben
        for (const key of [...this._struts.keys()]) {
            if (!next.has(Number(key.split(':')[0])))
                this._setStrut(key, null);
        }
        this._layoutAll();
    }

    // ── Fenster finden ─────────────────────────────────────────────────────

    _track(w) {
        if (!w || this._windowSignals.has(w))
            return;
        const ids = [
            w.connect('notify::title', () => this._queueLayout()),
            w.connect('position-changed', () => this._queueLayout()),
            w.connect('size-changed', () => this._queueLayout()),
            w.connect('unmanaged', () => {
                const list = this._windowSignals.get(w) ?? [];
                for (const id of list)
                    w.disconnect(id);
                this._windowSignals.delete(w);
            }),
        ];
        this._windowSignals.set(w, ids);
        this._queueLayout();
    }

    _find(pid, title) {
        if (!title)
            return null;
        for (const w of this._windowSignals.keys()) {
            if (w.get_pid() === pid && w.get_title() === title)
                return w;
        }
        return null;
    }

    // ── Anordnen ───────────────────────────────────────────────────────────

    _queueLayout() {
        const {GLib} = this._lib;
        if (this._placing || this._layoutId)
            return;
        this._layoutId = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            this._layoutId = 0;
            this._layoutAll();
            return GLib.SOURCE_REMOVE;
        });
    }

    /** Ist das Bühnen-Koordinatensystem logisch (gebrochene Skalierung)? */
    _logical() {
        const {Gio} = this._lib;
        try {
            const s = new Gio.Settings({schema_id: 'org.gnome.mutter'});
            return s.get_strv('experimental-features').includes('scale-monitor-framebuffer');
        } catch (e) {
            return false;
        }
    }

    _monitorFor(st) {
        const {Main} = this._lib;
        const mons = Main.layoutManager.monitors;
        const logical = this._logical();
        const want = st.monitor ?? {};
        const found = mons.find(m => {
            const k = logical ? 1 : m.geometry_scale;
            return Math.abs(m.x / k - (want.x ?? -1e9)) < 2 && Math.abs(m.y / k - (want.y ?? -1e9)) < 2;
        });
        const mon = found ?? Main.layoutManager.primaryMonitor;
        return {mon, k: logical ? 1 : mon.geometry_scale};
    }

    _layoutAll() {
        this._placing = true;
        try {
            for (const st of this._states.values())
                this._layout(st);
        } catch (e) {
            logError(e, 'StarCLX-Leisten');
        } finally {
            this._placing = false;
        }
    }

    _layout(st) {
        const {Main} = this._lib;
        const {mon, k} = this._monitorFor(st);
        if (!mon)
            return;
        const index = Main.layoutManager.monitors.indexOf(mon);
        const wa = Main.layoutManager.getWorkAreaForMonitor(index);
        const pid = st.pid;
        const quick = st.quick ?? {};
        const vip = st.vip ?? {};
        const quickWin = quick.edge ? this._find(pid, quick.title) : null;
        const vipWin = vip.on ? this._find(pid, vip.title) : null;

        // Oberer Rand ohne den Platz, den die VIP-Leiste selbst freihält
        const prev = this._vipRect.get(pid);
        let top = wa.y;
        if (prev && prev.mon === index && wa.y >= prev.y && wa.y <= prev.y + prev.h)
            top = prev.y;
        const bottom = wa.y + wa.height;
        const quickW = Math.round((quick.width ?? 300) * k);
        const pinned = !!quick.edge && !quick.autohide;

        // VIP-Leiste: oben über die ganze Breite, neben einer fest angedockten Schnellwahl
        if (vipWin) {
            const h = Math.round((vip.height ?? 36) * k);
            let x0 = mon.x, x1 = mon.x + mon.width;
            if (pinned && quickWin) {
                if (quick.edge === 'left')
                    x0 += quickW;
                else
                    x1 -= quickW;
            }
            this._vipRect.set(pid, {mon: index, y: top, h});
            this._setStrut(`${pid}:vip`, {x: x0, y: top, width: x1 - x0, height: h});
            this._place(vipWin, x0, top, x1 - x0, h);
        } else {
            this._vipRect.delete(pid);
            this._setStrut(`${pid}:vip`, null);
        }

        // Schnellwahl: ganze Höhe, über die VIP-Leiste hinauf, darüber liegend
        if (quickWin) {
            const q = this._quickState(pid);
            const open = !quick.autohide || q.open;
            const w = open ? quickW : Math.max(1, Math.round((quick.strip ?? 6) * k));
            const x = quick.edge === 'left' ? mon.x : mon.x + mon.width - w;
            const y = vipWin ? top : wa.y;
            q.rect = {x, y, width: w, height: bottom - y};
            this._setStrut(`${pid}:quick`, pinned
                ? {x: quick.edge === 'left' ? mon.x : mon.x + mon.width - quickW, y, width: quickW, height: bottom - y}
                : null);
            this._place(quickWin, x, y, w, bottom - y);
            quickWin.raise();
        } else {
            this._quick.delete(pid);
            this._setStrut(`${pid}:quick`, null);
        }
    }

    _quickState(pid) {
        let q = this._quick.get(pid);
        if (!q) {
            q = {open: false, inside: 0, outside: 0, rect: null};
            this._quick.set(pid, q);
        }
        return q;
    }

    /** Fenster an seinen Platz legen, immer im Vordergrund, auf allen Arbeitsflächen */
    _place(w, x, y, width, height) {
        try {
            // GNOME 49 kennt is_maximized()/unmaximize() ohne Angabe, ältere get_maximized()
            if (w.is_maximized?.())
                w.unmaximize();
            else if (w.get_maximized?.())
                w.unmaximize(this._lib.Meta.MaximizeFlags.BOTH);
        } catch (e) {
            // nicht maximierbar
        }
        if (!w.is_above())
            w.make_above();
        if (!w.is_on_all_workspaces())
            w.stick();
        const r = w.get_frame_rect();
        if (r.x === x && r.y === y && r.width === width && r.height === height)
            return;
        // Nimmt StarCLX eine Grösse nicht an, nicht endlos neu verlangen:
        // dieselbe Lage höchstens einmal pro Sekunde
        const want = `${x},${y},${width},${height}`;
        const last = this._asked.get(w);
        if (last && last.want === want && Date.now() - last.t < 1000)
            return;
        this._asked.set(w, {want, t: Date.now()});
        w.move_resize_frame(false, x, y, width, height);
    }

    /** Unsichtbarer Platzhalter, der den Platz am Rand freihält */
    _setStrut(key, rect) {
        const {Main, St} = this._lib;
        let actor = this._struts.get(key);
        if (!rect) {
            if (actor) {
                Main.layoutManager.removeChrome(actor);
                actor.destroy();
                this._struts.delete(key);
            }
            return;
        }
        if (!actor) {
            actor = new St.Widget({reactive: false, opacity: 0});
            Main.layoutManager.addChrome(actor, {affectsStruts: true, affectsInputRegion: false, trackFullscreen: true});
            this._struts.set(key, actor);
        }
        if (actor.x !== rect.x || actor.y !== rect.y)
            actor.set_position(rect.x, rect.y);
        if (actor.width !== rect.width || actor.height !== rect.height)
            actor.set_size(rect.width, rect.height);
    }

    // ── Einfahren der Schnellwahl ──────────────────────────────────────────

    /** Maus am Rand: nach der Wartezeit ausfahren; weg: nach 0,7 s einfahren,
     *  ausser die Maustaste ist gedrückt (Gespräch ziehen) */
    _poll() {
        const {Clutter} = this._lib;
        const [px, py, mods] = global.get_pointer();
        const now = Date.now();
        for (const st of this._states.values()) {
            const quick = st.quick ?? {};
            if (!quick.edge || !quick.autohide)
                continue;
            const q = this._quick.get(st.pid);
            if (!q?.rect)
                continue;
            const r = q.rect;
            const inside = px >= r.x && px < r.x + r.width && py >= r.y && py < r.y + r.height;
            const pressed = (mods & Clutter.ModifierType.BUTTON1_MASK) !== 0;
            if (!q.open) {
                q.outside = 0;
                if (!inside) {
                    q.inside = 0;
                    continue;
                }
                q.inside ||= now;
                if (now - q.inside >= (quick.delay ?? 1000)) {
                    q.open = true;
                    q.inside = 0;
                    this._layoutAll();
                }
            } else if (inside || pressed) {
                q.outside = 0;
            } else {
                q.outside ||= now;
                if (now - q.outside > 700) {
                    q.open = false;
                    q.outside = 0;
                    this._layoutAll();
                }
            }
        }
    }
};
