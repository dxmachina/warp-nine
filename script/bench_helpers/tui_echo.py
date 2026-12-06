#!/usr/bin/env python3
"""A stand-in for a full-screen program, for `script/bench run raw`.

Puts the terminal in raw mode and answers every key in two parts, as a TUI does: the
echo at once, then a status-line redraw 2 ms later inside a synchronized update.
Ctrl-D ends it. `--alt` uses the alternate screen.
"""

import os
import sys
import termios
import time
import tty


def main() -> None:
    alt = "--alt" in sys.argv
    fd = sys.stdin.fileno()
    saved = termios.tcgetattr(fd)
    out = sys.stdout.buffer
    tty.setraw(fd)
    try:
        if alt:
            out.write(b"\x1b[?1049h\x1b[2J\x1b[H")
        out.write(b"ready\r\n")
        out.flush()
        keys = 0
        while True:
            data = os.read(fd, 64)
            if not data or b"\x04" in data:
                break
            out.write(data)
            out.flush()
            time.sleep(0.002)
            keys += len(data)
            status = b" keys: %d " % keys
            out.write(b"\x1b[?2026h\x1b7\x1b[999;1H\x1b[2K" + status + b"\x1b8\x1b[?2026l")
            out.flush()
    finally:
        if alt:
            out.write(b"\x1b[?1049l")
        out.flush()
        termios.tcsetattr(fd, termios.TCSADRAIN, saved)


if __name__ == "__main__":
    main()
