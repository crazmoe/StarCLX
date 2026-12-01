
export default class StarclxDockExtension extends Extension {
    enable() {
        this._dock = new StarclxDock({Clutter, Gio, GLib, Meta, St, Main});
        this._dock.enable();
    }

    disable() {
        this._dock?.disable();
        this._dock = null;
    }
}
