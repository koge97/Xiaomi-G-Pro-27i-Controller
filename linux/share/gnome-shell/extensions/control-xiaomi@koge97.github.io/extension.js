// Xiaomi G Pro 27i in Quick Settings. The app does the work; this only shows its state and sends
// it the changes over D-Bus. SPDX-License-Identifier: GPL-3.0-or-later
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {QuickMenuToggle, QuickSlider, SystemIndicator} from 'resource:///org/gnome/shell/ui/quickSettings.js';
import {Slider} from 'resource:///org/gnome/shell/ui/slider.js';

const APP = 'io.github.koge97.ControlXiaomi';
const SERVICE = `${APP}.Control`;
const PATH = '/io/github/koge97/ControlXiaomi/Control';
// While this name exists, the app does not show its own tray icon.
const PRESENCE = `${APP}.Shell`;

const Control = Gio.DBusProxy.makeProxyWrapper(`
<node>
  <interface name="${SERVICE}">
    <method name="SetBrightness"><arg type="u" direction="in"/></method>
    <method name="SetContrast"><arg type="u" direction="in"/></method>
    <method name="SetLevel"><arg type="u" direction="in"/></method>
    <method name="Refresh"/>
    <method name="Open"/>
    <property name="Connected" type="b" access="read"/>
    <property name="Model" type="s" access="read"/>
    <property name="Brightness" type="u" access="read"/>
    <property name="Contrast" type="u" access="read"/>
    <property name="Level" type="i" access="read"/>
  </interface>
</node>`);

const spanish = GLib.get_language_names()[0].startsWith('es');
const tr = (en, es) => spanish ? es : en;
const LEVELS = ['Off', tr('Low', 'Bajo'), tr('Medium', 'Medio'), tr('High', 'Alto')];

/** Ties a slider to a 0-100 value of the monitor. Returns the function that shows a new value. */
function bindSlider(slider, send) {
    let quiet = false, timer = 0;
    slider.connect('notify::value', () => {
        if (quiet)
            return;
        // Sent when the slider rests, not at every step.
        if (timer)
            GLib.source_remove(timer);
        timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 150, () => {
            timer = 0;
            send(Math.round(slider.value * 100));
            return GLib.SOURCE_REMOVE;
        });
    });
    slider.connect('destroy', () => {
        if (timer)
            GLib.source_remove(timer);
        timer = 0;
    });
    return value => {
        if (timer)
            return; // the user is moving it
        quiet = true;
        slider.value = value / 100;
        quiet = false;
    };
}

const BrightnessItem = GObject.registerClass(
class XiaomiBrightnessItem extends QuickSlider {
    _init(control) {
        super._init({
            iconName: 'display-brightness-symbolic',
            menuEnabled: true,
            menuButtonAccessibleName: tr('Open monitor menu', 'Abrir el menú del monitor'),
        });
        this.slider.accessible_name = tr('Monitor brightness', 'Brillo del monitor');
        this._showBrightness = bindSlider(this.slider, v => control.SetBrightnessAsync(v).catch(logError));

        const contrast = new Slider(0);
        contrast.accessible_name = tr('Contrast', 'Contraste');
        this._showContrast = bindSlider(contrast, v => control.SetContrastAsync(v).catch(logError));
        const row = new PopupMenu.PopupBaseMenuItem({activate: false});
        row.add_child(new St.Label({text: contrast.accessible_name, y_align: Clutter.ActorAlign.CENTER}));
        row.add_child(new St.Bin({style_class: 'slider-bin', child: contrast, x_expand: true, y_align: Clutter.ActorAlign.CENTER}));
        this.menu.addMenuItem(row);
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.menu.addAction(tr('Input and more…', 'Entrada y más…'), () => {
            Main.overview.hide();
            Main.panel.closeQuickSettings();
            control.OpenAsync().catch(logError);
        });
    }

    sync(control) {
        this.visible = control.Connected ?? false;
        if (!this.visible)
            return;
        this.menu.setHeader('video-display-symbolic', control.Model);
        this._showBrightness(control.Brightness);
        this._showContrast(control.Contrast);
    }
});

const DimmingToggle = GObject.registerClass(
class XiaomiDimmingToggle extends QuickMenuToggle {
    _init(control, icons) {
        super._init({title: 'Dimming', menuButtonAccessibleName: tr('Open local dimming menu', 'Abrir el menú de local dimming')});
        this._icons = icons;
        this._items = LEVELS.map((name, level) => {
            const item = new PopupMenu.PopupMenuItem(name);
            item.connect('activate', () => control.SetLevelAsync(level).catch(logError));
            this.menu.addMenuItem(item);
            return item;
        });
        // A click switches between Off and High.
        this.connect('clicked', () => control.SetLevelAsync(this.checked ? 0 : 3).catch(logError));
    }

    sync(control) {
        this.visible = control.Connected ?? false;
        const level = control.Level ?? -1;
        this.checked = level > 0;
        this.subtitle = LEVELS[level] ?? tr('Unknown', 'Desconocido');
        this.gicon = this._icons[level > 0 ? 1 : 0];
        this.menu.setHeader(this.gicon, 'Local dimming', tr('Zones of the Mini LED backlight', 'Zonas de la retroiluminación Mini LED'));
        this._items.forEach((item, i) =>
            item.setOrnament(i === level ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE));
    }
});

export default class XiaomiExtension extends Extension {
    enable() {
        this._presence = Gio.bus_own_name(Gio.BusType.SESSION, PRESENCE, Gio.BusNameOwnerFlags.NONE, null, null, null);
        this._control = new Control(Gio.DBus.session, SERVICE, PATH, (proxy, error) => {
            if (proxy !== this._control)
                return; // disabled in the meantime
            if (error)
                logError(error);
            else
                this._show();
        });
    }

    _show() {
        const icons = ['-off', ''].map(n => Gio.icon_new_for_string(`${APP}${n}-symbolic`));
        this._brightness = new BrightnessItem(this._control);
        this._dimming = new DimmingToggle(this._control, icons);
        this._indicator = new SystemIndicator();
        this._indicator.quickSettingsItems.push(this._dimming);

        const quick = Main.panel.statusArea.quickSettings;
        quick.addExternalIndicator(this._indicator);
        // Next to the system's own sliders, if they are where they are expected.
        const sibling = quick._brightness?.quickSettingsItems?.[0];
        if (sibling)
            quick.menu.insertItemBefore(this._brightness, sibling, 2);
        else
            quick.menu.addItem(this._brightness, 2);

        this._changed = this._control.connect('g-properties-changed', () => this._sync());
        // If the app closes, there is nothing to show; if it opens again, it announces its state.
        this._owner = this._control.connect('notify::g-name-owner', () => this._sync());
        this._opened = quick.menu.connect('open-state-changed', (_menu, open) => {
            if (open && this._control.g_name_owner)
                this._control.RefreshAsync().catch(logError);
        });
        this._sync();
    }

    _sync() {
        const state = this._control.g_name_owner ? this._control : {};
        this._brightness.sync(state);
        this._dimming.sync(state);
    }

    disable() {
        if (this._opened)
            Main.panel.statusArea.quickSettings.menu.disconnect(this._opened);
        for (const id of [this._changed, this._owner]) {
            if (id)
                this._control.disconnect(id);
        }
        this._opened = this._changed = this._owner = null;
        this._brightness?.destroy();
        this._dimming?.destroy();
        this._indicator?.destroy();
        this._brightness = this._dimming = this._indicator = this._control = null;
        Gio.bus_unown_name(this._presence);
        this._presence = null;
    }
}
