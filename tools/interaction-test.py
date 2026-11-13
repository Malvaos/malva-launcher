#!/usr/bin/env python3
"""Drives preview/harness.slint through the Slint MCP server and checks what the panel tells Rust.

    tools/interaction-test.py [port]

It starts slint-viewer itself (headless, under xvfb), clicks and types, and after each step reads the
log: `count|last callback|selected|query`. Exit status is the number of failed checks.
"""
import json, os, pathlib, signal, subprocess, sys, time, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
PORT = sys.argv[1] if len(sys.argv) > 1 else "9421"
URL = f"http://127.0.0.1:{PORT}/mcp"
_id = [0]


def rpc(method, params=None):
    _id[0] += 1
    req = urllib.request.Request(
        URL,
        data=json.dumps({"jsonrpc": "2.0", "id": _id[0], "method": method, "params": params or {}}).encode(),
        headers={"Content-Type": "application/json", "Accept": "application/json, text/event-stream"})
    return json.load(urllib.request.urlopen(req, timeout=30))


def call(name, **args):
    r = rpc("tools/call", {"name": name, "arguments": args})
    if "error" in r:
        return r
    out = []
    for c in r["result"].get("content", []):
        if c.get("type") == "text":
            try:
                out.append(json.loads(c["text"]))
            except Exception:
                out.append(c["text"])
    return out[0] if len(out) == 1 else out


def start():
    env = dict(os.environ, SLINT_BACKEND="winit-femtovg", SLINT_MCP_PORT=PORT)
    proc = subprocess.Popen(
        ["xvfb-run", "-a", "-s", "-screen 0 1600x1200x24", "slint-viewer", "-L", f"malva={ROOT}/vendor/malva-ui/slint",
         str(ROOT / "preview/harness.slint"), "--component", "Harness"], env=env, stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL, start_new_session=True)
    for _ in range(120):
        try:
            rpc("tools/list")
            return proc
        except Exception:
            time.sleep(0.5)
    os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
    raise SystemExit("viewer did not start")


class S:
    def __init__(self):
        self.win = call("list_windows")["windowHandles"][0]

    def find(self, ident, n=0):
        r = call("find_elements_by_id", windowHandle=self.win, elementsId=ident)
        hs = r.get("elementHandles", [])
        if n >= len(hs):
            raise KeyError(f"{ident}[{n}] (found {len(hs)})")
        return hs[n]

    def count_of(self, ident):
        return len(call("find_elements_by_id", windowHandle=self.win, elementsId=ident).get("elementHandles", []))

    def click(self, ident, n=0):
        return call("click_element", elementHandle=self.find(ident, n), button="Left", action="SingleClick")

    def log(self):
        return call("get_element_properties", elementHandle=self.find("Harness::log"))["accessibleLabel"]

    def key(self, text, **mods):
        mk = {"control": "\u0011", "shift": "\u0010", "alt": "\u0012"}
        held = [mk[k] for k, v in mods.items() if v]
        for m in held:
            call("dispatch_key_event", windowHandle=self.win, text=m, eventType="Press")
        call("dispatch_key_event", windowHandle=self.win, text=text, eventType="PressAndRelease")
        for m in reversed(held):
            call("dispatch_key_event", windowHandle=self.win, text=m, eventType="Release")

    def type(self, s):
        for ch in s:
            self.key(ch)


fails = 0


def expect(s, label, step, want, settle=0.35, same=False):
    """Runs `step()`, then checks the log: `want` is "last|selected|query" (a * ends a prefix).
    With same=True the check is that nothing was reported at all (the count did not change)."""
    global fails
    try:
        before = s.log()
        step()
        time.sleep(settle)
        after = s.log()
        if same:
            ok, got = before.split("|")[0] == after.split("|")[0], after
        else:
            got = "|".join(after.split("|")[1:])
            ok = got.startswith(want[:-1]) if want.endswith("*") else got == want
    except Exception as e:  # noqa: BLE001
        ok, got = False, f"ERROR {e}"
    print(("ok   " if ok else "FAIL ") + f"{label:<44} {want if not same else '(nothing reported)':<26} got {got}")
    if not ok:
        fails += 1


ESC, UP, DOWN, LEFT, RIGHT = "\u001b", "", "", "", ""
RETURN, TAB, BACKTAB, BACKSPACE = "\n", "\t", "\u0019", "\b"


def main():
    proc = start()
    try:
        s = S()
        time.sleep(1.0)
        # --- the empty search shows the grid: 22 cells and no result rows
        n_cells, n_rows = s.count_of("LauncherPanel::cell-touch"), s.count_of("LauncherPanel::row-touch")
        print(f"with the grid showing: {n_cells} cells answer a click and {n_rows} result rows")
        # --- a click on a cell selects it and opens it (cell 21 is below the fold: see further down)
        expect(s, "click cell 5", lambda: s.click("LauncherPanel::cell-touch", 5), "activate:5|5|")
        expect(s, "click cell 0", lambda: s.click("LauncherPanel::cell-touch", 0), "activate:0|0|")
        expect(s, "click cell 17", lambda: s.click("LauncherPanel::cell-touch", 17), "activate:17|17|")
        # --- the keys, with the grid showing: the search field has the keyboard, and the stand-in moves
        # the selection by cells like the Rust code does (6 columns, 22 apps)
        s.click("LauncherPanel::input")
        expect(s, "key Down (grid)", lambda: s.key(DOWN), "navigate:0,1|21|")
        # the selection moved to the last row, which is below the fold: the grid has to scroll to it, or
        # the click on its centre lands on the footer
        expect(s, "grid scrolls to the selected cell, click it", lambda: s.click("LauncherPanel::cell-touch", 21), "activate:21|21|")
        expect(s, "key Up (grid)", lambda: s.key(UP), "navigate:0,-1|15|")
        expect(s, "key Left (grid)", lambda: s.key(LEFT), "navigate:-1,0|14|")
        expect(s, "key Right (grid)", lambda: s.key(RIGHT), "navigate:1,0|15|")
        expect(s, "key Tab (grid)", lambda: s.key(TAB), "navigate:0,1|21|")
        expect(s, "key Shift-Tab (grid)", lambda: s.key(BACKTAB), "navigate:0,-1|15|")
        expect(s, "key Enter (grid)", lambda: s.key(RETURN), "activate:15|15|")
        expect(s, "key Escape (grid)", lambda: s.key(ESC), "dismiss|15|")
        # --- typing reports the whole text each time, and turns the grid into the results
        expect(s, "type f", lambda: s.type("f"), "query:f|15|f")
        expect(s, "type i", lambda: s.type("i"), "query:fi|15|fi")
        expect(s, "key Backspace", lambda: s.key(BACKSPACE), "query:f|15|f")
        s.type("i")
        # --- while searching, Up and Down move through the results; Left and Right edit the text
        expect(s, "key Down (results)", lambda: s.key(DOWN), "navigate:0,1|15|fi")
        expect(s, "key Up (results)", lambda: s.key(UP), "navigate:0,-1|15|fi")
        expect(s, "key Tab (results)", lambda: s.key(TAB), "navigate:0,1|15|fi")
        expect(s, "key Left (results): the cursor moves", lambda: s.key(LEFT), "", same=True)
        expect(s, "key Right (results): the cursor moves", lambda: s.key(RIGHT), "", same=True)
        expect(s, "key Enter (results)", lambda: s.key(RETURN), "activate:15|15|fi")
        expect(s, "key Escape (results)", lambda: s.key(ESC), "dismiss|15|fi")
        # --- a click on a result row selects it and opens it; headers have no touch area (the rows
        # drawn are: header, Files, FileZilla, Firefox, header, Web)
        print(f"result rows that answer a click: {s.count_of('LauncherPanel::row-touch')} (of 6, the 2 headers do not)")
        expect(s, "click first result", lambda: s.click("LauncherPanel::row-touch", 0), "activate:1|1|fi")
        expect(s, "click third result", lambda: s.click("LauncherPanel::row-touch", 2), "activate:3|3|fi")
        expect(s, "click the web row", lambda: s.click("LauncherPanel::row-touch", 3), "activate:5|5|fi")
        # --- the clear button empties the field and says so
        expect(s, "click clear", lambda: s.click("LauncherPanel::clear-touch"), "query:|5|")
        expect(s, "typing goes on in the field after clear", lambda: s.type("x"), "query:x|5|x")
    finally:
        os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
    print(f"\n{fails} failed")
    sys.exit(fails)


main()
