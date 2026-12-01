
class StarclxDockExtension {
    enable() {
        this._dock = new StarclxDock({Clutter, Gio, GLib, Meta, St, Main});
        this._dock.enable();
    }

    disable() {
        if (this._dock)
            this._dock.disable();
        this._dock = null;
    }
}

function init() {
    return new StarclxDockExtension();
}
