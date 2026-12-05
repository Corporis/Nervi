#!/usr/bin/env python3
"""Pure Codex event forwarder. Task state and session memory belong to the hub."""
import hashlib
import json
import os
import re
from pathlib import Path
import socket
import subprocess
import sys
sys.dont_write_bytecode = True

SLOT_KEYS = ("TERM_SESSION_ID", "ITERM_SESSION_ID", "WEZTERM_PANE", "KITTY_WINDOW_ID", "TMUX_PANE", "WT_SESSION", "ConEmuPID")

# What runs a hook command without being the agent: a shell, or Windows'
# Python launcher (`py -3`).
WRAPPERS = {"sh", "bash", "zsh", "fish", "dash", "cmd", "powershell", "pwsh", "py"}
# Windows has no `ps`: one query for every process, "pid ppid name" a line.
WINDOWS_PROCESSES = 'Get-CimInstance Win32_Process | ForEach-Object { "$($_.ProcessId) $($_.ParentProcessId) $($_.Name)" }'


def process_table(text):
    """pid -> "ppid name", the shape `walk_agent` reads."""
    table = {}
    for line in text.splitlines():
        match = re.match(r"^(\d+)\s+(\d+)\s+(.+)$", line.strip())
        if match:
            table[int(match.group(1))] = f"{match.group(2)} {match.group(3)}"
    return table


def windows_processes():
    try:
        out = subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", WINDOWS_PROCESSES],
                             capture_output=True, text=True, timeout=3).stdout
    except Exception:
        return {}
    return process_table(out or "")


def ps_line(pid):
    return subprocess.check_output(["ps", "-p", str(pid), "-o", "ppid=,comm="], text=True,
                                   stderr=subprocess.DEVNULL, timeout=0.1)


def walk_agent(start, lookup):
    """From `start`, step past wrappers; node and python are often the agent."""
    pid = start
    for _ in range(6):
        try:
            parent, name = lookup(pid).strip().split(None, 1)
            name = Path(name.replace("\\", "/")).name.lower().removesuffix(".exe")
            if name not in WRAPPERS and not name.endswith(".sh"):
                break
            parent = int(parent)
            if parent <= 1 or parent == pid:
                break
            pid = parent
        except Exception:
            break
    return pid if pid > 1 else None


def agent_pid():
    if sys.platform == "win32":
        table = windows_processes()
        return walk_agent(os.getppid(), lambda pid: table.get(pid, ""))
    return walk_agent(os.getppid(), ps_line)

def terminal_identity():
    """The session tty. A hook is often spawned off-tty; walk ancestors."""
    if sys.platform == 'win32':
        return None
    pid = os.getpid()
    seen = set()
    for _ in range(8):
        if pid <= 1 or pid in seen:
            break
        seen.add(pid)
        try:
            line = subprocess.check_output(['ps', '-p', str(pid), '-o', 'ppid=,tty='], text=True,
                stderr=subprocess.DEVNULL, timeout=0.1).strip()
        except (OSError, subprocess.SubprocessError):
            break
        parts = line.split(None, 1)
        if len(parts) != 2:
            break
        parent, tty = parts
        name = tty.removeprefix('/dev/')
        if re.fullmatch(r'ttys\d+|pts/\d+', name):
            return socket.gethostname().lower(), '/dev/' + name
        try:
            parent = int(parent)
        except ValueError:
            break
        if parent <= 1 or parent == pid:
            break
        pid = parent
    return None

def enrich(payload):
    result = dict(payload)
    pid = agent_pid()
    token = next((f"{key}:{os.environ[key]}" for key in SLOT_KEYS if os.environ.get(key)), f"pid:{pid}")
    result.update(agentPid=pid, slotId=hashlib.sha256(token.encode()).hexdigest()[:32])
    found = terminal_identity()
    if found:
        host, terminal = found
        result.update(terminalHost=host, terminalName=terminal)
    return result

def forward(payload):
    body = json.dumps(enrich(payload), ensure_ascii=False).encode("utf-8")
    header = ("POST /v1/hook?producer=codex HTTP/1.1\r\nHost: 127.0.0.1:17890\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: " + str(len(body)) + "\r\n\r\n").encode("ascii")
    with socket.create_connection(("127.0.0.1", 17890), timeout=0.25) as connection:
        connection.sendall(header + body)
        # Keep the request alive until the hub accepts it; still bounded and fail-open.
        try: connection.recv(1)
        except (TimeoutError, OSError): pass

def main():
    try:
        payload = json.load(sys.stdin)
        if isinstance(payload, dict):
            forward(payload)
    except Exception:
        pass
    return 0

if __name__ == "__main__":
    sys.exit(main())
