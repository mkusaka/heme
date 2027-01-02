"$here/layouts.sh" "$bir" "$PWD/bir-db" "" layouts > layouts.log 2>&1 || { tail -80 layouts.log; return 1; }
