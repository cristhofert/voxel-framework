#!/usr/bin/env python3
"""Screenshots of the menu button outlines in every interaction state.

A JSON automation script cannot hover a button: `ui_activate` presses and
releases it, and no step moves the cursor. This client drives the example
through the remote endpoint instead and uses two methods of the Bevy Remote
Protocol:

- `world.mutate_components` on the window's cursor position, so Bevy's own
  UI focus system marks the button under it `Hovered`;
- `world.insert_components` of `Interaction::Pressed` on the button under
  the cursor, which Bevy keeps until the mouse is released.

Start the example with outlines on and the endpoint open, then run this:

    cargo run --example basic_world --features asteroid,automation -- \\
        --outlines --automation-remote 15702
    python3 examples/automation/button_outlines.py

It leaves PNGs in `./automation/`, checks the outline color of the button in
each of them (white idle, yellow hovered, red pressed, as `--outlines` draws
them) and exits the game. The exit status is non-zero if a check failed.

Only the Python standard library is used. The endpoint listens on 127.0.0.1.
"""

import json
import os
import sys
import threading
import time
import urllib.request
import zlib

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 15702
URL = f"http://127.0.0.1:{PORT}"
OUT = "automation"

WINDOW = "bevy_window::window::Window"
INTERACTION = "bevy_ui::focus::Interaction"

# Colors of `demo_button_outlines` in examples/basic_world.rs, as 8-bit sRGB.
WHITE = (255, 255, 255)
YELLOW = (255, 217, 0)
RED = (255, 26, 26)


def rpc(method, params=None):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
    request = urllib.request.Request(URL, data=body.encode(), method="POST")
    with urllib.request.urlopen(request, timeout=10) as response:
        reply = json.load(response)
    if "error" in reply:
        raise RuntimeError(f"{method}: {reply['error']}")
    return reply["result"]


def frame():
    return rpc("voxel.status")["frame"]


def wait_frames(count):
    target = frame() + count
    while frame() < target:
        time.sleep(0.01)


def wait_for(description, predicate, timeout=30.0):
    deadline = time.time() + timeout
    while time.time() < deadline:
        found = predicate()
        if found:
            return found
        time.sleep(0.05)
    raise RuntimeError(f"timed out waiting for {description}")


def button(automation_id):
    """The visible button with this `AutomationId`, from `voxel.ui_list`."""
    matches = [
        element
        for element in rpc("voxel.ui_list")
        if element["id"] == automation_id and element["visible"]
    ]
    return matches[0] if len(matches) == 1 else None


def interaction(entity):
    reply = rpc("world.get_components", {"entity": entity, "components": [INTERACTION]})
    return reply["components"].get(INTERACTION)


def request_screenshot(name):
    path = os.path.join(OUT, f"{name}.png")
    if os.path.exists(path):
        os.remove(path)
    rpc("voxel.run", {"do": "screenshot", "name": name})
    return path


def wait_screenshot(path):
    wait_for(path, lambda: rpc("voxel.status")["pending_screenshots"] == 0 and os.path.exists(path))
    return path


def read_png(path):
    """Decodes an 8-bit RGB or RGBA PNG into (width, channels, rows)."""
    with open(path, "rb") as file:
        data = file.read()
    position, idat = 8, b""
    while position < len(data):
        length = int.from_bytes(data[position:position + 4], "big")
        kind = data[position + 4:position + 8]
        chunk = data[position + 8:position + 8 + length]
        if kind == b"IHDR":
            width, height = int.from_bytes(chunk[0:4], "big"), int.from_bytes(chunk[4:8], "big")
            depth, color_type = chunk[8], chunk[9]
        elif kind == b"IDAT":
            idat += chunk
        position += 12 + length
    if depth != 8 or color_type not in (2, 6):
        raise RuntimeError(f"{path}: unsupported PNG (depth {depth}, color type {color_type})")
    channels = 3 if color_type == 2 else 4
    raw, stride, rows, previous = zlib.decompress(idat), width * channels, [], bytearray(width * channels)
    for y in range(height):
        start = y * (stride + 1)
        kind, line = raw[start], bytearray(raw[start + 1:start + 1 + stride])
        for i in range(stride):
            left = line[i - channels] if i >= channels else 0
            up = previous[i]
            up_left = previous[i - channels] if i >= channels else 0
            if kind == 1:
                line[i] = (line[i] + left) & 255
            elif kind == 2:
                line[i] = (line[i] + up) & 255
            elif kind == 3:
                line[i] = (line[i] + (left + up) // 2) & 255
            elif kind == 4:
                estimate = left + up - up_left
                pa, pb, pc = abs(estimate - left), abs(estimate - up), abs(estimate - up_left)
                line[i] = (line[i] + (left if pa <= pb and pa <= pc else up if pb <= pc else up_left)) & 255
        rows.append(line)
        previous = line
    return width, channels, rows


failures = []


def check_outline(path, element, expected, scale):
    """Compares the pixel in the middle of the button's left border."""
    width, channels, rows = read_png(path)
    rect = element["rect"]
    x = int((rect["x"] + 1) * scale)
    y = int((rect["y"] + rect["height"] / 2) * scale)
    pixel = tuple(rows[y][x * channels:x * channels + 3])
    close = all(abs(a - b) <= 12 for a, b in zip(pixel, expected))
    verdict = "ok" if close else "FAIL"
    print(f"{verdict}  {path}: '{element['text']}' border {pixel}, expected {expected}")
    if not close:
        failures.append(path)


def main():
    wait_for("the remote endpoint", lambda: _alive(), timeout=180.0)
    os.makedirs(OUT, exist_ok=True)

    windows = rpc("world.query", {"data": {"components": [WINDOW]}, "filter": {}})
    window = windows[0]["entity"]
    scale = windows[0]["components"][WINDOW]["resolution"]["scale_factor"]

    def hover(element):
        rect = element["rect"]
        center = [(rect["x"] + rect["width"] / 2) * scale, (rect["y"] + rect["height"] / 2) * scale]
        rpc("world.mutate_components", {
            "entity": window,
            "component": WINDOW,
            "path": ".internal.physical_cursor_position",
            "value": center,
        })
        wait_for(f"'{element['text']}' hovered", lambda: interaction(element["entity"]) == "Hovered")
        wait_frames(3)

    def press_and_capture(element, name):
        """Presses a button whose action ends its menu, capturing that frame.

        The press and the screenshot are sent at once so both are applied
        before the next frame, the only one in which the button is drawn
        pressed. A late request shows in the check as a wrong color.
        """
        path = os.path.join(OUT, f"{name}.png")
        if os.path.exists(path):
            os.remove(path)
        press = threading.Thread(target=rpc, args=("world.insert_components", {
            "entity": element["entity"],
            "components": {INTERACTION: "Pressed"},
        }))
        shot = threading.Thread(target=rpc, args=("voxel.run", {"do": "screenshot", "name": name}))
        press.start()
        shot.start()
        press.join()
        shot.join()
        return wait_screenshot(path)

    # Pause menu.
    rpc("voxel.run", {"do": "key", "key": "Escape"})
    resume = wait_for("the pause menu", lambda: button("pause.resume"))
    settings = button("pause.settings")
    wait_frames(10)
    check_outline(wait_screenshot(request_screenshot("outline-pause-idle")), settings, WHITE, scale)

    hover(resume)
    check_outline(wait_screenshot(request_screenshot("outline-pause-hover-primary")), resume, YELLOW, scale)
    hover(settings)
    path = wait_screenshot(request_screenshot("outline-pause-hover-secondary"))
    check_outline(path, settings, YELLOW, scale)
    check_outline(path, resume, WHITE, scale)

    check_outline(press_and_capture(settings, "outline-pause-pressed-secondary"), settings, RED, scale)

    # Settings screen, opened by that press.
    back = wait_for("the settings screen", lambda: button("settings.back"))
    arrow = button("settings.fov.increase")
    wait_frames(10)
    check_outline(wait_screenshot(request_screenshot("outline-settings-idle")), back, WHITE, scale)

    hover(arrow)
    check_outline(wait_screenshot(request_screenshot("outline-settings-hover-secondary")), arrow, YELLOW, scale)

    # The arrow stays on screen when pressed, so its pressed state holds.
    rpc("world.insert_components", {"entity": arrow["entity"], "components": {INTERACTION: "Pressed"}})
    wait_frames(3)
    check_outline(wait_screenshot(request_screenshot("outline-settings-pressed-secondary")), arrow, RED, scale)

    # Undo the step of the arrow before Back saves the settings.
    undo = button("settings.fov.decrease")
    rpc("world.insert_components", {"entity": undo["entity"], "components": {INTERACTION: "Pressed"}})
    wait_frames(3)

    hover(back)
    check_outline(wait_screenshot(request_screenshot("outline-settings-hover-primary")), back, YELLOW, scale)
    check_outline(press_and_capture(back, "outline-settings-pressed-primary"), back, RED, scale)

    rpc("voxel.run", {"do": "quit"})
    if failures:
        print(f"{len(failures)} check(s) failed")
        return 1
    print("all outline checks passed")
    return 0


def _alive():
    try:
        rpc("voxel.status")
        return True
    except OSError:
        return False


if __name__ == "__main__":
    sys.exit(main())
