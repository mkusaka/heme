#!/usr/bin/env python3
"""Exercise the actual candidate process-group guard with harmless children."""
from pathlib import Path
import json
import signal
import subprocess
import tempfile
import time


def require(ok,why):
    if not ok:raise RuntimeError(why)


def main():
    script=Path(__file__).with_name("run-origin-o2-selfbuild.sh").read_text()
    region=script[script.index('cd "$B2R_OUT/src"\n'):]
    results={}
    with tempfile.TemporaryDirectory(prefix="b2r-origin-guard-") as td:
        root=Path(td)
        for name in ("normal","memory","interrupt"):
            out=root/name;out.mkdir();(out/"src").mkdir();(out/"cache").mkdir()
            program=out/"test.sh"
            child=("exit 0" if name=="normal" else
                   'trap "exit 0" TERM; : > "$B2R_OUT/child-ready"; while :; do sleep 10; done')
            program.write_text(
                'set -euo pipefail\nexport B2R_OUT="$1"\nphase=load\n'
                'verify_src() { :; }\nstop_disk_kib=1\n'
                f'stop_ram_kib={2**62 if name=="memory" else 1}\n'
                'cmd=(/bin/bash -c "$2")\n'+region)
            p=subprocess.Popen(["/bin/bash",str(program),str(out),child],
                               stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
            try:
                if name=="interrupt":
                    until=time.monotonic()+8
                    while not (out/"child-ready").is_file():
                        require(p.poll() is None and time.monotonic()<until,"child not ready")
                        time.sleep(0.05)
                    p.send_signal(signal.SIGTERM)
                p.communicate(timeout=18)
                guard=(out/"load.guard").read_text().strip()
                actual=int((out/"load.exit").read_text())
                require(guard=={"normal":"","memory":"memory","interrupt":"interrupted"}[name],
                        "unexpected guard")
                require(p.returncode==(0 if name=="normal" else 1),"unexpected wrapper status")
                if name=="normal":require(actual==0,"normal child failed")
                results[name]={"guard":guard,"child_exit":actual,"wrapper_exit":p.returncode}
            finally:
                if p.poll() is None:p.terminate();p.wait(timeout=10)
    print(json.dumps({"synthetic":True,"compiler_invoked":False,"controls":results},sort_keys=True))


if __name__=="__main__":main()
