#!/usr/bin/env python3
"""The build server's records of builds (nl-stats.service).

POST /__be3-stats/build (Caddy checks the token and forwards it here) takes the JSON record crates/be-lib-build-record
makes of each build (guides/build_server.md, The dashboard), and stores it in /var/lib/nl-stats/builds.db, which
Grafana reads (grafana-datasources.yaml).

It also follows bb-worker's log, where Buildbarn writes every action it ran with the CPU time its processes used and the
buck2 invocation that asked for it (the build record's id), and adds each build's up in build_cpu: what the build
cost the server's CPUs, whose total over the cores is how long it would take with the server to itself.

Python's standard library only, so nothing is installed for it.
"""

import json
import os
import re
import sqlite3
import subprocess
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LISTEN = ("127.0.0.1", 50080)
DATABASE = "/var/lib/nl-stats/builds.db"
MAX_BODY = 8 << 20

SCHEMA = """
CREATE TABLE IF NOT EXISTS builds (
    id TEXT PRIMARY KEY,
    started REAL NOT NULL,
    seconds REAL NOT NULL,
    kind TEXT NOT NULL,
    commit_sha TEXT,
    branch TEXT,
    parts TEXT,
    passed INTEGER NOT NULL,
    actions INTEGER,
    cached INTEGER,
    remote INTEGER,
    local INTEGER,
    remote_seconds REAL,
    queue_seconds REAL
);
CREATE INDEX IF NOT EXISTS builds_started ON builds (started);
-- Each action of a build that ran and took long, and every test run: what the slowest tests and
-- compiles are, and how they change. cpu_seconds is what a test's processes used, as its launcher
-- (crates/be-tool-run-test) counts it: what a test costs a server short of CPU.
CREATE TABLE IF NOT EXISTS actions (
    build_id TEXT NOT NULL REFERENCES builds (id) ON DELETE CASCADE,
    started REAL NOT NULL,
    target TEXT NOT NULL,
    category TEXT NOT NULL,
    seconds REAL NOT NULL,
    queue_seconds REAL,
    failed INTEGER NOT NULL,
    cpu_seconds REAL
);
CREATE INDEX IF NOT EXISTS actions_started ON actions (started);
CREATE INDEX IF NOT EXISTS actions_build ON actions (build_id);
-- The build's critical path, in order.
CREATE TABLE IF NOT EXISTS critical_path (
    build_id TEXT NOT NULL REFERENCES builds (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    what TEXT NOT NULL,
    seconds REAL NOT NULL,
    queue_seconds REAL
);
CREATE INDEX IF NOT EXISTS critical_path_build ON critical_path (build_id);
-- The CPU time (user and system) of the actions bb-worker ran for each build, by the build's id, which its record
-- may not have arrived for yet. An action Buildbarn joined to one already running counts for the build that asked first.
CREATE TABLE IF NOT EXISTS build_cpu (
    build_id TEXT PRIMARY KEY,
    cpu_seconds REAL NOT NULL,
    executions INTEGER NOT NULL
);
-- How far into bb-worker's log build_cpu has read: the journal cursor of the last entry it counted.
CREATE TABLE IF NOT EXISTS journal_position (
    unit TEXT PRIMARY KEY,
    cursor TEXT NOT NULL
);
"""

WORKER_UNIT = "bb-worker.service"
# In an ExecuteResponse bb-worker logs: the RequestMetadata's invocation and the POSIXResourceUsage's times, which
# protobuf's JSON leaves out when zero.
INVOCATION = re.compile(r'"toolInvocationId":"([0-9a-f-]{36})"')
USER_TIME = re.compile(r'"userTime":"([0-9.]+)s"')
SYSTEM_TIME = re.compile(r'"systemTime":"([0-9.]+)s"')


def connect():
    database = sqlite3.connect(DATABASE, timeout=30)
    database.execute("PRAGMA foreign_keys = ON")
    return database


def store(record):
    build = record["id"]
    started = float(record["started"])
    actions = record.get("actions", {})
    with connect() as database:
        database.execute("DELETE FROM builds WHERE id = ?", (build,))
        database.execute(
            "INSERT INTO builds VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (
                build,
                started,
                float(record["seconds"]),
                str(record["kind"]),
                record.get("commit"),
                record.get("branch"),
                record.get("parts"),
                1 if record.get("passed") else 0,
                actions.get("total"),
                actions.get("cached"),
                actions.get("remote"),
                actions.get("local"),
                record.get("remote_seconds"),
                record.get("queue_seconds"),
            ),
        )
        database.executemany(
            "INSERT INTO actions (build_id, started, target, category, seconds, queue_seconds, failed, cpu_seconds)"
            " VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            [
                (
                    build,
                    started,
                    str(action["target"]),
                    str(action["category"]),
                    float(action["seconds"]),
                    action.get("queue_seconds"),
                    1 if action.get("failed") else 0,
                    action.get("cpu_seconds"),
                )
                for action in record.get("slow", [])
            ],
        )
        database.executemany(
            "INSERT INTO critical_path VALUES (?, ?, ?, ?, ?)",
            [
                (build, position, str(step["what"]), float(step["seconds"]), step.get("queue_seconds"))
                for position, step in enumerate(record.get("critical_path", []))
            ],
        )


def execution(entry):
    """The build and CPU seconds of one bb-worker journal entry, or None for one that is not an action it ran."""
    message = entry.get("MESSAGE")
    if isinstance(message, list):  # journald's JSON gives a message that is not UTF-8 as its bytes
        message = bytes(message).decode("utf-8", "replace")
    if not isinstance(message, str) or "POSIXResourceUsage" not in message:
        return None
    build = INVOCATION.search(message)
    if not build:
        return None
    seconds = sum(float(found.group(1)) for found in (USER_TIME.search(message), SYSTEM_TIME.search(message)) if found)
    return build.group(1), seconds


def count_executions(follow):
    """Adds what bb-worker's log holds past the saved cursor to build_cpu, saving the cursor with each batch so a
    restart counts nothing twice. Reads to the end of the log, or with follow, on as it grows."""
    with connect() as database:
        row = database.execute("SELECT cursor FROM journal_position WHERE unit = ?", (WORKER_UNIT,)).fetchone()
    command = ["journalctl", "--unit", WORKER_UNIT, "--output", "json", "--no-pager"]
    if row:
        command += ["--after-cursor", row[0]]
    if follow:
        command.append("--follow")
    batch, cursor = {}, None
    # Following, each action is stored as it comes; catching up, in batches.
    batch_size = 1 if follow else 2000
    pending = 0

    def save():
        with connect() as database:
            database.executemany(
                "INSERT INTO build_cpu VALUES (?, ?, ?) ON CONFLICT (build_id) DO UPDATE SET"
                " cpu_seconds = cpu_seconds + excluded.cpu_seconds, executions = executions + excluded.executions",
                [(build, seconds, count) for build, (seconds, count) in batch.items()],
            )
            database.execute(
                "INSERT INTO journal_position VALUES (?, ?) ON CONFLICT (unit) DO UPDATE SET cursor = excluded.cursor",
                (WORKER_UNIT, cursor),
            )
        batch.clear()

    with subprocess.Popen(command, stdout=subprocess.PIPE) as journal:
        for line in journal.stdout:
            try:
                entry = json.loads(line)
            except ValueError:
                continue
            found = execution(entry)
            if not found:
                continue
            build, seconds = found
            total, count = batch.get(build, (0.0, 0))
            batch[build] = (total + seconds, count + 1)
            cursor = entry["__CURSOR"]
            pending += 1
            if pending >= batch_size:
                save()
                pending = 0
        if batch:
            save()


def follow_worker():
    """Catches up on bb-worker's log, then follows it; starts again after anything goes wrong."""
    while True:
        try:
            count_executions(follow=False)
            count_executions(follow=True)
        except Exception as error:  # a journal or database error: logged, then tried again
            print(f"nl-stats: counting bb-worker's actions: {error!r}", file=sys.stderr, flush=True)
        time.sleep(5)


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/__be3-stats/build":
            self.send_error(404)
            return
        length = int(self.headers.get("Content-Length") or 0)
        if not 0 < length <= MAX_BODY:
            self.send_error(413 if length else 411)
            return
        try:
            store(json.loads(self.rfile.read(length)))
        except (ValueError, KeyError, TypeError) as error:
            self.send_error(400, str(error))
            return
        self.send_response(204)
        self.end_headers()

    def log_message(self, format, *args):
        pass


def main():
    os.makedirs(os.path.dirname(DATABASE), exist_ok=True)
    with connect() as database:
        database.executescript(SCHEMA)
        # A database made before actions had cpu_seconds.
        if "cpu_seconds" not in {row[1] for row in database.execute("PRAGMA table_info(actions)")}:
            database.execute("ALTER TABLE actions ADD COLUMN cpu_seconds REAL")
    os.chmod(DATABASE, 0o644)
    threading.Thread(target=follow_worker, daemon=True).start()
    ThreadingHTTPServer(LISTEN, Handler).serve_forever()


if __name__ == "__main__":
    main()
