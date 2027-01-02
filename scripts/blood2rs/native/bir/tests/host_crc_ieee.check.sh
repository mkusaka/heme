# The checksum must equal the known value, not just agree with the native process.
if [[ $rs_rc != 52 ]]; then
    echo "IEEE CRC fixture expected exit 52, got $rs_rc" >&2
    return 1
fi
if [[ -s rs.out || -s rs.err ]]; then
    echo 'IEEE CRC fixture unexpectedly wrote to stdout or stderr' >&2
    return 1
fi

case ${BLOOD_BIR_EXPECT_IEEE_CRC:-} in
    '') return 0 ;;
    Arm|Software|X86) ;;
    *) echo 'BLOOD_BIR_EXPECT_IEEE_CRC must be Arm, Software, or X86' >&2; return 1 ;;
esac

# Optional profile check in addition to the differential result. The expected
# mode is selected by the caller; it is not inferred from the target triple.
awk -v want="$BLOOD_BIR_EXPECT_IEEE_CRC" '
    /rt::checksum::ieee_crc32\(/ {
        if ($0 ~ ("IeeeCrcMode::" want "([[:space:]}),]|$)")) good++
        else bad++
    }
    END { exit !(good && !bad) }
' rust/*.rs || { echo "expected only $BLOOD_BIR_EXPECT_IEEE_CRC IEEE CRC calls" >&2; return 1; }
