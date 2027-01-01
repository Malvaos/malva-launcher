#!/usr/bin/env python3
"""Writes preview/sample.slint (sample data) and preview/preview.slint (the scenes) that
tools/render_all.py photographs. Both files are generated: change this script, not them.

The rows are laid out the way src/main.rs lays them out (Builder: the list starts 6 px down, a section
header is 30 px tall, a result 56 px), so a picture shows what the real window gets.
"""
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
# The toolkit's full-colour app icons (icons/colour/*.svg); a few of the short names used below are the toolkit's aliases.
KIT_ICONS = "../vendor/Malva-ui-toolkit/icons/colour/"
KIT_ALIAS = {"browser": "applications-internet", "editor": "text-editor", "store": "app-store", "weather-partly": "weather"}
ROW_TOP, HEADER_H, ROW_H = 6, 30, 56


def q(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def image(name):
    return f'@image-url("{KIT_ICONS}{KIT_ALIAS.get(name, name)}.svg")'


# --- the app grid: the apps are sorted by name, as Rust sorts them. (name, kit picture or None, tint)
APPS = [
    ("Backup", None, 0), ("Browser", "browser", 1), ("Calculator", "calculator", 0), ("Calendar", "calendar", 0),
    ("Disk Utility", None, 3), ("Files", "files", 0), ("Firefox", None, 4), ("GIMP", None, 5),
    ("htop", None, 1), ("Image Viewer", None, 2), ("LibreOffice Writer", None, 0), ("Mail", "mail", 0),
    ("Music", "music", 0), ("Notes", "notes", 0), ("Photos", "photos", 0), ("Settings", "settings", 0),
    ("Store", "store", 0), ("Task Manager", None, 1), ("Terminal", "terminal", 0), ("Text Editor", "editor", 0),
    ("Videos", "video", 0), ("Weather", None, 1),
]


def grid_app(name, pic, tint):
    parts = [f"name: {q(name)}", f"initial: {q(name[0].upper())}", f"tint: {tint}"]
    if pic:
        parts += [f"icon: {image(pic)}", "has-icon: true"]
    else:
        parts += ["has-icon: false"]
    return "{ " + ", ".join(parts) + " }"


class Rows:
    """Collects rows like Builder in src/main.rs."""

    def __init__(self):
        self.y, self.rows = ROW_TOP, []

    def header(self, title):
        self.rows.append(f"{{ kind: 0, title: {q(title)}, y: {self.y}px, h: {HEADER_H}px }}")
        self.y += HEADER_H

    def item(self, kind, title, subtitle, hint, pic=None, initial="", tint=0):
        parts = [f"kind: {kind}", f"title: {q(title)}", f"subtitle: {q(subtitle)}", f"hint: {q(hint)}"]
        if pic:
            parts += [f"icon: {image(pic)}", "has-icon: true"]
        parts += [f"initial: {q(initial)}", f"tint: {tint}", f"y: {self.y}px", f"h: {ROW_H}px"]
        self.rows.append("{ " + ", ".join(parts) + " }")
        self.y += ROW_H

    def slint(self):
        return "[\n        " + ",\n        ".join(self.rows) + ",\n    ]"


def web(rows, query):
    rows.header("Web")
    rows.item(4, f"Search the web for “{query}”", "", "Search")


def app(rows, name, subtitle, pic=None, tint=0):
    rows.item(1, name, subtitle, "Open", pic, name[0].upper(), tint)


def build():
    sets = {}
    r = Rows()
    r.header("Applications")
    app(r, "Files", "File Manager", "files")
    app(r, "FileZilla", "FTP Client", None, 2)
    app(r, "Firefox", "Web Browser", None, 4)
    web(r, "fi")
    sets["fi"] = r
    r = Rows()
    r.header("Calculator")
    r.item(2, "80", "24*3+8 =", "Copy")
    web(r, "24*3+8")
    sets["calc"] = r
    r = Rows()
    r.item(3, "Run “htop”", "Run in a shell", "Run")
    sets["command"] = r
    r = Rows()
    r.header("Applications")
    for name, sub, pic, tint in [
        ("Calendar", "Calendar", "calendar", 0), ("Files", "File Manager", "files", 0), ("Mail", "Email Client", "mail", 0),
        ("Settings", "System Settings", "settings", 0), ("Store", "Software", "store", 0), ("Terminal", "Terminal Emulator", "terminal", 0),
        ("Text Editor", "Edit text files", "editor", 0), ("Weather", "Forecasts", "weather-partly", 0),
    ]:
        app(r, name, sub, pic, tint)
    web(r, "e")
    sets["many"] = r
    r = Rows()
    r.header("Applications")
    app(r, "Weather", "Forecasts", None, 1)
    web(r, "oslo weather")
    sets["weather"] = r
    r = Rows()
    r.header("Applications")
    app(r, "LibreOffice Writer", "Create and edit text documents, letters, reports and web pages with the word processor", None, 0)
    app(r, "LibreOffice Calc", "Spreadsheets", None, 2)
    web(r, "libreoffice writer how to make a table of contents in a long document")
    sets["long"] = r
    r = Rows()
    web(r, "zzzz")
    sets["none"] = r
    return sets


# (scene, query, rows set or None for the grid, selected, summary)
SCENES = [
    ("Grid", "", None, 0, "22 apps"),
    ("GridSecondRow", "", None, 8, "22 apps"),
    ("GridLastRow", "", None, 21, "22 apps"),
    ("SearchApps", "fi", "fi", 1, "4 results"),
    ("SearchCalculator", "24*3+8", "calc", 1, "2 results"),
    ("SearchCommand", "> htop", "command", 0, "1 result"),
    ("SearchMany", "e", "many", 3, "9 results"),
    ("SearchWeb", "oslo weather", "weather", 3, "2 results"),
    ("SearchLong", "libreoffice writer how to make a table of contents in a long document", "long", 1, "3 results"),
    ("SearchNone", "zzzz", "none", 0, "1 result"),
]


def main():
    sets = build()
    out = ["// GENERATED by tools/gen_preview.py. Do not edit by hand.",
           'import { Row, GridApp } from "../ui/types.slint";', "",
           "export global Sample {",
           "    out property <[GridApp]> apps: [",
           "        " + ",\n        ".join(grid_app(*a) for a in APPS) + ",", "    ];"]
    for name, rows in sets.items():
        out.append(f"    out property <[Row]> {name}: {rows.slint()};")
    out.append("}")
    (ROOT / "preview" / "sample.slint").write_text("\n".join(out) + "\n")

    pre = ["// GENERATED by tools/gen_preview.py. Do not edit by hand.",
           "// Every scene of the launcher, dark and light: what tools/render_all.py photographs.",
           'import { Theme } from "../ui/theme.slint";',
           'import { LauncherPanel } from "../ui/components/launcher-panel.slint";',
           'import { Sample } from "sample.slint";', ""]
    names = []
    for scene, query, rows, selected, summary in SCENES:
        for mode in ("dark", "light"):
            comp = scene + mode.capitalize()
            names.append(comp)
            data = f"grid: Sample.apps;" if rows is None else f"rows: Sample.{rows};"
            pre.append(f"""export component {comp} inherits Window {{
    width: 1000px;
    height: 680px;
    background: #17304F;
    default-font-family: Theme.font;
    init => {{
        Theme.dark = {"true" if mode == "dark" else "false"};
    }}
    Image {{
        width: 1000px;
        height: 680px;
        source: @image-url("assets/wallpaper.svg");
    }}
    LauncherPanel {{
        x: 150px;
        y: 60px;
        opened: true;
        {data}
        query: {q(query)};
        selected: {selected};
        summary: {q(summary)};
    }}
}}
""")
    (ROOT / "preview" / "preview.slint").write_text("\n".join(pre))
    (ROOT / "preview" / "scenes.txt").write_text("\n".join(names) + "\n")
    print(f"{len(SCENES)} scenes, {len(names)} pictures")


if __name__ == "__main__":
    main()
