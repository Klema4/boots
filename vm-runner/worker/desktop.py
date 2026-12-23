"""Private X11 desktop. Only the helper transports input and frames."""
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import time

SETTINGS_COMMAND = "python3 -I /opt/desktop.py settings"
WIDTH, HEIGHT = 1152, 720
os.environ.update(DISPLAY=":21", HOME="/tmp", LANG="C.UTF-8", XDG_RUNTIME_DIR="/tmp/boots-runtime")
SILENT = dict(stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def launch(*args):
    return subprocess.Popen(args, cwd="/work", start_new_session=True, **SILENT)


def start():
    Path("/tmp/boots-runtime").mkdir(mode=0o700, exist_ok=True)
    if not Path("/tmp/.X11-unix/X21").exists():
        server = launch("Xvfb", ":21", "-screen", "0", f"{WIDTH}x{HEIGHT}x24",
                        "-nolisten", "tcp", "-noreset", "-extension", "MIT-SHM")
        for _ in range(100):
            if server.poll() is not None:
                raise RuntimeError("Display failed")
            if Path("/tmp/.X11-unix/X21").exists():
                break
            time.sleep(.025)
        time.sleep(.1)
        launch("dbus-run-session", "--", sys.executable, "-I", __file__, "shell")
        # Give the panel and window manager time to map before the first frame.
        time.sleep(.65)


def favorites(online):
    return [
        ("Chromium", "browser", "chromium https://www.google.com/" if online else "chromium --no-first-run --disable-gpu --disable-dev-shm-usage file:///work/"),
        ("Files", "files", "env -u GTK_THEME GSK_RENDERER=cairo nautilus --new-window /work"),
        ("Editor", "editor", "mousepad"),
        ("Terminal", "terminal", "xfce4-terminal --working-directory=/work --title=Terminal --dynamic-title-mode=none --command=/bin/bash"),
    ]


def applications():
    """Search a fixed list of guest apps. Search terms never become commands."""
    import gi
    import shlex
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk, Gdk, GdkPixbuf

    apps = favorites(Path("/tmp/.boots-web").is_file()) + [
        ("Python", "python", "xfce4-terminal --working-directory=/work --title=Python --command=python3"),
        ("Settings", "settings", SETTINGS_COMMAND),
        ("Appearance", "appearance", "xfce4-appearance-settings"),
        ("Desktop", "desktop", "xfdesktop-settings"),
        ("Keyboard", "keyboard", "xfce4-keyboard-settings"),
        ("Mouse", "mouse", "xfce4-mouse-settings"),
    ]
    window = Gtk.Window(title="Applications", name="apps-window", decorated=False,
                        skip_taskbar_hint=True, resizable=False)
    window.set_position(Gtk.WindowPosition.CENTER)
    screen = window.get_screen()
    if screen.get_rgba_visual():
        window.set_visual(screen.get_rgba_visual())
    window.connect("destroy", lambda *_: Gtk.main_quit())
    window.connect("focus-out-event", lambda *_: window.destroy())

    def handle_key(_, event):
        if event.keyval == Gdk.KEY_Escape:
            window.destroy()
            return True
        return False

    window.connect("key-press-event", handle_key)
    body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=14, name="apps-body")
    window.add(body)
    search = Gtk.SearchEntry(placeholder_text="Search applications")
    body.add(search)
    grid = Gtk.Grid(column_spacing=4, row_spacing=8, column_homogeneous=True)
    grid.set_size_request(546, 204)
    body.add(grid)
    buttons = []

    def open_app(_, command):
        launch(*shlex.split(command))
        window.destroy()

    for name, icon, command in apps:
        button = Gtk.Button()
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5)
        pix = GdkPixbuf.Pixbuf.new_from_file_at_size(f"/opt/boots/{icon}.svg", 62, 62)
        box.add(Gtk.Image.new_from_pixbuf(pix))
        box.add(Gtk.Label(label=name))
        button.add(box)
        button.connect("clicked", open_app, command)
        buttons.append((name.casefold(), button))

    def refresh(*_):
        term = search.get_text().strip().casefold()
        for child in grid.get_children():
            grid.remove(child)
        matches = [button for name, button in buttons if term in name]
        for i, button in enumerate(matches):
            grid.attach(button, i % 5, i // 5, 1, 1)
        if not matches:
            grid.attach(Gtk.Label(label="No matching applications"), 0, 0, 5, 2)
        grid.show_all()

    def activate(*_):
        first = grid.get_child_at(0, 0)
        if isinstance(first, Gtk.Button):
            first.clicked()

    search.connect("changed", refresh)
    search.connect("activate", activate)
    search.connect("stop-search", lambda *_: window.destroy())
    refresh()
    window.show_all()
    search.grab_focus()
    Gtk.main()


def dock_settings(back, advanced):
    """Edit the Boots launcher panel on this guest's Xfce session bus."""
    from gi.repository import Gio, GLib, Gtk, GdkPixbuf

    page = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12, name="pref-dock")
    buttons = Gtk.Box(spacing=8)
    previous = Gtk.Button.new_from_icon_name("go-previous-symbolic", Gtk.IconSize.MENU)
    previous.set_tooltip_text("Back to settings")
    previous.connect("clicked", lambda *_: back())
    buttons.add(previous)
    buttons.add(Gtk.Label(label="Dock & Panel", name="pref-heading"))
    more = Gtk.Button(label="Advanced…")
    more.connect("clicked", lambda *_: launch(*advanced))
    buttons.pack_end(more, False, False, 0)
    page.add(buttons)
    notice = Gtk.Label(label="Dock settings are unavailable. Open Advanced to check the panel.",
                       name="pref-detail", wrap=True)
    page.pack_end(notice, False, False, 0)
    notice.set_no_show_all(True)

    base = "/panels/panel-1/"
    try:
        bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

        def call(method, signature, *args):
            return bus.call_sync("org.xfce.Xfconf", "/org/xfce/Xfconf", "org.xfce.Xfconf",
                                 method, GLib.Variant(signature, ("xfce4-panel", *args)),
                                 None, Gio.DBusCallFlags.NONE, 1200, None).unpack()

        props, = call("GetAllProperties", "(ss)", base[:-1])
        size = props[base + "size"]
        locked = props[base + "position-locked"]
        hide = props.get(base + "autohide-behavior", 0)
    except (GLib.Error, KeyError):
        notice.show()
        return page

    preview = Gtk.Box(name="dock-preview", height_request=120)
    tiles = Gtk.Box(name="dock-tiles", spacing=5, halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
    preview.pack_start(tiles, True, True, 0)
    page.add(preview)

    def render():
        for child in tiles.get_children():
            child.destroy()
        for icon in ("apps", "browser", "files", "editor", "terminal"):
            pixels = max(24, min(size - 8, 64))
            pix = GdkPixbuf.Pixbuf.new_from_file_at_size(f"/opt/boots/{icon}.svg", pixels, pixels)
            tiles.add(Gtk.Image.new_from_pixbuf(pix))
        tiles.show_all()

    def write(key, kind, value):
        call("SetProperty", "(ssv)", base + key, GLib.Variant(kind, value))

    def change(key, value):
        nonlocal size, locked
        try:
            if key == "size":
                write("icon-size", "u", value - 8)
                size = value
            elif key == "position-locked":
                locked = value
            write(key, "b" if isinstance(value, bool) else "u", value)
            if key != "autohide-behavior" and size in (48, 62, 72):
                bg = props.get(base + "background-image", "")
                if bg.startswith("/opt/boots/dock-"):
                    write("background-image", "s", f"/opt/boots/dock-{size}-{int(locked)}.svg")
            render()
        except GLib.Error:
            notice.show()
            options.set_sensitive(False)

    options = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=1, name="dock-options")
    page.add(options)

    def option(label, control):
        line = Gtk.Box(spacing=12)
        line.add(Gtk.Label(label=label, name="pref-label"))
        line.pack_end(control, False, False, 0)
        options.add(line)

    def segments(label, key, selected, choices):
        group = Gtk.Box(spacing=2, name="dock-segments")
        first = None
        # An advanced custom size must not appear as the first preset.
        if selected not in dict(choices).values():
            choices = [(f"{selected} px", selected)] + choices
        for text, value in choices:
            button = Gtk.RadioButton.new_with_label_from_widget(first, text)
            if first is None:
                first = button
            button.set_mode(False)
            button.set_active(value == selected)
            button.connect("toggled", lambda b, v=value: change(key, v) if b.get_active() else None)
            group.add(button)
        option(label, group)
        return group

    segments("Size", "size", size, [("Small", 48), ("Medium", 62), ("Large", 72)])
    hiding = segments("Auto-hide", "autohide-behavior", hide, [("Never", 0), ("Smart", 1), ("Always", 2)])
    hiding.set_tooltip_text("Smart hides the dock when a window overlaps it.")
    lock = Gtk.Switch(active=locked, valign=Gtk.Align.CENTER)
    lock.connect("notify::active", lambda b, _: change("position-locked", b.get_active()))
    option("Lock position", lock)
    render()
    return page


def settings():
    """A searchable front end for the guest's installed Xfce preference panels."""
    import gi
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gdk, GdkPixbuf, Gtk

    sections = [
        ("Desktop", "user-desktop", [
            ("Appearance", "Theme, icons and fonts", "appearance", "xfce4-appearance-settings"),
            ("Wallpaper", "Desktop background, menus and icons", "wallpaper", "xfdesktop-settings"),
            ("Dock & Panel", "Size, auto-hide and position", "panel", "xfce4-panel --preferences"),
            ("Window Manager", "Title bars, focus and snapping", "windows", "xfwm4-settings"),
            ("Workspaces", "Virtual desktops and screen margins", "spaces", "xfwm4-workspace-settings"),
        ]),
        ("Applications", "view-grid", [
            ("Default Applications", "Browser, mail and file types", "apps", "xfce4-mime-settings"),
            ("File Manager", "Thunar views and behavior", "files", "thunar-settings"),
            ("Text Editor", "Mousepad fonts, indentation and tabs", "editor", "mousepad --preferences"),
            ("Terminal", "Shell, shortcuts and colors", "terminal", "xfce4-terminal --preferences"),
        ]),
        ("Devices", "boots-devices", [
            ("Display", "Resolution, scale and rotation", "desktop", "xfce4-display-settings"),
            ("Keyboard", "Layouts, shortcuts and key repeat", "keyboard", "xfce4-keyboard-settings"),
            ("Mouse & Touchpad", "Pointer speed, scrolling and clicks", "mouse", "xfce4-mouse-settings"),
            ("Color Profiles", "Device color management", "color", "xfce4-color-settings"),
        ]),
        ("System", "boots-system", [
            ("Accessibility", "Assistive features and sticky keys", "access", "xfce4-accessibility-settings"),
            ("Session & Startup", "Autostart and session preferences", "startup", "xfce4-session-settings"),
            ("Window Manager Tweaks", "Compositor, cycling and placement", "tweaks", "xfwm4-tweaks-settings"),
            ("Settings Editor", "Advanced Xfce configuration", "settings", "xfce4-settings-editor"),
        ]),
    ]

    app = Gtk.Application(application_id="org.boots.DesktopSettings")

    def activate(application):
        if application.get_active_window():
            application.get_active_window().present()
            return
        window = Gtk.ApplicationWindow(application=application, title="Settings", name="preferences")
        window.set_icon_from_file("/opt/boots/settings.svg")
        window.set_default_size(760, 458)
        window.set_position(Gtk.WindowPosition.CENTER)
        layout = Gtk.Box()
        window.add(layout)
        side = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, name="pref-side", spacing=16)
        layout.add(side)
        search = Gtk.SearchEntry(placeholder_text="Search settings", width_chars=14)
        side.add(search)
        nav = Gtk.ListBox(name="pref-nav")
        side.add(nav)
        for title, icon, _ in sections:
            line = Gtk.Box(spacing=11)
            line.add(Gtk.Image.new_from_icon_name(icon + "-symbolic", Gtk.IconSize.BUTTON))
            line.add(Gtk.Label(label=title))
            nav.add(line)
        note = Gtk.Box(spacing=10, name="pref-note")
        note.add(Gtk.Image.new_from_pixbuf(GdkPixbuf.Pixbuf.new_from_file_at_size("/opt/boots/boots.svg", 25, 25)))
        note.add(Gtk.Label(label="Changes last for\nthis session only.", xalign=0))
        side.pack_end(note, False, False, 0)

        content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, name="pref-content", spacing=16)
        layout.pack_start(content, True, True, 0)
        heading = Gtk.Label(name="pref-heading", xalign=0)
        overview = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=16)
        content.pack_start(overview, True, True, 0)
        overview.add(heading)
        scroll = Gtk.ScrolledWindow(hscrollbar_policy=Gtk.PolicyType.NEVER)
        overview.pack_start(scroll, True, True, 0)
        rows = Gtk.ListBox(name="pref-rows", selection_mode=Gtk.SelectionMode.NONE, valign=Gtk.Align.START)
        scroll.add(rows)
        empty = Gtk.Label(label="No matching settings", name="pref-empty", margin_top=80)
        overview.add(empty)
        entries = {}
        for index, (title, _, items) in enumerate(sections):
            for label, detail, icon, command in items:
                line = Gtk.Box(spacing=13)
                pix = GdkPixbuf.Pixbuf.new_from_file_at_size(f"/opt/boots/{icon}.svg", 42, 42)
                line.add(Gtk.Image.new_from_pixbuf(pix))
                text = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, valign=Gtk.Align.CENTER)
                text.add(Gtk.Label(label=label, name="pref-label", xalign=0))
                text.add(Gtk.Label(label=detail, name="pref-detail", xalign=0))
                line.add(text)
                line.pack_end(Gtk.Image.new_from_icon_name("go-next-symbolic", Gtk.IconSize.MENU), False, False, 0)
                row = Gtk.ListBoxRow()
                row.add(line)
                row.show_all()
                entries[row] = (index, f"{title} {label} {detail}".casefold(), command.split())

        current = 0

        def back():
            for child in content.get_children():
                if child != overview:
                    child.destroy()
            overview.show()

        def refresh(*_):
            back()
            query = search.get_text().casefold().split()
            heading.set_text("Search results" if query else sections[current][0])
            if query:
                nav.unselect_all()
            else:
                nav.select_row(nav.get_row_at_index(current))
            for row in rows.get_children():
                rows.remove(row)
            for row, (index, keywords, _) in entries.items():
                match = all(word in keywords for word in query) if query else index == current
                if match:
                    rows.add(row)
            found = bool(rows.get_children())
            scroll.set_visible(found)
            empty.set_visible(not found)
            scroll.get_vadjustment().set_value(0)

        def switch(_, row):
            nonlocal current
            if row is not None and (row.get_index() != current or search.get_text().strip()):
                current = row.get_index()
                if search.get_text():
                    search.set_text("")
                else:
                    refresh()

        def open_panel(_, row):
            command = entries[row][2]
            if command[0] == "xfce4-panel":
                overview.hide()
                page = dock_settings(back, command)
                content.pack_start(page, True, True, 0)
                page.show_all()
            else:
                launch(*command)

        def open_first(_):
            first = rows.get_row_at_index(0)
            if first and overview.get_visible():
                first.activate()

        def keypress(_, event):
            if event.keyval == Gdk.KEY_Escape:
                if not overview.get_visible():
                    back()
                elif search.get_text():
                    search.set_text("")
                else:
                    window.close()
                return True
            if event.keyval == Gdk.KEY_f and event.state & Gdk.ModifierType.CONTROL_MASK:
                search.grab_focus()
                return True
            return False

        nav.connect("row-selected", switch)
        nav.connect("row-activated", lambda *_: back())
        rows.connect("row-activated", open_panel)
        search.connect("changed", refresh)
        search.connect("activate", open_first)
        window.connect("key-press-event", keypress)
        window.show_all()
        refresh()
        nav.get_selected_row().grab_focus()

    app.connect("activate", activate)
    app.run([])


def calendar_button(bar):
    """A popover inside the 36px dock would be clipped by its X11 window."""
    import calendar
    from datetime import date, timedelta
    from gi.repository import Gdk, Gtk

    clock = Gtk.ToggleButton(name="clock")
    popup = Gtk.Window(title="Calendar", name="calendar-window", decorated=False,
                       resizable=False, skip_taskbar_hint=True, skip_pager_hint=True,
                       transient_for=bar, type_hint=Gdk.WindowTypeHint.DIALOG)
    popup.set_keep_above(True)
    visual = bar.get_screen().get_rgba_visual()
    if visual:
        popup.set_visual(visual)
    body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10, name="calendar-card")
    popup.add(body)
    header = Gtk.Box(spacing=4)
    body.add(header)
    title = Gtk.Label(name="month-title", xalign=0)
    header.pack_start(title, True, True, 4)
    grid = Gtk.Grid(column_homogeneous=True, row_spacing=3, column_spacing=3)
    body.add(grid)
    selected = date.today()
    days = []

    def select(day):
        nonlocal selected
        if not 2 <= day.year <= 9998:
            return
        selected = day
        title.set_text(day.strftime("%B %Y"))
        first = day.replace(day=1)
        start = first - timedelta(days=first.weekday())
        today = date.today()
        for i, button in enumerate(days):
            value = start + timedelta(days=i)
            button.set_label(str(value.day))
            button.set_name("picked" if value == day else "today" if value == today
                            else "day" if value.month == day.month else "adjacent")
            button.get_accessible().set_name(value.strftime("%A %d %B %Y"))

    def change_month(delta):
        year, month = divmod(selected.year * 12 + selected.month - 1 + delta, 12)
        if 2 <= year <= 9998:
            last = calendar.monthrange(year, month + 1)[1]
            select(date(year, month + 1, min(last, selected.day)))

    def choose(_, index):
        first = selected.replace(day=1)
        select(first + timedelta(days=index - first.weekday()))

    for delta, direction in [(-1, "previous"), (0, "today"), (1, "next")]:
        if delta:
            control = Gtk.Button.new_from_icon_name(f"go-{direction}-symbolic", Gtk.IconSize.MENU)
            control.get_accessible().set_name(direction.title() + " month")
            control.connect("clicked", lambda _, step=delta: change_month(step))
        else:
            control = Gtk.Button(label="Today", name="jump-today")
            control.connect("clicked", lambda _: select(date.today()))
        header.add(control)
    for i, name in enumerate(calendar.day_abbr):
        grid.attach(Gtk.Label(label=name, name="weekday"), i, 0, 1, 1)
    for i in range(42):
        button = Gtk.Button()
        button.connect("clicked", choose, i)
        grid.attach(button, i % 7, 1 + i // 7, 1, 1)
        days.append(button)

    def toggle(button):
        if not button.get_active():
            popup.hide()
            return
        select(date.today())
        body.show_all()
        size = popup.get_preferred_size().natural_size
        x, y = bar.get_position()
        popup.move(x + bar.get_allocated_width() - size.width - 10,
                   y + bar.get_allocated_height() + 6)
        popup.present()

    def dismiss(*_):
        clock.set_active(False)
        return True

    def keypress(_, event):
        jumps = {Gdk.KEY_Left: -1, Gdk.KEY_Right: 1, Gdk.KEY_Up: -7, Gdk.KEY_Down: 7}
        if event.keyval in jumps:
            select(selected + timedelta(days=jumps[event.keyval]))
            return True
        if event.keyval == Gdk.KEY_Escape:
            return dismiss()
        if event.keyval in (Gdk.KEY_Page_Up, Gdk.KEY_Page_Down):
            change_month(-1 if event.keyval == Gdk.KEY_Page_Up else 1)
            return True
        return False

    clock.connect("toggled", toggle)
    popup.connect("focus-out-event", dismiss)
    popup.connect("delete-event", dismiss)
    popup.connect("key-press-event", keypress)
    return clock


def watch_panel_tooltips(d):
    """GTK can place the panel's override-redirect tooltips below the Xvfb screen."""
    from gi.repository import GLib
    from Xlib import X, Xatom, error

    root = d.screen().root
    window_type = d.intern_atom("_NET_WM_WINDOW_TYPE")
    tooltip = d.intern_atom("_NET_WM_WINDOW_TYPE_TOOLTIP")
    dock = d.intern_atom("_NET_WM_WINDOW_TYPE_DOCK")
    root.change_attributes(event_mask=X.SubstructureNotifyMask)
    d.flush()

    def position(window):
        kind = window.get_full_property(window_type, Xatom.ATOM)
        if not kind or tooltip not in kind.value or window.get_wm_class() != ("xfce4-panel", "Xfce4-panel"):
            return
        # The root child under the pointer is Xfwm's panel frame, even when
        # auto-hide is enabled and the panel does not reserve a work area.
        pointer = root.query_pointer()
        frame = pointer.child
        if not frame or frame == window:
            return
        client = frame.query_pointer().child
        kind = client and client.get_full_property(window_type, Xatom.ATOM)
        if not kind or dock not in kind.value:
            return  # Preferences dialogs also belong to xfce4-panel.
        panel = frame.get_geometry()
        tip = window.get_geometry()
        above = panel.y - tip.height - 8
        y = above if above >= 0 else panel.y + panel.height + 8
        x = tip.x
        # Center over the launcher even when hovered at its edge. The two
        # handles on an unlocked panel take up an extra 13px at each end.
        extra = panel.width - 5 * panel.height
        if extra in (0, 26):
            start = panel.x + extra // 2
            index = (pointer.root_x - start) // panel.height
            if 0 <= index < 5:
                x = start + index * panel.height + (panel.height - tip.width) // 2
        window.configure(x=max(0, min(x, WIDTH - tip.width)),
                         y=max(0, min(y, HEIGHT - tip.height)), onerror=error.CatchError(error.BadWindow))
        d.flush()

    def mapped(*_):
        while d.pending_events():
            event = d.next_event()
            if event.type == X.MapNotify and event.override:
                try:
                    position(event.window)
                except (error.BadWindow, error.BadDrawable):
                    pass  # The pointer left before the tooltip was measured.
        return True

    GLib.io_add_watch(d.fileno(), GLib.IO_IN, mapped)


def menu_bar(online):
    """Native GTK menus and the guest window list, independent of dock size."""
    import gi
    import shlex
    gi.require_version("Gtk", "3.0")
    gi.require_version("Wnck", "3.0")
    from gi.repository import Gdk, GdkPixbuf, GLib, Gtk, Wnck
    from Xlib import Xatom, display

    screen = Wnck.Screen.get_default()
    screen.force_update()
    bar = Gtk.Window(name="boots-bar", decorated=False, resizable=False, accept_focus=False,
                     skip_taskbar_hint=True, skip_pager_hint=True, type_hint=Gdk.WindowTypeHint.DOCK)
    bar.set_default_size(WIDTH, 36)
    bar.stick()
    bar.move(0, 0)
    row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL)
    bar.add(row)
    menus = Gtk.MenuBar()
    row.pack_start(menus, False, False, 8)

    def picture(name, size):
        pix = GdkPixbuf.Pixbuf.new_from_file_at_size(f"/opt/boots/{name}.svg", size, size)
        return Gtk.Image.new_from_pixbuf(pix)

    def submenu(label, logo=False):
        item = Gtk.MenuItem()
        if logo:
            box = Gtk.Box(spacing=7, name="brand")
            box.add(picture("boots", 21))
            box.add(Gtk.Label(label=label))
            item.add(box)
        else:
            item.add(Gtk.Label(label=label))
        menus.append(item)
        menu = Gtk.Menu(name="boots-menu")
        menu.set_reserve_toggle_size(False)
        visual = bar.get_screen().get_rgba_visual()
        if visual:
            menu.get_toplevel().set_visual(visual)
        item.set_submenu(menu)
        return menu

    def option(menu, label, callback):
        item = Gtk.MenuItem()
        line = Gtk.Box(spacing=12)
        image = {
            "New Document": "document-new-symbolic", "New Terminal": "utilities-terminal-symbolic",
            "New Browser Window": "window-new-symbolic", "Open Workspace": "folder-open-symbolic",
            "All Applications": "view-grid-symbolic", "Files": "folder-symbolic",
            "Editor": "document-edit-symbolic", "Chromium": "web-browser-symbolic",
            "Terminal": "utilities-terminal-symbolic", "Settings…": "preferences-system-symbolic",
            "Toggle Desktop": "user-desktop-symbolic", "Desktop…": "video-display-symbolic",
            "Appearance…": "applications-graphics-symbolic", "Python Console": "utilities-terminal-symbolic",
            "Keyboard…": "input-keyboard-symbolic", "Mouse…": "input-mouse-symbolic",
        }.get(label)
        if image:
            line.add(Gtk.Image.new_from_icon_name(image, Gtk.IconSize.MENU))
        line.add(Gtk.Label(label=label))
        item.add(line)
        item.connect("activate", lambda _: callback())
        menu.append(item)

    def run(command):
        return lambda: launch(*shlex.split(command))

    apps = favorites(online)
    main = submenu("Boots", True)
    option(main, "All Applications", run("python3 -I /opt/desktop.py apps"))
    main.append(Gtk.SeparatorMenuItem())
    for name, _, command in apps:
        option(main, name, run(command))
    main.append(Gtk.SeparatorMenuItem())
    option(main, "Settings…", run(SETTINGS_COMMAND))
    file = submenu("File")
    option(file, "New Document", run("mousepad"))
    option(file, "New Terminal", run(apps[3][2]))
    option(file, "New Browser Window", run(apps[0][2]))
    file.append(Gtk.SeparatorMenuItem())
    option(file, "Open Workspace", run(apps[1][2]))
    view = submenu("View")
    option(view, "Toggle Desktop", lambda: screen.toggle_showing_desktop(not screen.get_showing_desktop()))
    view.append(Gtk.SeparatorMenuItem())
    option(view, "Appearance…", run("xfce4-appearance-settings"))
    option(view, "Desktop…", run("xfdesktop-settings"))
    windows = submenu("Window")

    def refresh(menu):
        for child in menu.get_children():
            child.destroy()
        for win in reversed(screen.get_windows_stacked()):
            if win.is_skip_tasklist():
                continue
            label = win.get_name() or "Window"
            if len(label) > 48:
                label = label[:47] + "…"
            prefix = "✓  " if win.is_active() else "–  " if win.is_minimized() else ""
            option(menu, prefix + label, lambda w=win: w.activate(Gtk.get_current_event_time()))
        if not menu.get_children():
            empty = Gtk.MenuItem(label="No open windows", sensitive=False)
            menu.append(empty)
        menu.show_all()

    windows.connect("show", refresh)
    tools = submenu("Tools")
    option(tools, "Python Console", run("xfce4-terminal --working-directory=/work --command=python3"))
    option(tools, "Keyboard…", run("xfce4-keyboard-settings"))
    option(tools, "Mouse…", run("xfce4-mouse-settings"))

    clock = calendar_button(bar)

    def tick():
        label = time.strftime("%a %d %b   %H:%M")
        if label != clock.get_label():
            clock.set_label(label)
        return True

    tick()
    GLib.timeout_add_seconds(1, tick)
    row.pack_end(clock, False, False, 10)
    for name, label, command in [
        ("controls", "Settings", SETTINGS_COMMAND),
        ("search", "Search applications", "python3 -I /opt/desktop.py apps"),
    ]:
        button = Gtk.Button(image=picture(name, 17), tooltip_text=label)
        button.connect("clicked", lambda _, action=run(command): action())
        row.pack_end(button, False, False, 0)
    network = picture("online" if online else "offline", 18)
    network.set_tooltip_text("Public HTTPS enabled" if online else "Offline")
    row.pack_end(network, False, False, 9)
    bar.show_all()
    # Let Xfwm reserve the menu bar area even for maximized applications.
    d = display.Display()
    win = d.create_resource_object("window", bar.get_window().get_xid())
    win.change_property(d.intern_atom("_NET_WM_STRUT_PARTIAL"), Xatom.CARDINAL, 32,
                        [0, 0, bar.get_allocated_height(), 0, 0, 0, 0, 0, 0, WIDTH - 1, 0, 0])
    d.sync()
    watch_panel_tooltips(d)
    Gtk.main()
    d.close()


def shell():
    # Use Xfce components directly. No display manager, login prompt or screensaver.
    os.environ.update(XDG_CURRENT_DESKTOP="XFCE", GTK_THEME="Greybird-dark")
    config = Path("/tmp/.config/xfce4")
    folder = config / "xfconf/xfce-perchannel-xml"
    folder.mkdir(parents=True, exist_ok=True)
    gtk = config.parent / "gtk-3.0"
    gtk.mkdir(exist_ok=True)
    (gtk/"gtk.css").write_text(Path("/opt/boots/gtk.css").read_text())
    (folder/"xsettings.xml").write_text("""<channel name="xsettings" version="1.0">
      <property name="Net" type="empty">
        <property name="ThemeName" type="string" value="Greybird-dark"/>
        <property name="IconThemeName" type="string" value="Boots"/>
      </property>
      <property name="Gtk" type="empty"><property name="FontName" type="string" value="Instrument Sans 10"/>
        <property name="DecorationLayout" type="string" value="menu:minimize,maximize,close"/></property>
    </channel>""")
    (folder/"xfwm4.xml").write_text("""<channel name="xfwm4" version="1.0">
      <property name="general" type="empty">
        <property name="theme" type="string" value="Boots"/>
        <property name="button_layout" type="string" value="O|HMC"/>
        <property name="placement_ratio" type="int" value="100"/>
        <property name="title_font" type="string" value="Instrument Sans SemiBold 11"/>
        <property name="show_dock_shadow" type="bool" value="false"/>
        <property name="workspace_count" type="int" value="1"/>
      </property>
    </channel>""")
    gtk4 = config.parent / "gtk-4.0"
    gtk4.mkdir(exist_ok=True)
    (gtk4/"gtk.css").write_text(Path("/opt/boots/files.css").read_text())
    (gtk/"bookmarks").write_text("file:///work Workspace\nfile:///usr/share/applications Applications\n")
    # Only /work survives shutdown. Keep desktop scratch files outside the snapshot.
    Path("/tmp/Desktop").mkdir(exist_ok=True)
    (config.parent/"user-dirs.dirs").write_text('XDG_DESKTOP_DIR="$HOME/Desktop"\nXDG_DOWNLOAD_DIR="/work"\n')
    (folder/"thunar.xml").write_text("""<channel name="thunar" version="1.0">
      <property name="last-window-width" type="int" value="776"/>
      <property name="last-window-height" type="int" value="444"/>
      <property name="last-menubar-visible" type="bool" value="false"/>
      <property name="last-separator-position" type="int" value="186"/>
    </channel>""")
    terminal = config / "terminal"
    terminal.mkdir(exist_ok=True)
    (terminal/"terminalrc").write_text("""[Configuration]
ColorForeground=#f0f0f0
ColorBackground=#181818
ColorCursor=#c2c2c2
ColorPalette=#3b3b3b;#b0b0b0;#c9c9c9;#d7d7d7;#b7b7b7;#c7c7c7;#cdcdcd;#d9d9d9;#888888;#bebebe;#dedede;#e0e0e0;#c9c9c9;#d9d9d9;#e0e0e0;#ffffff
FontName=JetBrains Mono 11
MiscMenubarDefault=FALSE
ScrollingBar=TERMINAL_SCROLLBAR_NONE
MiscDefaultGeometry=76x20
""")
    Path("/tmp/.bashrc").write_text(r"""PS1='\[\e[38;2;225;225;225m\]✦  \w\[\e[38;2;185;185;185m\]  ❯ \[\e[0m\]'
""")
    online = Path("/tmp/.boots-web").is_file()
    if online:
        os.environ.update(HTTPS_PROXY="http://127.0.0.1:18080", https_proxy="http://127.0.0.1:18080")
    apps = favorites(online) + [("Applications", "apps", "python3 -I /opt/desktop.py apps")]
    plugins = ""
    for i, (name, icon, command) in enumerate(apps, 4):
        path = config / "panel" / f"launcher-{i}"
        path.mkdir(parents=True, exist_ok=True)
        (path/"app.desktop").write_text(f"[Desktop Entry]\nType=Application\nName={name}\nIcon=/opt/boots/{icon}.svg\nExec={command}\n")
        plugins += f"""<property name="plugin-{i}" type="string" value="launcher">
          <property name="items" type="array"><value type="string" value="app.desktop"/></property>
        </property>"""
    items = "".join(f'<value type="int" value="{i}"/>' for i in (8, 4, 5, 6, 7))
    (folder/"xfce4-panel.xml").write_text(f"""<channel name="xfce4-panel" version="1.0">
      <property name="configver" type="int" value="2"/>
      <property name="panels" type="array">
        <value type="int" value="1"/>
        <property name="dark-mode" type="bool" value="true"/>
        <property name="panel-1" type="empty">
          <property name="background-style" type="uint" value="2"/>
          <property name="background-image" type="string" value="/opt/boots/dock-62-1.svg"/>
          <property name="position" type="string" value="p=10;x=0;y=0"/>
          <property name="length" type="uint" value="1"/>
          <property name="position-locked" type="bool" value="true"/>
          <property name="size" type="uint" value="62"/>
          <property name="icon-size" type="uint" value="54"/>
          <property name="plugin-ids" type="array">{items}</property>
        </property>
      </property>
      <property name="plugins" type="empty">{plugins}</property>
    </channel>""")
    (folder/"xfce4-desktop.xml").write_text("""<channel name="xfce4-desktop" version="1.0">
      <property name="desktop-icons" type="empty"><property name="style" type="int" value="0"/></property>
      <property name="backdrop" type="empty"><property name="screen0" type="empty">
        <property name="monitorscreen" type="empty"><property name="workspace0" type="empty">
          <property name="last-image" type="string" value="/opt/boots.svg"/>
        </property></property>
      </property></property>
    </channel>""")
    subprocess.Popen(["xfsettingsd", "--no-daemon"])
    subprocess.Popen(["xfwm4", "--compositor=on"])
    time.sleep(.25)
    subprocess.Popen(["xfdesktop"])
    subprocess.Popen(["xfce4-panel", "--disable-wm-check"])
    menu_bar(online)


# Unassigned keycodes on our Xvfb keyboard. Remapping multimedia keys
# loses characters to desktop shortcuts (in particular XF86Mail).
UNICODE_SLOTS = (93, 97, 103, 120, 132, 149, 154, 168, 178, 183, 184, 197,
                 202, 217, 219, 222, 230, 248)
unicode_keys = {}


def key(d, event):
    from Xlib import X, XK
    from Xlib.ext.xtest import fake_input
    value = event["key"]
    aliases = {"enter":"Return","space":"space","escape":"Escape","backspace":"BackSpace",
               "tab":"Tab","up":"Up","down":"Down","left":"Left","right":"Right",
               "delete":"Delete","home":"Home","end":"End","pageup":"Page_Up","pagedown":"Page_Down"}
    if len(value)==1:
        symbol = ord(value)
        if symbol > 255:
            symbol |= 0x01000000
    else:
        symbol = XK.string_to_keysym(aliases.get(value, value.upper()))
    if not symbol:
        return
    if len(value)==1 and ord(value)>127:
        # Keep distinct keycodes while the X client drains a batch. Rebinding
        # one slot for every letter makes slow clients see the last symbol.
        code = unicode_keys.get(symbol)
        if code is None:
            if len(unicode_keys) == len(UNICODE_SLOTS):
                d.sync()
                time.sleep(.05)
                unicode_keys.clear()
            code = UNICODE_SLOTS[len(unicode_keys)]
            unicode_keys[symbol] = code
            d.change_keyboard_mapping(code, [(symbol, symbol)])
            d.sync()
        shifted = False
    else:
        code = d.keysym_to_keycode(symbol)
        shifted = bool(code and d.keycode_to_keysym(code,1)==symbol)
    if not code:
        return
    modifiers = []
    for pressed, name in [(event["ctrl"], "Control_L"), (event["alt"], "Alt_L"),
                          (event["shift"] or shifted, "Shift_L")]:
        if pressed:
            modifiers.append(d.keysym_to_keycode(XK.string_to_keysym(name)))
    for k in [*modifiers,code]:
        fake_input(d, X.KeyPress, k)
    for k in [code,*reversed(modifiers)]:
        fake_input(d, X.KeyRelease, k)


def capture(d, events):
    from PIL import Image, ImageDraw
    from Xlib import X
    from Xlib.ext.xtest import fake_input
    dragging = False
    for event in events:
        if event["type"]=="key":
            key(d,event)
        elif event["type"]=="reset":
            for button in range(1,4):
                fake_input(d, X.ButtonRelease, button)
        else:
            # Let applications process motion before the drop in a batched drag.
            fake_input(d, X.MotionNotify, x=event["x"], y=event["y"],
                       time=12 if dragging else 0)
            button = event["button"]
            if button:
                fake_input(d, X.ButtonPress if event["down"] else X.ButtonRelease, button)
                if button == 1:
                    dragging = event["down"]
                if button in (4,5):
                    fake_input(d, X.ButtonRelease, button)
    d.sync()
    if events:
        time.sleep(.012)
    root = d.screen().root
    raw = root.get_image(0,0,WIDTH,HEIGHT,X.ZPixmap,0xffffffff)
    img = Image.frombytes("RGB", (WIDTH, HEIGHT), raw.data, "raw", "BGRX")
    cursor = root.query_pointer()
    points = [(cursor.root_x+x,cursor.root_y+y) for x,y in
              [(0,0),(0,18),(5,13),(9,21),(12,19),(8,12),(15,12)]]
    ImageDraw.Draw(img).polygon(points, fill="white", outline="black")
    for quality in (85,67,48,30,15,7,2):
        out = io.BytesIO()
        img.save(out, "JPEG", quality=quality)
        if out.tell() <= 46080:
            return out.getvalue()
    raise ValueError("Frame too large")


if __name__=="__main__":
    if sys.argv[1]=="shell":
        shell()
    elif sys.argv[1]=="settings":
        settings()
    elif sys.argv[1]=="apps":
        applications()
    else:
        from Xlib import display
        start()
        d = display.Display()
        if sys.argv[1]=="stream":
            for line in sys.stdin.buffer:
                frame = capture(d, json.loads(line))
                sys.stdout.buffer.write(len(frame).to_bytes(4,"big")+frame)
                sys.stdout.buffer.flush()
        else:
            sys.stdout.buffer.write(capture(d, json.load(sys.stdin)))
