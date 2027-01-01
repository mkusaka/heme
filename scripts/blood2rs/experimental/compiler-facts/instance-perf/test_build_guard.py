#!/usr/bin/env python3
"""Synthetic guard controls; never builds or invokes the Blood compiler."""
from pathlib import Path
import json
import os
import signal
import subprocess
import tempfile
import time

def need(ok, why):
    if not ok:
        raise RuntimeError(why)

def main():
    script = Path(__file__).with_name("run-rev3-o2-selfbuild.sh").read_text()
    # Exercise the actual bounded process-group runner, not a reimplemented loop.
    region = script[script.index('cd "$B2R_OUT/src"\n'):]
    results = {}
    with tempfile.TemporaryDirectory(prefix="b2r-guard-test-") as td:
        root = Path(td)
        for name in ("normal", "memory", "interrupt"):
            out = root/name
            out.mkdir(); (out/"src").mkdir(); (out/"cache").mkdir()
            # The command is a controlled local shell child. The real source and
            # compiler pin checks are intentionally not part of this synthetic test.
            program = out/"test.sh"
            child = "exit 0" if name == "normal" else (
                'trap "exit 0" TERM; : > "$B2R_OUT/child-ready"; while :; do sleep 10; done'
            )
            program.write_text(
                'set -euo pipefail\nexport B2R_OUT="$1"\nphase=load\n'
                'verify_src() { :; }\nstop_disk_kib=1\n'
                f'stop_ram_kib={2**62 if name == "memory" else 1}\n'
                'cmd=(/bin/bash -c "$2")\n' + region
            )
            p = subprocess.Popen(["/bin/bash", str(program), str(out), child],
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                 start_new_session=True)
            try:
                if name == "interrupt":
                    until = time.monotonic()+8
                    while not (out/"child-ready").is_file():
                        need(p.poll() is None and time.monotonic()<until,"child did not start")
                        time.sleep(0.05)
                    p.send_signal(signal.SIGTERM)
                stdout, stderr = p.communicate(timeout=18)
                guard = (out/"load.guard").read_text().strip()
                actual = int((out/"load.exit").read_text())
                expected = {"normal":"", "memory":"memory", "interrupt":"interrupted"}[name]
                need(guard==expected, f"wrong guard {name}: {guard}")
                need(p.returncode==(0 if name=="normal" else 1),
                     f"incorrect wrapper exit {name}: {p.returncode}")
                if name=="normal":
                    need(actual==0, "normal child failed")
                # The signal-handling child can exit0; the wrapper must still
                # refuse the interrupted operation. Raw child rc remains known.
                results[name] = {"guard":guard,"child_exit":actual,"wrapper_exit":p.returncode}
            finally:
                if p.poll() is None:
                    p.terminate()
                    p.wait(timeout=10)
    print(json.dumps({"synthetic":True,"compiler_invoked":False,"controls":results},sort_keys=True))

if __name__ == "__main__":
    main()
