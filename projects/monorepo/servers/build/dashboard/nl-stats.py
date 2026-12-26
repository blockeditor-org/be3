#!/usr/bin/env python3
"""The build server's records of builds (nl-stats.service).

POST /__be3-stats/build (Caddy checks the token and forwards it here) takes the JSON record projects/monorepo/crates/be-lib-build-record
makes of each build (projects/monorepo/guides/build_server.md, The dashboard), and stores it in /var/lib/nl-stats/builds.db, which
Grafana reads (grafana-datasources.yaml).

It also follows bb-worker's log, where Buildbarn writes every action it ran with the CPU time its processes used, when
it took and gave back its slot, and the buck2 invocation that asked for it (the build record's id), and adds each
build's up in build_cpu: a build cannot take less than its slot time over the worker's slots, however free the server.

Python's standard library only, so nothing is installed for it.
"""

import datetime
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
-- (projects/monorepo/crates/be-tool-run-test) counts it: what a test costs a server short of CPU.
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
-- The actions bb-worker ran for each build, by the build's id, which its record may not have arrived for yet: their
-- CPU time (user and system), and how long they held a worker slot, from taking it to giving it back (fetching inputs
-- and storing outputs included). An action Buildbarn joined to one already running counts for the build that asked
-- first.
CREATE TABLE IF NOT EXISTS build_cpu (
    build_id TEXT PRIMARY KEY,
    cpu_seconds REAL NOT NULL,
    slot_seconds REAL NOT NULL,
    executions INTEGER NOT NULL
);
-- How far into bb-worker's log build_cpu has read: the journal cursor of the last entry it counted.
CREATE TABLE IF NOT EXISTS journal_position (
    unit TEXT PRIMARY KEY,
    cursor TEXT NOT NULL
);
"""

WORKER_UNIT = "bb-worker.service"
# How often, following bb-worker's log, what it counted is written.
SAVE_EVERY = 5.0
# In an ExecuteResponse bb-worker logs: the RequestMetadata's invocation and the POSIXResourceUsage's times, which
# protobuf's JSON leaves out when zero.
INVOCATION = re.compile(r'"toolInvocationId":"([0-9a-f-]{36})"')
USER_TIME = re.compile(r'"userTime":"([0-9.]+)s"')
SYSTEM_TIME = re.compile(r'"systemTime":"([0-9.]+)s"')
WORKER_START = re.compile(r'"workerStartTimestamp":"([^"]+)"')
WORKER_COMPLETED = re.compile(r'"workerCompletedTimestamp":"([^"]+)"')


def timestamp(text):
    """Seconds since the epoch of protobuf's JSON timestamp, such as 2026-12-09T02:39:14.130857418Z."""
    whole, _, fraction = text.rstrip("Z").partition(".")
    moment = datetime.datetime.strptime(whole, "%Y-%m-%dT%H:%M:%S").replace(tzinfo=datetime.timezone.utc)
    return moment.timestamp() + (float("0." + fraction) if fraction else 0.0)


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
    """The build, CPU seconds and slot seconds of one bb-worker journal entry, or None for one that is not an action it
    ran."""
    message = entry.get("MESSAGE")
    if isinstance(message, list):  # journald's JSON gives a message that is not UTF-8 as its bytes
        message = bytes(message).decode("utf-8", "replace")
    if not isinstance(message, str) or "POSIXResourceUsage" not in message:
        return None
    build = INVOCATION.search(message)
    if not build:
        return None
    cpu = sum(float(found.group(1)) for found in (USER_TIME.search(message), SYSTEM_TIME.search(message)) if found)
    start, completed = WORKER_START.search(message), WORKER_COMPLETED.search(message)
    slot = max(0.0, timestamp(completed.group(1)) - timestamp(start.group(1))) if start and completed else 0.0
    return build.group(1), cpu, slot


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
    # Catching up, in batches; following, every few seconds, so the dashboard's reads seldom wait on a write.
    batch_size = 2000
    saved = time.monotonic()
    pending = 0

    def save():
        with connect() as database:
            database.executemany(
                "INSERT INTO build_cpu VALUES (?, ?, ?, ?) ON CONFLICT (build_id) DO UPDATE SET"
                " cpu_seconds = cpu_seconds + excluded.cpu_seconds, slot_seconds = slot_seconds + excluded.slot_seconds,"
                " executions = executions + excluded.executions",
                [(build, cpu, slot, count) for build, (cpu, slot, count) in batch.items()],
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
            build, cpu, slot = found
            cpu_total, slot_total, count = batch.get(build, (0.0, 0.0, 0))
            batch[build] = (cpu_total + cpu, slot_total + slot, count + 1)
            cursor = entry["__CURSOR"]
            pending += 1
            if pending >= batch_size or (follow and time.monotonic() - saved >= SAVE_EVERY):
                save()
                pending = 0
                saved = time.monotonic()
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
        # A build_cpu made before it had slot_seconds is counted again from the start of bb-worker's log.
        columns = {row[1] for row in database.execute("PRAGMA table_info(build_cpu)")}
        if columns and "slot_seconds" not in columns:
            database.execute("DROP TABLE build_cpu")
            database.execute("DROP TABLE IF EXISTS journal_position")
        database.executescript(SCHEMA)
        # A database made before actions had cpu_seconds.
        if "cpu_seconds" not in {row[1] for row in database.execute("PRAGMA table_info(actions)")}:
            database.execute("ALTER TABLE actions ADD COLUMN cpu_seconds REAL")
    os.chmod(DATABASE, 0o644)
    threading.Thread(target=follow_worker, daemon=True).start()
    ThreadingHTTPServer(LISTEN, Handler).serve_forever()


if __name__ == "__main__":
    main()
