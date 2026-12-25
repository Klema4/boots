"""Generate the static Boots Xfce assets once, when the guest image is built."""
from pathlib import Path
import subprocess

ASSETS = Path("/opt/boots")
ASSETS.mkdir(exist_ok=True)


def icon(name, drawing, tile=False):
    surface = ""
    if tile:
        surface = """<defs>
          <linearGradient id="tile" x2="0" y2="1">
            <stop stop-color="#282828"/><stop offset="1" stop-color="#101010"/>
          </linearGradient>
          <linearGradient id="edge" x2=".18" y2="1">
            <stop stop-color="#464646"/><stop offset="1" stop-color="#1b1b1b"/>
          </linearGradient>
          <linearGradient id="silver" gradientUnits="userSpaceOnUse" x1="32" x2="32" y1="11" y2="53">
            <stop stop-color="#ffffff"/><stop offset=".48" stop-color="#d8d8d8"/>
            <stop offset="1" stop-color="#929292"/>
          </linearGradient>
        </defs>
        <rect x="2" y="2" width="60" height="60" rx="17" fill="url(#tile)" stroke="url(#edge)" stroke-width="1"/>"""
    (ASSETS / f"{name}.svg").write_text(f"""<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"
        viewBox="0 0 64 64" stroke-linecap="round" stroke-linejoin="round">{surface}{drawing}</svg>""")


icon("search", """<circle cx="26" cy="26" r="19" fill="none" stroke="#fbfbfb" stroke-width="6"/>
    <path d="M40 40L56 56" stroke="#fbfbfb" stroke-width="7"/>""")
icon("controls", """<g fill="#fbfbfb" fill-rule="evenodd">
    <path d="M16 6H48A12 12 0 0 1 48 30H16A12 12 0 0 1 16 6M23 18A7 7 0 1 0 9 18A7 7 0 1 0 23 18"/>
    <path d="M16 35H48A12 12 0 0 1 48 59H16A12 12 0 0 1 16 35M55 47A7 7 0 1 0 41 47A7 7 0 1 0 55 47"/>
    </g>""")
icon("boots", """
    <path transform="rotate(-13 32 32)" fill="#d3d3d3" d="M32 2C39 2 41 12 48 14S61 15 62 22S51 33 53 41S59 54 52 58S39 53 32 53S19 62 12 58S9 49 11 41S1 29 2 22S9 16 16 14S25 2 32 2"/>
    <path d="M20 31q4 5 8 0m7 0q4 5 8 0" fill="none" stroke="#222222" stroke-width="3.4"/>""")
# All icons share a 64 px canvas, 60 px tile and a silver 34 px glyph.
glyphs = {
    "wallpaper": """<rect x="11" y="15" width="42" height="34" rx="6" stroke="url(#silver)" stroke-width="4" fill="none"/>
        <circle cx="40" cy="25" r="4"/><path d="M12 44L25 27L36 40L42 34L52 45V47H12Z"/>""",
    "panel": """<rect x="10" y="20" width="44" height="24" rx="7" stroke="url(#silver)" stroke-width="4" fill="none"/>
        <path d="M20 29V35M32 29V35M44 29V35" stroke="url(#silver)" stroke-width="6"/>""",
    "windows": """<path d="M22 22V15H52V40H44M12 24H42V49H12ZM12 32H42"
        stroke="url(#silver)" stroke-width="4" fill="none"/>""",
    "spaces": """<rect x="11" y="15" width="19" height="34" rx="4"/>
        <rect x="35" y="15" width="18" height="15" rx="3"/><rect x="35" y="34" width="18" height="15" rx="3"/>""",
    "color": """<circle cx="32" cy="23" r="13" opacity=".7"/><circle cx="23" cy="38" r="13" opacity=".85"/>
        <circle cx="41" cy="38" r="13" opacity=".55"/>""",
    "access": """<circle cx="32" cy="15" r="5"/><path d="M14 23L32 26L50 23M32 27V36L22 51M32 36L42 51"
        stroke="url(#silver)" stroke-width="5" fill="none"/>""",
    "startup": """<path d="M32 11V29M21 17A19 19 0 1 0 43 17" stroke="url(#silver)" stroke-width="5" fill="none"/>""",
    "tweaks": """<path d="M13 18H51M13 32H51M13 46H51" stroke="url(#silver)" stroke-width="4"/>
        <circle cx="25" cy="18" r="6"/><circle cx="41" cy="32" r="6"/><circle cx="22" cy="46" r="6"/>""",
    "apps": "".join(f'<rect x="{x}" y="{y}" width="10" height="10" rx="2.6" opacity="{1 - abs(x-y)*.011}"/>'
                   for y in (13, 27, 41) for x in (13, 27, 41)),
    "browser": """<circle cx="32" cy="32" r="8.5"/>
        <path d="M14.7 20A21 21 0 0 1 49.7 20.7H32A11.3 11.3 0 0 0 21.1 29Z"/>
        <path d="M51 23A21 21 0 0 1 34 52.9L42 37.4A11.3 11.3 0 0 0 39 23Z"/>
        <path d="M31 53A21 21 0 0 1 13.3 22.4L22 37A11.3 11.3 0 0 0 36 42.6Z"/>""",
    "files": """<path d="M11 26V21Q11 16 16 16H27L32 21H48Q53 21 53 26Z" opacity=".8"/>
        <path d="M11 28H53V43Q53 49 47 49H17Q11 49 11 43Z"/>""",
    "editor": """<path d="M32 15H20Q14 15 14 21V44Q14 50 20 50H43Q49 50 49 44V33"
        fill="none" stroke="url(#silver)" stroke-width="5"/>
        <path d="M23 41L25 32L43 14L50 21L32 39Z M45 12L47 10Q49 8 51 10L54 13Q56 15 54 17L52 19Z"/>""",
    "terminal": """<path d="M16 19L29 32L16 45M32 45H49" fill="none" stroke="url(#silver)" stroke-width="6"/>""",
    "settings": """<path fill-rule="evenodd" d="M27 11H37L38 16L41 18L47 16L52 25L48 29V35L52 39L47 48L41 46L38 48L37 53H27L26 48L23 46L17 48L12 39L16 35V29L12 25L17 16L23 18L26 16Z M41 32A9 9 0 1 1 23 32A9 9 0 1 1 41 32"/>""",
    "keyboard": """<rect x="10" y="17" width="44" height="30" rx="5" stroke="url(#silver)" fill="none" stroke-width="4"/>
        <path d="M23 40H41" stroke="url(#silver)" stroke-width="3"/>""" +
        "".join(f'<rect x="{x}" y="{y}" width="4" height="4" rx="1"/>' for x in range(16,47,7) for y in (23,30)),
    "mouse": """<path d="M31 10V25H18Q18 12 31 10M34 10V25H46Q46 12 34 10M18 28H46V39A14 14 0 0 1 18 39Z"/>""",
    "desktop": """<path fill-rule="evenodd" d="M15 14H49Q54 14 54 19V38Q54 43 49 43H15Q10 43 10 38V19Q10 14 15 14M14 18H50V38H14Z M27 42H37L38 49H44V52H20V49H26Z"/>""",
    "appearance": """<path fill-rule="evenodd" d="M32 11A21 21 0 1 0 32 53Q40 53 37 45Q33 37 43 37Q55 37 52 26Q48 11 32 11M21 33A3.5 3.5 0 1 1 14 33A3.5 3.5 0 1 1 21 33M27 22A3.5 3.5 0 1 1 20 22A3.5 3.5 0 1 1 27 22M38 19A3.5 3.5 0 1 1 31 19A3.5 3.5 0 1 1 38 19M47 27A3.5 3.5 0 1 1 40 27A3.5 3.5 0 1 1 47 27"/>""",
    "python": """<path fill-rule="evenodd" d="M20 25V17Q20 11 31 11Q42 11 42 17V25Q42 31 36 31H25Q17 31 17 42Q10 42 10 31Q10 23 15 23H31V21H20Z M28 16A2 2 0 1 1 24 16A2 2 0 1 1 28 16"/>
        <path d="M44 39V47Q44 53 33 53Q22 53 22 47V39Q22 33 28 33H39Q47 33 47 22Q54 22 54 33Q54 41 49 41H33V43H44Z M36 48A2 2 0 1 0 40 48A2 2 0 1 0 36 48" fill-rule="evenodd" opacity=".8"/>""",
}
for name, shape in glyphs.items():
    icon(name, f'<g transform="translate(6.4 6.4) scale(.8)" fill="url(#silver)">{shape}</g>', tile=True)

(ASSETS / "gtk.css").write_text("""
.xfce4-panel { color: #f7f7f7; border: none; box-shadow: none; }
.xfce4-panel button { background: none; border: none; box-shadow: none; color: #efefef;
    margin: 3px 1px; padding: 2px 6px; border-radius: 8px; }
.xfce4-panel button:hover, .xfce4-panel button:checked { background: #363636; }
window#boots-bar.background { background: linear-gradient(to right, #1c1c1c, #2a2a2a, #1c1c1c);
    box-shadow: inset 0 -1px #343434; }
#boots-bar menubar { background: transparent; padding: 0; }
#boots-bar button, #boots-bar menubar > menuitem { border: none; background: none; color: #f6f6f6;
    margin: 4px 0; border-radius: 7px; padding: 0 10px; font: 500 10.5pt "Instrument Sans"; }
#boots-bar #brand label { font: bold 11.5pt "Instrument Sans"; }
#boots-bar button:hover, #boots-bar button:checked, #boots-bar menubar > menuitem:hover { background: #434343; }
#boots-bar #clock { min-width: 124px; padding: 0 8px; font: 600 10pt "Instrument Sans"; }
window#calendar-window.background { background: transparent; }
#calendar-card { background: #222; border: 1px solid #454545; border-radius: 18px; padding: 14px; }
#calendar-card #month-title { min-width: 144px; font: bold 12pt "Instrument Sans"; color: #fff; }
#calendar-card #weekday { color: #ababab; font: 600 9pt "Instrument Sans"; padding: 3px 0; }
#calendar-card button { background: none; border: none; color: #eee; padding: 0;
    min-width: 34px; min-height: 32px; border-radius: 16px; font: 500 10.5pt "Instrument Sans"; }
#calendar-card #jump-today { background: #383838; padding: 0 11px; font-size: 10pt; }
#calendar-card #adjacent { color: #929292; }
#calendar-card button:hover, #calendar-card #jump-today:hover { background: #484848; }
#calendar-card #picked { background: #f4f4f4; color: #171717; font-weight: bold; }
#calendar-card #today { box-shadow: inset 0 0 0 1px #aaa; }
#preferences #pref-side { background: #252525; min-width: 184px; padding: 20px 13px; }
#pref-side entry { background: #343434; color: #fff; border: none; border-radius: 10px; padding: 6px 10px; }
#pref-side entry:focus { box-shadow: inset 0 0 0 1px #686868; }
#pref-side entry image { margin-right: 7px; }
#preferences list { background: transparent; }
#pref-nav row { padding: 10px 12px; margin: 2px 0; border-radius: 10px; color: #ddd;
    font: 500 11pt "Instrument Sans"; }
#pref-nav row:focus, #pref-rows row:focus { outline: none; }
#pref-nav row:focus { box-shadow: inset 0 0 0 1px #626262; }
#pref-nav row:hover { background: #333; }
#pref-nav row:selected { background: #484848; color: white; font-weight: 600; }
#pref-note { padding: 0 10px; color: #bcbcbc; font: 500 9.5pt "Instrument Sans"; }
#pref-content, #pref-content scrolledwindow, #pref-content viewport { background: #191919; }
#pref-dock button { background: #333; border: none; border-radius: 16px; padding: 4px 12px; }
#pref-dock button:hover { background: #494949; }
#dock-preview { background: #232323 url("file:///opt/boots.svg") center 86% / cover; border-radius: 14px; }
#dock-tiles { background: #343434; padding: 5px 7px; border-radius: 18px; box-shadow: 0 3px 10px #151515; }
#dock-options > box { padding: 10px 16px; min-height: 38px; background: #292929; }
#dock-options > box:first-child { border-radius: 14px 14px 0 0; }
#dock-options > box:last-child { border-radius: 0 0 14px 14px; }
#dock-segments { background: #191919; border-radius: 18px; padding: 3px; }
#pref-dock #dock-segments button { background: #191919; border-radius: 16px; color: #c9c9c9;
    border: none; padding: 4px 10px; min-width: 56px; font: 500 10.5pt "Instrument Sans"; }
#pref-dock #dock-segments button:hover { background: #343434; }
#pref-dock #dock-segments button:checked { background: #e6e6e6; color: #1a1a1a; }
#dock-options switch {
    min-width: 40px; min-height: 20px; padding: 3px; margin: 0;
    background: #565656; border: none; border-radius: 16px; box-shadow: none; color: transparent;
}
#dock-options switch:hover { background: #686868; }
#dock-options switch:checked { background: #f2f2f2; }
#dock-options switch slider {
    min-width: 20px; min-height: 20px; margin: 0; padding: 0;
    background: #fafafa; border: none; border-radius: 50%; box-shadow: 0 1px 2px #303030;
}
#dock-options switch:checked slider { background: #222; box-shadow: none; }
#pref-content { padding: 22px 26px 20px; }
#pref-heading { color: #fafafa; font: bold 18pt "Instrument Sans"; }
#pref-rows row { background: #292929; color: #ddd; padding: 13px 17px; margin-bottom: 1px; }
#pref-rows row:first-child { border-radius: 15px 15px 0 0; }
#pref-rows row:last-child { border-radius: 0 0 15px 15px; }
#pref-rows row:only-child { border-radius: 15px; }
#pref-rows row:hover, #pref-rows row:focus { background: #383838; }
#pref-rows row:active { background: #454545; }
#pref-label { color: #fff; font: 600 11.5pt "Instrument Sans"; }
#pref-detail, #pref-empty { color: #bcbcbc; font: 500 10pt "Instrument Sans"; }
#launcher-8 button, #launcher-4 button, #launcher-5 button, #launcher-6 button, #launcher-7 button {
    margin: 1px 2px 7px; padding: 0; border-radius: 14px; }
window.background:not(.xfce4-panel), dialog, .background:not(.xfce4-panel) {
    background-color: #1e1e1e; color: #f3f3f3; }
menu, popover { background: #262626; color: #f5f5f5; padding: 6px; border: 1px solid #3b3b3b; }
window.popup, window.popup.background { background: transparent; box-shadow: none; }
menu#boots-menu { margin: 5px; border-radius: 15px; background: #262626; padding: 5px;
    border: 1px solid #484848; }
#boots-menu menuitem { padding: 8px 11px; min-width: 188px; border-radius: 9px; }
#boots-menu menuitem label { font: 500 10.5pt "Instrument Sans"; }
#boots-menu menuitem image { color: #d5d5d5; }
#boots-menu menuitem:hover { background: #505050; }
#boots-menu separator { margin: 5px 9px; min-height: 1px; background: #424242; }
menuitem, menubar > menuitem { padding: 6px 10px; border-radius: 7px; }
menuitem:hover, menuitem:focus, menubar > menuitem:hover { background: #3c3c3c; color: #ffffff; }
headerbar, menubar, toolbar { background: #272727; border: none; padding: 5px 9px; box-shadow: none; }
toolbar button { padding: 5px; margin: 2px; }
button, entry { border-radius: 8px; box-shadow: none; text-shadow: none; }
button:enabled { color: #e7e7e7; }
button.suggested-action { background: #cccccc; color: #1e1e1e; }
toolbar button:hover { background: #3d3d3d; }
entry { background: #191919; color: #f3f3f3; padding: 5px 9px; border: 1px solid #3a3a3a; }
entry:focus { border-color: #b8b8b8; }
.view, scrolledwindow, notebook > stack, iconview { background: #1a1a1a; color: #f3f3f3; }
.thunar .sidebar, .thunar .sidebar .view, .sidebar, .sidebar .view {
    background: #232323; color: #d7d7d7; border: 0; }
treeview.view { -GtkTreeView-vertical-separator: 10; -GtkTreeView-horizontal-separator: 8; }
.view:selected, .sidebar .view:selected, row:selected, selection { background: #4f4f4f; color: #fff; }
statusbar, statusbar frame { background: #1d1d1d; color: #acacac; padding: 2px 6px; border: none; }
paned > separator { background: #2d2d2d; min-width: 1px; }
scrollbar, scrollbar trough { background: #1a1a1a; border: none; }
scrollbar slider { background: #4a4a4a; border: none; border-radius: 8px; min-width: 6px; }
scrollbar slider:hover { background: #6a6a6a; }
window#apps-window.background { background: transparent; }
#apps-body { background: #252525; padding: 20px; border-radius: 24px; border: 1px solid #474747; }
#apps-body entry { border-radius: 19px; background: #161616; font: 500 12pt "Instrument Sans";
    padding: 8px 14px; border: 1px solid #404040; }
#apps-body entry image { margin-right: 8px; }
#apps-body button { background: none; border: none; border-radius: 15px; padding: 7px 4px; }
#apps-body button label { font: 500 10pt "Instrument Sans"; }
#apps-body button:hover, #apps-body button:focus { background: #3f3f3f; }
scale highlight, progressbar progress { background: #bcbcbc; border: none; }
scale slider { background: #f2f2f2; border: none; }
switch:checked { background: #888; }
notebook > header { background: #242424; border: none; padding: 3px; }
notebook > header tab { background: #242424; color: #c4c4c4; border: none; border-radius: 7px; padding: 5px 9px; }
notebook > header tab:checked { background: #414141; color: #fff; box-shadow: none; }
vte-terminal { padding: 14px 16px; }
textview { padding: 10px; }
/* Collapse the launcher image and the GTK tooltip box's 6px spacing. */
tooltip, tooltip.background { background: #303030; color: #fbfbfb; border: 1px solid #505050; border-radius: 99px; padding: 3px; }
tooltip label { font: 500 9.5pt "Instrument Sans"; }
tooltip image:not(:only-child) { opacity: 0; margin: -16px; }
/* Compensate for the image slot left by Xfce in text-only pills. */
tooltip image + label { margin-left: -6px; padding: 1px 6px 1px 4px; }
""")

# Xfce tiles the background at native size. Unlocking adds two 13px handles.
for size in (48, 62, 72):
    for locked in (0, 1):
        width = 5 * size + (0 if locked else 26)
        (ASSETS / f"dock-{size}-{locked}.svg").write_text(f"""<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{size}">
          <rect x=".5" y=".5" width="{width - 1}" height="{size - 6}" rx="{size * .29}" stroke="#515151" fill="#313131"/>
        </svg>""")

for name in ("online", "offline"):
    strike = '<path d="M8 8L56 56" stroke-width="9" stroke="#1c1c1c"/><path d="M8 8L56 56"/>' if name == "offline" else ""
    icon(name, f"""<g fill="none" stroke="#fbfbfb" stroke-width="6">
        <path d="M4 21Q32 -1 60 21M13 32Q32 16 51 32M23 43Q32 35 41 43"/>
        <circle cx="32" cy="53" r="2" fill="#fbfbfb"/>{strike}</g>""")

# Native Xfwm decorations. Transparent corner pixels also set the window's
# input shape. Each control retains its full 28 px click target.
FRAME = Path("/usr/share/themes/Boots/xfwm4")
FRAME.mkdir(parents=True, exist_ok=True)
(FRAME / "themerc").write_text("""active_text_color=#f6f6f6
inactive_text_color=#b2b2b2
button_offset=7
button_spacing=2
full_width_title=true
frame_border_top=3
show_app_icon=true
shadow_delta_height=4
shadow_delta_width=-6
shadow_delta_x=-6
shadow_delta_y=-8
shadow_opacity=60
title_horizontal_offset=0
title_shadow_active=false
title_shadow_inactive=false
title_vertical_offset_active=0
title_vertical_offset_inactive=0
""")


def tile(name, rows, bg, fg="#4b4b4b", glyph="#f5f5f5"):
    colors = ["  c None", ". c " + bg, "o c " + fg, "+ c " + glyph]
    header = f"{len(rows[0])} {len(rows)} {len(colors)} 1"
    data = ",\n".join(f'"{s}"' for s in [header, *colors, *rows])
    (FRAME / f"{name}.xpm").write_text("/* XPM */\nstatic char *tile[] = {\n" + data + "};\n")


for state, surface in [("active", "#272727"), ("inactive", "#232323")]:
    for i in range(1, 6):
        tile(f"title-{i}-{state}", [".."] * 36, surface)
    for side in ("left", "right"):
        def corner(steps):
            rows = [" " * n + "." * (12 - n) for n in steps]
            return [r[::-1] for r in rows] if side == "right" else rows

        tile(f"top-{side}-{state}", corner([9, 6, 5, 4, 3, 2, 2, 1, 1] + [0] * 27), surface)
        tile(f"{side}-{state}", [".."] * 2, surface)
        tile(f"bottom-{side}-{state}", corner([0, 0, 1, 2, 3, 5]), surface)
    tile(f"bottom-{state}", [".."] * 6, surface)

symbols = {
    "hide": lambda x, y: abs(x) <= 5 and y in (0, 1),
    "maximize": lambda x, y: 4 <= max(abs(x), abs(y)) <= 5,
    "maximize-toggled": lambda x, y: max(abs(x+1), abs(y-1)) == 4 or
        (max(abs(x-1), abs(y+1)) == 4 and (x > 3 or y < -3)),
    "close": lambda x, y: abs(abs(x)-abs(y)) <= 1 and max(abs(x),abs(y)) <= 4,
    "menu": lambda x, y: False,
}
for name, symbol in symbols.items():
    for state in ("active", "inactive", "prelight", "pressed"):
        bg = "#232323" if state == "inactive" else "#272727"
        fill = {"active": "#3a3a3a", "inactive": "#303030",
                "prelight": "#525252", "pressed": "#636363"}[state]
        ink = "#979797" if state == "inactive" else "#e7e7e7"
        if name == "close" and state != "inactive":
            fill = {"active": "#bababa", "prelight": "#d3d3d3", "pressed": "#a1a1a1"}[state]
            ink = "#272727"
        rows = ["".join("+" if symbol(x, y) else "o" if x*x+y*y <= 121 and name != "menu"
                        else "." for x in range(-14, 14)) for y in range(-14, 14)]
        tile(f"{name}-{state}", rows, bg, fill, ink)

# GTK uses the same drawings as the dock. Fall back for less common MIME types.
icons = Path("/usr/share/icons/Boots")
scalable = icons / "scalable"
scalable.mkdir(parents=True, exist_ok=True)
(icons / "index.theme").write_text("""[Icon Theme]
Name=Boots
Inherits=elementary-xfce-darkest,Adwaita,hicolor
Directories=scalable

[scalable]
Size=32
MinSize=12
MaxSize=128
Type=Scalable
""")

for app, aliases in {
    "settings": "org.xfce.settings.manager org.xfce.settings.editor",
    "panel": "org.xfce.panel",
    "appearance": "org.xfce.settings.appearance",
    "wallpaper": "org.xfce.xfdesktop",
    "desktop": "org.xfce.settings.display",
    "keyboard": "org.xfce.settings.keyboard",
    "mouse": "org.xfce.settings.mouse",
    "color": "org.xfce.settings.color",
    "access": "org.xfce.settings.accessibility",
    "apps": "org.xfce.settings.default-applications",
    "startup": "org.xfce.session",
    "spaces": "org.xfce.workspaces",
    "windows": "org.xfce.xfwm4",
    "tweaks": "org.xfce.xfwm4-tweaks",
    "files": "org.xfce.thunar thunar system-file-manager file-manager",
    "terminal": "org.xfce.terminal org.xfce.terminal-settings xfce4-terminal utilities-terminal terminal",
    "editor": "org.xfce.mousepad mousepad accessories-text-editor",
    "browser": "chromium web-browser internet-web-browser",
}.items():
    for alias in aliases.split():
        (scalable / f"{alias}.svg").symlink_to(ASSETS / f"{app}.svg")

for names, path in {

    "user-home folder-home go-home": "M3 10L12 3L21 10M5 9V20H10V14H14V20H19V9",
    "drive-harddisk drive-harddisk-system": "M3 15L6 5H18L21 15V19H3ZM3 14H21M7 16.5H8",
    "go-up": "M5 11L12 4L19 11M12 4V20",
    "go-previous go-left": "M11 5L4 12L11 19M4 12H20",
    "go-next go-right": "M13 5L20 12L13 19M20 12H4",
    "open-menu": "M4 6H20M4 12H20M4 18H20",
    "edit-find": "M17 17L21 21M18 10.8A7.2 7.2 0 1 1 3.6 10.8A7.2 7.2 0 1 1 18 10.8",
}.items():
    for name in names.split():
        (scalable / f"{name}.svg").write_text(f"""<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
        <path fill="none" stroke="#dfdfdf" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="{path}"/></svg>""")

for name in ("folder", "folder-open", "inode-directory", "folder-visiting"):
    (scalable / f"{name}.svg").write_text("""<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
      <linearGradient id="front" x2=".15" y2="1">
        <stop stop-color="#b6b6b6"/><stop offset=".12" stop-color="#9b9b9b"/><stop offset="1" stop-color="#656565"/>
      </linearGradient>
      <path fill="#818181" stroke="#acacac" d="M2 16Q2 10 8 10H23Q26 10 30 15H56Q62 15 62 21V48Q62 54 56 54H8Q2 54 2 48Z"/>
      <rect x="6" y="19" width="52" height="30" rx="3" fill="#e7e7e7"/>
      <rect x="3.5" y="21" width="57" height="32" rx="4" fill="#c3c3c3"/>
      <rect x="2" y="22" width="60" height="33" rx="5" fill="url(#front)" stroke="#afafaf" stroke-width=".7"/>
    </svg>""")
for name in ("text-x-generic", "text-plain", "text-x-python", "application-x-python"):
    (scalable / f"{name}.svg").write_text("""<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
      <linearGradient id="paper" x2="0" y2="1"><stop stop-color="#fff"/><stop offset="1" stop-color="#ddd"/></linearGradient>
      <path fill="url(#paper)" d="M11 9Q11 5 15 5H40L53 18V55Q53 59 49 59H15Q11 59 11 55Z"/>
      <path fill="#b8b8b8" d="M40 5V15Q40 18 43 18H53Z"/>
      <path d="M18 15H31" stroke="#616161" stroke-width="2"/>
      <path d="M18 23H45M18 27H44M18 31H37M18 39H45M18 43H43M18 47H35" stroke="#999" stroke-width="1.3"/>
    </svg>""")

for names, path in {
    "boots-devices": "M2 4H18V8M9 16H2V4M4 20H9M7 16V20M13 10H22V21H13ZM17 18H18",
    "boots-system": "M3 6H8M12 6H21M3 12H14M18 12H21M3 18H6M10 18H21M8 4H12V8H8ZM14 10H18V14H14ZM6 16H10V20H6Z",
    "go-previous go-previous-rtl": "M15 4L7 12L15 20",
    "go-next go-next-rtl": "M9 4L17 12L9 20",
    "pan-down": "M5 9L12 16L19 9",
    "open-menu": "M4 6H20M4 12H20M4 18H20",
    "view-list view-list-bullet": "M4 6H5M4 12H5M4 18H5M9 6H21M9 12H21M9 18H21",
    "view-grid": "M3 3H10V10H3ZM14 3H21V10H14ZM3 14H10V21H3ZM14 14H21V21H14Z",
    "system-search edit-find": "M17 17L21 21M18 10.8A7.2 7.2 0 1 1 3.6 10.8A7.2 7.2 0 1 1 18 10.8",
    "list-add": "M4 12H20M12 4V20",
    "drive-harddisk": "M3 15L6 5H18L21 15V19H3ZM3 14H21M7 16.5H8",
    "user-home": "M3 10L12 3L21 10M5 9V20H10V14H14V20H19V9",
    "folder folder-open": "M3 7Q3 4 6 4H10L13 7H19Q21 7 21 9V17Q21 20 18 20H6Q3 20 3 17ZM3 10H21",
    "user-desktop": "M3 4H21V17H3ZM8 21H16M12 17V21",
    "user-trash user-trash-full": "M4 6H20M9 6V3H15V6M6 6L7 21H17L18 6M10 10V17M14 10V17",
    "starred non-starred": "M12 2L15 9L22 10L17 15L18 22L12 18L6 22L7 15L2 10L9 9Z",
    "folder-download": "M3 7H21V20H3ZM9 7V4H15V7M3 12Q12 17 21 12M12 13V16",
}.items():
    for name in names.split():
        (scalable / f"{name}-symbolic.svg").write_text(f"""<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">
          <path style="fill:none !important;stroke:#dedede !important" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" d="{path}"/></svg>""")

schemas = Path("/usr/share/glib-2.0/schemas")
(schemas / "99_boots.gschema.override").write_text("""[org.xfce.mousepad.preferences.view]
font-name='JetBrains Mono 11'
use-default-monospace-font=false
color-scheme='boots'
show-line-numbers=true
highlight-current-line=true
tab-width=4
[org.gnome.nautilus.window-state]
initial-size=(902, 498)
[org.gnome.nautilus.icon-view]
default-zoom-level='small-plus'
[org.gnome.nautilus.preferences]
fts-enabled=false
[org.gnome.desktop.wm.preferences]
button-layout=':minimize,maximize,close'
[org.gtk.Settings.FileChooser]
sort-directories-first=true
[org.gtk.gtk4.Settings.FileChooser]
sort-directories-first=true
sidebar-width=176
[org.freedesktop.Tracker3.Miner.Files]
index-recursive-directories=[]
index-single-directories=[]
index-applications=false
enable-monitors=false
[org.gnome.desktop.interface]
color-scheme='prefer-dark'
""")
(ASSETS / "files.css").write_text("""
* {
    -gtk-icon-palette: warning #eeeeee, success #eeeeee, error #eeeeee;
}
@define-color window_bg_color #191919;
@define-color window_fg_color #f6f6f6;
@define-color view_bg_color #191919;
@define-color view_fg_color #f6f6f6;
@define-color headerbar_bg_color #232323;
@define-color headerbar_fg_color #f6f6f6;
@define-color accent_bg_color #656565;
@define-color accent_color #cbcbcb;
window.background { border-radius: 16px; }
headerbar { padding: 5px 10px; }
headerbar button, headerbar button:disabled, headerbar .linked > button { border-radius: 9px; background: none; box-shadow: none; border: 0; }
headerbar button:hover { background: #3a3a3a; }

headerbar separator { opacity: 0; }
placessidebar { padding-top: 8px; min-width: 162px; }
placessidebar row image, placessidebar row image.sidebar-icon,
placessidebar row.starred image { color: #dbdbdb; opacity: 1; -gtk-icon-size: 17px; }
headerbar image, placessidebar row image { -gtk-icon-size: 18px; }
placessidebar row label { font: 500 10.5pt "Instrument Sans"; }
placessidebar separator { background: none; margin: 7px 0; }
placessidebar row:hover { background: #343434; }
placessidebar row:selected image { color: #ffffff; }
headerbar windowcontrols button image { background: #383838; color: #ededed; }
headerbar windowcontrols button.close image { background: #555555; color: #ffffff; }
headerbar windowcontrols button:hover image { background: #686868; }
columnview header button label { color: #c4c4c4; }

window.background, .view { background: #191919; color: #f6f6f6; }
headerbar, headerbar:backdrop { background: #232323; color: #f6f6f6; box-shadow: none; }
placessidebar, placessidebar list { background: #232323; color: #e6e6e6; }
placessidebar row { border-radius: 8px; margin: 1px 10px; padding: 0; min-height: 32px; }
placessidebar row:selected { background: #454545; color: white; }
""")
Path("/usr/share/gtksourceview-4/styles/boots.xml").write_text("""<style-scheme id="boots" name="Boots" version="1.0" parent-scheme="oblivion">
  <style name="text" foreground="#ededed" background="#181818"/>
  <style name="cursor" foreground="#cfcfcf"/>
  <style name="current-line" background="#252525"/>
  <style name="line-numbers" foreground="#939393" background="#181818"/>
  <style name="selection" foreground="#ffffff" background="#505050"/>
  <style name="def:comment" foreground="#9f9f9f"/>
  <style name="def:keyword" foreground="#c2c2c2"/>
  <style name="def:string" foreground="#cacaca"/>
  <style name="def:constant" foreground="#cbcbcb"/>
  <style name="def:function" foreground="#cbcbcb"/>
</style-scheme>""")
subprocess.run([next(Path("/usr/lib").glob("*/glib-2.0/glib-compile-schemas")), "--strict", schemas], check=True)
