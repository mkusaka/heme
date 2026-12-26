#!/usr/bin/env python3
"""Give Blood's bsqlite and heme-sqlite-engine the same faults and compare what is left.

See README.md. Exit status: 0 no difference or skipped, 1 a difference, 2 a usage error.
"""

import argparse
import collections
import os
import platform
import random
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CHECK = "SELECT count(*),sum(a),sum(c),sum(length(b)) FROM t; PRAGMA integrity_check"
FAULTS = ("eio", "enospc", "kill", "half")


def skip(why):
    print(f"SKIPPED: {why}. Nothing was compared.")
    sys.exit(0)


def random_script(r):
    """SQL statements over one table, with either journal, checkpoints and VACUUM."""
    rows = 0
    sql = ["CREATE TABLE t(a INTEGER PRIMARY KEY,b TEXT,c INT)"]
    if r.random() < 0.6:
        sql.append("CREATE INDEX i ON t(c)")
    if r.random() < 0.5:
        sql.append("PRAGMA journal_mode=WAL")
    if r.random() < 0.5:
        sql.append(f"PRAGMA synchronous={r.choice(['NORMAL', 'FULL', 'EXTRA', 'OFF'])}")
    for _ in range(r.randint(3, 7)):
        kind = r.random()
        size = r.choice([5, 300, 5000])
        if kind < 0.45:
            values = ",".join(
                f"({rows + i},'{chr(97 + r.randrange(26)) * size}',{r.randrange(50)})"
                for i in range(r.randint(1, 12))
            )
            sql.append(f"INSERT INTO t VALUES{values}")
            rows += 12
        elif kind < 0.6:
            text = chr(65 + r.randrange(26)) * size
            sql.append(f"UPDATE t SET b='{text}',c=c+1 WHERE a%{r.randint(2, 4)}=0")
        elif kind < 0.72:
            sql.append(f"DELETE FROM t WHERE c<{r.randrange(40)}")
        elif kind < 0.8:
            end = r.choice(["COMMIT", "ROLLBACK"])
            sql.append(
                f"BEGIN; INSERT INTO t VALUES({rows + 100},'q',1); UPDATE t SET c=9 WHERE a>3; {end}"
            )
            rows += 101
        elif kind < 0.87:
            sql.append("PRAGMA wal_checkpoint(TRUNCATE)")
        elif kind < 0.93:
            sql.append("VACUUM")
        else:
            sql.append(f"PRAGMA journal_mode={r.choice(['WAL', 'DELETE'])}")
    return sql


def without_salts(name, data):
    """A WAL without its random salts and the checksums over them, as in fault.c."""
    if not name.endswith("-wal"):
        return data
    frames = range(32, len(data), 4120)
    kept = b"".join(data[i : i + 8] + data[i + 24 : i + 4120] for i in frames)
    return data[:16] + kept + str(len(data)).encode()


def files(folder):
    found = {}
    for name in sorted(os.listdir(folder)):
        if name.startswith("t.db") and not name.endswith("-shm"):
            with open(os.path.join(folder, name), "rb") as f:
                found[name] = without_salts(name, f.read())
    return found


class Comparison:
    def __init__(self, blood, engine, work):
        self.programs = {"engine": engine, "blood": blood}
        self.work = work
        self.library = os.path.join(work, "fault.dylib")
        self.base = os.path.join(work, "base")
        self.counts = collections.Counter()
        self.bad = []
        source = os.path.join(HERE, "fault.c")
        subprocess.run(["cc", "-O1", "-Wall", "-dynamiclib", "-o", self.library, source], check=True)

    def run(self, program, folder, sql, log=None, at=0, how=""):
        env = {
            "PATH": "/usr/bin:/bin",
            "TMPDIR": folder,
            "DYLD_INSERT_LIBRARIES": self.library,
        }
        if log:
            env["FAULT_LOG"] = log
        if at:
            env.update(FAULT_AT=str(at), FAULT_HOW=how)
        command = [program, os.path.join(folder, "t.db"), sql]
        p = subprocess.run(command, env=env, capture_output=True, timeout=120)
        # Each program puts its own name before the message.
        return p.returncode, p.stdout, p.stderr.split(b": ", 1)[-1]

    def both(self, sql, at=0, how=""):
        results = []
        for name, program in self.programs.items():
            folder = os.path.join(self.work, name)
            shutil.rmtree(folder, ignore_errors=True)
            shutil.copytree(self.base, folder)
            log = os.path.join(self.work, name + ".log")
            open(log, "wb").close()
            result = self.run(program, folder, sql, log, at, how)
            with open(log, encoding="ascii", errors="replace") as f:
                results.append((result, files(folder), f.read()))
        return results

    def recovery(self):
        """Open what the fault left with each engine, then with sqlite3."""
        folders = {n: os.path.join(self.work, n) for n in self.programs}
        got = [self.run(p, folders[n], CHECK) for n, p in self.programs.items()]
        left = [files(folder) for folder in folders.values()]
        if got[0] != got[1] or left[0] != left[1]:
            return "recovery differs"
        code, out, _ = got[0]
        if code != 0:
            return "neither engine recovers"
        if not out.endswith(b"ok\n"):
            return "integrity_check fails in both engines"
        db = os.path.join(folders["engine"], "t.db")
        p = subprocess.run(["sqlite3", "-separator", "\t", db, CHECK], capture_output=True)
        return None if p.stdout == out else "sqlite3 reads something else"

    def note(self, seed, at, how, what):
        self.counts["problems"] += 1
        self.bad.append(f"seed {seed}, change {at}, {how}: {what}")

    def script(self, seed):
        r = random.Random(seed)
        sql = random_script(r)
        cut = r.randint(1, len(sql) - 1)
        shutil.rmtree(self.base, ignore_errors=True)
        os.mkdir(self.base)
        self.run(self.programs["blood"], self.base, ";".join(sql[:cut]))
        rest = ";".join(sql[cut:])
        self.counts["scripts"] += 1
        engine, blood = self.both(rest)
        if engine != blood:
            self.note(seed, 0, "no fault", "the runs differ")
            return
        changes = blood[2].count("\n")
        self.counts["changes"] += changes
        for at in range(1, changes + 1):
            for how in FAULTS:
                self.counts["faults"] += 1
                engine, blood = self.both(rest, at, how)
                if engine != blood:
                    parts = zip(("result", "files", "calls"), engine, blood)
                    what = ", ".join(n for n, a, b in parts if a != b)
                    self.note(seed, at, how, f"different {what}")
                elif problem := self.recovery():
                    self.note(seed, at, how, problem)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("engine", help="the built example, target/release/examples/engine")
    parser.add_argument("--scripts", type=int, default=5, help="how many random scripts (default 5)")
    parser.add_argument("--first", type=int, default=0, help="the first seed (default 0)")
    args = parser.parse_args()
    if platform.system() != "Darwin":
        skip("this needs macOS")
    folder = os.environ.get("HEME_BLOOD_BIN")
    if not folder:
        skip("HEME_BLOOD_BIN is not set")
    blood = os.path.join(folder, "bsqlite")
    if not os.access(blood, os.X_OK):
        skip(f"{blood} is not there")
    for tool in ("cc", "sqlite3"):
        if not shutil.which(tool):
            skip(f"{tool} is not installed")
    engine = os.path.abspath(args.engine)
    if not os.access(engine, os.X_OK):
        parser.error(f"{engine} is not an executable")
    with tempfile.TemporaryDirectory(prefix="heme-sqlite-faults.") as work:
        c = Comparison(blood, engine, os.path.realpath(work))
        for seed in range(args.first, args.first + args.scripts):
            c.script(seed)
            print(f"seed {seed}: {dict(c.counts)}", flush=True)
    for line in c.bad:
        print(line)
    if not c.counts["faults"]:
        print("No fault was compared.")
        return 1
    return 1 if c.bad else 0


if __name__ == "__main__":
    sys.exit(main())
