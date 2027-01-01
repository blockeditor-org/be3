#!/usr/bin/env python3
"""The factory's page (projects/monorepo/guides/parallel_agents.md): index.html, and /factory/data.json, which says what the
agents work on, what CI verifies and what landed, out of the history of the branch factory/state and GitHub's public API.

It listens on 127.0.0.1:50081, and Caddy lets in who may see the dashboard. Nothing is read while nobody looks: a
request reads the branches again once the last answer is REFRESH seconds old. GitHub allows 60 requests an hour without
a token, so what CI says is asked at most every CHECKS seconds, and git is asked for everything else.
"""

import http.server
import json
import os
import pathlib
import subprocess
import threading
import time
import urllib.request

REPOSITORY = "blockeditor-org/be3"
REFRESH = 15
CHECKS = 150
# How far back the timeline and the log go.
SHOWN = 24 * 60 * 60
HERE = pathlib.Path(__file__).parent
REPOSITORIES = pathlib.Path(os.environ.get("STATE_DIRECTORY", "/var/lib/nl-factory"))


def git(repository, *arguments):
    return subprocess.run(
        ["git", "-C", str(REPOSITORIES / repository), *arguments],
        check=True,
        capture_output=True,
        text=True,
        timeout=120,
    ).stdout


def fetch(repository, *arguments):
    if not (REPOSITORIES / repository / "HEAD").exists():
        (REPOSITORIES / repository).mkdir(parents=True, exist_ok=True)
        git(repository, "init", "--quiet", "--bare")
        git(repository, "remote", "add", "origin", f"https://github.com/{REPOSITORY}")
    git(repository, "fetch", "--quiet", "--prune", *arguments)


class Checks:
    """What CI says of a commit, asked again only while it may still change."""

    def __init__(self):
        self.known = {}

    def of(self, commit):
        asked, checks = self.known.get(commit, (0, []))
        if time.time() - asked > (CHECKS if any(c["status"] != "completed" for c in checks) or not checks else 3600):
            try:
                url = f"https://api.github.com/repos/{REPOSITORY}/commits/{commit}/check-runs?per_page=100"
                with urllib.request.urlopen(url, timeout=20) as answer:
                    runs = json.load(answer)["check_runs"]
                checks = [
                    {"name": r["name"], "status": r["status"], "conclusion": r["conclusion"], "url": r["details_url"]}
                    for r in runs
                    if r["app"]["slug"] == "github-actions" and r["conclusion"] != "skipped"
                ]
            except (OSError, ValueError, KeyError) as error:
                print(f"GitHub did not say what CI made of {commit}: {error}", flush=True)
            self.known = {c: k for c, k in self.known.items() if time.time() - k[0] < 7200}
            self.known[commit] = (time.time(), checks)
        return checks


class Factory:
    def __init__(self):
        self.lock = threading.Lock()
        self.read = 0
        self.answer = b""
        self.states = {}
        self.checks = Checks()

    def data(self):
        with self.lock:
            if time.time() - self.read >= REFRESH:
                self.answer = json.dumps(self.look()).encode()
                self.read = time.time()
            return self.answer

    def look(self):
        fetch("state.git", "origin", "+refs/heads/factory/state:refs/heads/state")
        fetch(
            "commits.git",
            "--filter=tree:0",
            "origin",
            "+refs/heads/main:refs/heads/main",
            "+refs/heads/b/*:refs/heads/b/*",
            "+refs/heads/factory/batch/*:refs/heads/factory/batch/*",
            "+refs/tags/v*:refs/tags/v*",
        )
        since = int(time.time()) - SHOWN
        log = [
            line.split(" ")
            for line in git("state.git", "log", "--reverse", f"--since={since}", "--format=%H %ct", "state").splitlines()
        ]
        if not log:
            log = [git("state.git", "log", "-1", "--format=%H %ct", "state").split()]
        self.states = {
            commit: self.states.get(commit) or json.loads(git("state.git", "show", f"{commit}:state.json"))
            for commit, _ in log
        }
        state = self.states[log[-1][0]]
        spans, events = history([(int(at), self.states[commit]) for commit, at in log])
        for task in state["tasks"]:
            task["push"] = self.push(task["branch"])
        batch = state["batch"]
        main = git("commits.git", "rev-parse", "main").strip()
        return {
            "members": state["members"],
            "plans": state["plans"],
            "tasks": [{**task, "stage": stage(state, task)} for task in state["tasks"]],
            "batch": batch,
            "search": state["search"],
            "ci": self.checks.of(git("commits.git", "rev-parse", batch["branch"]).strip()) if batch else [],
            "landed": state["landed"][::-1],
            "spans": spans,
            "events": events[::-1],
            "main": {"commit": main, "ci": self.checks.of(main)},
            "live": self.live(),
        }

    def push(self, branch):
        try:
            at, what = git("commits.git", "log", "-1", "--format=%ct %s", f"refs/heads/{branch}").strip().split(" ", 1)
        except subprocess.CalledProcessError:
            return None  # nothing is pushed yet
        return {"at": int(at), "what": what, "commits": int(git("commits.git", "rev-list", "--count", f"main..{branch}"))}

    def live(self):
        tags = git("commits.git", "tag", "--list", "v*", "--sort=-version:refname").split()
        if not tags:
            return None
        return {"tag": tags[0], "behind": int(git("commits.git", "rev-list", "--count", f"{tags[0]}..main"))}


def stage(state, task):
    return "ci" if state["batch"] and task["id"] in state["batch"]["tasks"] else task["stage"]


def history(states):
    """Each task's stages with when it came to them, and what happened, oldest first."""
    spans, events, before = {}, [], None
    for at, state in states:
        now = {t["id"]: (stage(state, t), t["builder"], t["title"]) for t in state["tasks"]}
        now.update({l["id"]: ("landed", None, l["title"]) for l in state["landed"] if l["at"] >= states[0][0]})
        for task, (to, builder, title) in now.items():
            span = spans.setdefault(task, {"id": task, "title": title, "steps": []})
            span["title"] = title
            if not span["steps"] or span["steps"][-1]["stage"] != to:
                span["steps"].append({"stage": to, "at": at})
                if before and (task in before or to != "queued"):
                    events.append({"at": at, "task": task, "stage": to, "who": builder})
        for task, span in spans.items():
            if task not in now and span["steps"][-1]["stage"] not in ("landed", "dropped"):
                span["steps"].append({"stage": "dropped", "at": at})
        reviews = {t["id"]: t["review"] for t in state["tasks"] if t["review"]}
        for task, review in reviews.items():
            if before is not None and before.get(task) != review:
                events.append({"at": at, "task": task, "stage": "passed" if review["passed"] else "failed", "who": None})
        before = {**dict.fromkeys(now), **reviews}
    return list(spans.values()), events


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.split("?")[0]
        if path == "/factory":
            self.answer(200, "text/html; charset=utf-8", (HERE / "index.html").read_bytes())
        elif path == "/factory/data.json":
            try:
                self.answer(200, "application/json", FACTORY.data())
            except (subprocess.SubprocessError, ValueError, KeyError) as error:
                print(f"could not read the factory's state: {error} {getattr(error, 'stderr', '')}", flush=True)
                self.answer(502, "text/plain", b"the factory's state could not be read\n")
        else:
            self.answer(404, "text/plain", b"there is no such page\n")

    def answer(self, status, kind, body):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


FACTORY = Factory()
if __name__ == "__main__":
    http.server.ThreadingHTTPServer(("127.0.0.1", 50081), Handler).serve_forever()
