#!/bin/sh
# Only asks Blood whether it accepts the cases.
cd "$(dirname "$0")" && python3 -c "
import run,os,time
os.makedirs('out',exist_ok=True); run.mkint.main(); run.blood(run.names()); print('ok')"
