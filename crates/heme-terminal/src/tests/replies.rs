//! The replies of terminals that `opentui_conformance_tests.blood` reads, each in the parts in which
//! it arrives. Two more in Blood are reports of the cursor's place, which nobody asks for here;
//! without the question they are Ctrl+F3.
pub const REPLIES: &[&[&[u8]]] = &[
    &[b"\x1bP>|kitty(0.40.1)\x1b\\"], // XTVERSION kitty
    &[b"\x1bP>|ghostty 1.1.3\x1b\\"], // XTVERSION ghostty
    &[b"\x1bP>|terminology 1.14.0\x1b\\"], // XTVERSION terminology
    &[b"\x1bP>|tmux 3.5a\x1b\\"], // XTVERSION tmux
    &[b"\x1b[1;1R\x1bP>|tmux 3.5a\x1b\\"], // XTVERSION after a cursor report in the same read
    &[b"\x1bP>|wezterm\x1b\\"], // XTVERSION with a name only
    &[b"\x1bP>|\x1b\\"], // empty XTVERSION
    &[b"\x1bP>|alacritty 0.13.0\x1b\\"], // XTVERSION alacritty
    &[b"\x1bP>|xterm.js(6.0.0)\x1b\\"], // XTVERSION xterm.js
    &[b"\x1bP>|foot 1.17.2\x1b\\"], // XTVERSION foot without parentheses
    &[b"\x1bP>|foot(1.2.0)\x1b\\"], // Sixel from XTVERSION foot(1.2.0)
    &[b"\x1bP>|foot(1.1.0)\x1b\\"], // Sixel from XTVERSION foot(1.1.0)
    &[b"\x1bP>|foot\x1b\\"], // Sixel from XTVERSION foot
    &[b"\x1bP>|foot(1.10.0)\x1b\\"], // Sixel from XTVERSION foot(1.10.0)
    &[b"\x1bP>|foot(1.2.3)\x1b\\"], // Sixel from XTVERSION foot(1.2.3)
    &[b"\x1bP>|foot(next)\x1b\\"], // Sixel from XTVERSION foot(next)
    &[b"\x1bP>|foot(1.2)\x1b\\"], // Sixel from XTVERSION foot(1.2)
    &[b"\x1bP>|foot(1.2.invalid)\x1b\\"], // Sixel from XTVERSION foot(1.2.invalid)
    &[b"\x1bP>|foot(1.2.0-rc1)\x1b\\"], // Sixel from XTVERSION foot(1.2.0-rc1)
    &[b"\x1bP>|foot(1.2.0-36-g7db8e06f)\x1b\\"], // Sixel from XTVERSION foot(1.2.0-36-g7db8e06f)
    &[b"\x1bP>|WezTerm 20200620-160318-e00b076c\x1b\\"], // Sixel from XTVERSION WezTerm 20200620-160318-e00b076c
    &[b"\x1bP>|WezTerm 20200619-000000-old\x1b\\"], // Sixel from XTVERSION WezTerm 20200619-000000-old
    &[b"\x1bP>|WezTerm nightly\x1b\\"], // Sixel from XTVERSION WezTerm nightly
    &[b"\x1bP>|WezTerm 20200620invalid\x1b\\"], // Sixel from XTVERSION WezTerm 20200620invalid
    &[b"\x1bP>|WezTerm 20201340-160318-abcdef12\x1b\\"], // Sixel from XTVERSION WezTerm 20201340-160318-abcdef12
    &[b"\x1bP>|WezTerm 20200620-256199-abcdef12\x1b\\"], // Sixel from XTVERSION WezTerm 20200620-256199-abcdef12
    &[b"\x1bP>|WezTerm 20200620-160318-invalid!\x1b\\"], // Sixel from XTVERSION WezTerm 20200620-160318-invalid!
    &[b"\x1bP>|WezTerm 20200620-160318-abcdef12-extra\x1b\\"], // Sixel from XTVERSION WezTerm 20200620-160318-abcdef12-extra
    &[b"\x1bP>|WezTerm 20200620-160318-abcdef12-\x1b\\"], // Sixel from XTVERSION WezTerm 20200620-160318-abcdef12-
    &[b"\x1bP>|WezTerm 20200620.160318.abcdef12.package\x1b\\"], // Sixel from XTVERSION WezTerm 20200620.160318.abcdef12.package
    &[b"\x1bP>|WezTerm 20200620_160318_abcdef12_package\x1b\\"], // Sixel from XTVERSION WezTerm 20200620_160318_abcdef12_package
    &[b"\x1bP>|notkitty(1.0)\x1b\\"], // XTVERSION names Kitty exactly
    &[b"\x1bP>|KITTY(0.47.2)\x1b\\"], // XTVERSION Kitty in capitals
    &[b"\x1bP>|ghostty-wrapper 1.3.1\x1b\\"], // XTVERSION names Ghostty exactly
    &[b"\x1bP>|libghostty\x1b\\"], // XTVERSION libghostty
    &[b"\x1bP>|Zellij 0.41.2\x1b\\"], // XTVERSION Zellij
    &[b"\x1bP>|Zellij(0.44.1)\x1b\\"], // XTVERSION Zellij in parentheses
    &[b"\x1bP>|ghostty 1.3.1\x1b\\"], // 24-bit color from XTVERSION ghostty 1.3.1
    &[b"\x1bP>|WezTerm 20260716-195552-76b606ec\x1b\\"], // 24-bit color from XTVERSION WezTerm 20260716-195552-76b606ec
    &[b"\x1bP>|foot(1.28.0)\x1b\\"], // 24-bit color from XTVERSION foot(1.28.0)
    &[b"\x1bP>|XTerm(411)\x1b\\"], // 24-bit color from XTVERSION XTerm(411)
    &[b"\x1bP>|tmux 3.8\x1b\\"], // 24-bit color from XTVERSION tmux 3.8
    &[b"\x1bP>|kitty(0.46.2)\x1b\\"], // notifications from XTVERSION kitty(0.46.2)
    &[b"\x1bP>|ghostty 1.3.1\x1b\\"], // notifications from XTVERSION ghostty 1.3.1
    &[b"\x1bP>|iTerm2 3.6.9\x1b\\"], // notifications from XTVERSION iTerm2 3.6.9
    &[b"\x1bP>|ConEmu 230724\x1b\\"], // notifications from XTVERSION ConEmu 230724
    &[b"\x1bP>|kitty(0.49.2)\x1b\\"], // text sizing from XTVERSION kitty(0.49.2) on the main screen
    &[b"\x1bP>|kitty(0.40.0)\x1b\\"], // text sizing from XTVERSION kitty(0.40.0) on the main screen
    &[b"\x1bP>|kitty(0.39.1)\x1b\\"], // text sizing from XTVERSION kitty(0.39.1) on the main screen
    &[b"\x1bP>|kitty(1.0.0)\x1b\\"], // text sizing from XTVERSION kitty(1.0.0) on the main screen
    &[b"\x1bP>|kitty(0.9.0)\x1b\\"], // text sizing from XTVERSION kitty(0.9.0) on the main screen
    &[b"\x1bP>|kitty(0.49.2)\x1b\\"], // text sizing from XTVERSION kitty(0.49.2) on the main screen, forced off
    &[b"\x1bP>|foot(1.28.0)\x1b\\"], // text sizing from XTVERSION foot(1.28.0) on the main screen
    &[b"\x1bP>|foot(1.21.0)\x1b\\"], // text sizing from XTVERSION foot(1.21.0) on the main screen
    &[b"\x1bP>|foot(1.20.2)\x1b\\"], // text sizing from XTVERSION foot(1.20.2) on the main screen
    &[b"\x1bP>|foot(1.28.0)\x1b\\"], // text sizing from XTVERSION foot(1.28.0) on the main screen, forced off
    &[b"\x1bP>|tmux 3.5a\x1b\\"], // text sizing from XTVERSION tmux 3.5a on the main screen
    &[b"\x1bP>|kitty(0.40.1)\x1b\\"], // XTVERSION replaces the environment identity
    &[b"\x1bP>|foot(\x1b\\"], // malformed XTVERSION keeps no environment version
    &[b"\x1bP>|kitty(0.40.1)\x1b\\"], // FORCE_HYPERLINK=0 wins over XTVERSION kitty
    &[b"\x1bP>|rex 0.0.1793047680-g2db882\x1b\\"], // XTVERSION rex
    &[b"\x1bP>|kitty(0.40.1)\x1b\\"], // XTVERSION kitty in a forwarded tmux environment
    &[b"\x1bP>|tmux 3.5a\x1b\\"], // width method from XTVERSION tmux 3.5a
    &[b"\x1bP>|tmux 3.6\x1b\\"], // width method from XTVERSION tmux 3.6
    &[b"\x1bP>|tmux 3.6a\x1b\\"], // width method from XTVERSION tmux 3.6a
    &[b"\x1bP>|tmux 3.6-rc\x1b\\"], // width method from XTVERSION tmux 3.6-rc
    &[b"\x1bP>|tmux 3.10\x1b\\"], // width method from XTVERSION tmux 3.10
    &[b"\x1bP>|tmux 4.0\x1b\\"], // width method from XTVERSION tmux 4.0
    &[b"\x1bP>|tmux next-3.8\x1b\\"], // width method from XTVERSION tmux next-3.8
    &[b"\x1bP>|tmux next-3.5\x1b\\"], // width method from XTVERSION tmux next-3.5
    &[b"\x1bP>|tmux 2.9\x1b\\"], // width method from XTVERSION tmux 2.9
    &[b"\x1bP>|tmux \x1b\\"], // width method from XTVERSION tmux (no version)
    &[b"\x1bP>|tmux openbsd-7.8\x1b\\"], // width method from XTVERSION tmux openbsd-7.8
    &[b"\x1bP>|tmux 3\x1b\\"], // width method from XTVERSION tmux 3
    &[b"\x1bP>|tmux 3.x\x1b\\"], // width method from XTVERSION tmux 3.x
    &[b"\x1bP>|tmux x.6\x1b\\"], // width method from XTVERSION tmux x.6
    &[b"\x1bP>|tmux 99999999999.1\x1b\\"], // width method from XTVERSION tmux 99999999999.1
    &[b"\x1b_Gi=31337;OK\x1b\\"], // Kitty graphics reply with the query id
    &[b"\x1b_Gi=313370;OK\x1b\\"], // Kitty graphics reply with another id
    &[b"\x1b_Gi=31337;OK\x1b\\"], // Kitty graphics reply inside tmux
    &[b"\x1b_Gi=31337;OK\x1b\\\x1bP>|tmux 3.5a\x1b\\"], // Kitty graphics reply, then XTVERSION tmux
    &[b"\x1bP>|unknown 1.0\x1b\\", b"\x1b_Gi=31337;OK\x1b\\", b"\x1bP>|another-unknown 2.0\x1b\\"], // Kitty graphics reply upgrades an unknown terminal
    &[b"\x1bP>|kitty(0.47.2)\x1b\\", b"\x1bP>|unknown 1.0\x1b\\"], // a new XTVERSION drops identity graphics
    &[b"\x1bP>|kitty(0.47.2)\x1b\\", b"\x1b_Gi=31337;OK\x1b\\"], // OPENTUI_GRAPHICS=0 ignores Kitty graphics
    &[b"\x1bP>|foot(1.20.2)\x1b\\", b"\x1b[?62;1;2;4;6c"], // OPENTUI_GRAPHICS=0 ignores Sixel
    &[b"\x1b[?1;2;4c"], // DA1 with Sixel
    &[b"\x1b[?62;22c\x1b[?62;1;2;4;6c"], // a later DA1 with Sixel
    &[b"\x1b[?62;14;40c"], // DA1 without Sixel
    &[b"\x1b[?1;2;4c"], // DA1 with Sixel inside tmux
    &[b"\x1b[?1;2c"], // DA1 without Sixel inside tmux
    &[b"\x1b[?1;2;4c\x1bP>|tmux 3.7b\x1b\\"], // DA1 with Sixel, then XTVERSION tmux, in one read
    &[b"\x1b[?1;2;4c", b"\x1bP>|tmux 3.7b\x1b\\"], // DA1 with Sixel, then XTVERSION tmux
    &[b"\x1bP>|tmux 3.7b\x1b\\", b"\x1b[?1;2;4c"], // XTVERSION tmux, then DA1 with Sixel
    &[b"\x1bP>|foot(1.1.0)\x1b\\", b"\x1b[?62;1;2;4;6c"], // DA1 upgrades an old foot to Sixel
    &[b"\x1bP>|tmux 3.5a\x1b\\", b"\x1b[?62;4c"], // tmux DA1 does not describe the Sixel endpoint
    &[b"\x1b[?0u"], // Kitty keyboard flags 0
    &[b"\x1b[?1u"], // Kitty keyboard flags 1
    &[b"\x1b[?1016;2$y"], // DECRPM 1016;2
    &[b"\x1b[?1016;1$y"], // DECRPM 1016;1
    &[b"\x1b[?2031;1$y"], // DECRPM 2031;1
    &[b"\x1b[?2031;2$y"], // DECRPM 2031;2
    &[b"\x1b[?2031;0$y"], // DECRPM 2031;0
    &[b"\x1b[?1004;0$y"], // DECRPM 1004;0
    &[b"\x1b[?2026;1$y"], // DECRPM 2026;1
    &[b"\x1b[?2026;2$y"], // DECRPM 2026;2
    &[b"\x1b[?2026;0$y"], // DECRPM 2026;0
    &[b"\x1b[?2004;0$y"], // DECRPM 2004;0
    &[b"\x1b[?1016;1$y\x1b[?2027;1$y\x1b[?2031;2$y\x1b[?1004;1$y\x1b[?2004;2$y\x1b[?2026;2$y\x1b[1;1R\x1b[1;1R\x1bP>|ghostty 1.1.3\x1b\\\x1b[?0u\x1b_Gi=1;OK\x1b\\\x1b[?62;22c"], // Ghostty startup replies in one read
    &[b"\x1bP>|tmux 3.7c\x1b\\"], // width method: tmux 3.5a environment, XTVERSION tmux 3.7c
    &[b"\x1bP>|tmux 3.5a\x1b\\"], // width method: tmux 3.7c environment, XTVERSION tmux 3.5a
    &[b"\x1b[?2027;0$y\x1bP>|tmux 3.7c\x1b\\"], // width method: DECRPM 2027 unknown, XTVERSION tmux 3.7c
    &[b"\x1b]0;tmux\x07\x1bP>|kitty(0.40.1)\x1b\\"], // width method: a title naming tmux, XTVERSION kitty
    &[b"\x1b[?2027;0$y"], // width method: Alacritty DECRPM 2027 unknown
    &[b"\x1b[?2027;0$y"], // width method: DECRPM 2027 unknown
    &[b"\x1b[?2027;0$y\x1bP>|XTerm(411)\x1b\\"], // width method: XTerm with DECRPM 2027 unknown
    &[b"\x1bP>|XTerm(411)\x1b\\"], // width method: XTVERSION XTerm
    &[b"\x1bP>|VTE(7800)\x1b\\"], // width method: XTVERSION VTE
    &[b"\x1bP>|xterm.js(5.5.0)\x1b\\"], // width method: xterm.js 5
    &[b"\x1b[?2027;2$y\x1bP>|xterm.js(7.0.0)\x1b\\"], // width method: xterm.js 7 with DECRPM 2027 reset
    &[b"\x1bP>|Zellij(4501)\x1b\\"], // width method: XTVERSION Zellij
    &[b"\x1b[?2027;4$y\x1bP>|foot(1.28.0)\x1b\\"], // width method: foot with DECRPM 2027 permanently reset
    &[b"\x1b[?2027;1$y\x1bP>|foot(1.28.0)\x1b\\"], // width method: foot with DECRPM 2027 set
    &[b"\x1b[?2027;0$y"], // width method: Ghostty environment in kitty, DECRPM 2027 unknown
    &[b"\x1b[?2027;0$y"], // width method: Ghostty environment, DECRPM 2027 unknown
    &[b"\x1b[?2027;0$y", b"\x1bP>|kitty(0.48.2)\x1b\\"], // width method: Ghostty environment, DECRPM 2027 unknown, XTVERSION kitty
    &[b"\x1b[?2027;2$y\x1bP>|WezTerm 20240203-110809-5046fc22\x1b\\"], // width method: Ghostty environment, XTVERSION WezTerm
    &[b"\x1b[?2027;2$y\x1bP>|ghostty 1.3.1\x1b\\"], // width method: XTVERSION Ghostty 1.3.1
    &[b"\x1b[?2027;2$y\x1bP>|ghostty 1.3.1\x1b\\"], // width method: XTVERSION Ghostty 1.3.1 with OPENTUI_FORCE_WCWIDTH
    &[b"\x1b[?2027;1$y\x1bP>|ghostty 1.3.1\x1b\\"], // width method: XTVERSION Ghostty 1.3.1 over SSH
    &[b"\x1b[?2027;1$y\x1bP>|ghostty 1.1.3\x1b\\"], // width method: XTVERSION Ghostty 1.1.3
    &[b"\x1b[?2027;2$y\x1bP>|libghostty\x1b\\"], // width method: XTVERSION libghostty
    &[b"\x1b[?2027;4$y\x1bP>|iTerm2 3.7.6\x1b\\"], // width method: iTerm2
    &[b"\x1b[?2027;3$y\x1bP>|WezTerm 20260716-195552-76b606ec\x1b\\"], // width method: WezTerm
    &[b"\x1b[?2027;3$y"], // width method: Windows Terminal, DECRPM 2027 permanently set
    &[b"\x1bP>|kitty(0.48.2)\x1b\\"], // width method: OPENTUI_FORCE_WCWIDTH over XTVERSION kitty
    &[b"\x1b[?2027;0$y"], // width method: OPENTUI_FORCE_UNICODE over DECRPM 2027 unknown
    &[b"\x1bP>|tmux 3.7c\x1b\\"], // width method: OPENTUI_FORCE_NOZWJ in tmux
    &[b"\x1bP>|tmux 3.8\x1b\\", b"\x1b[?2027;0$y"], // width method: OPENTUI_FORCE_WCWIDTH in tmux 3.8 over SSH
    &[b"\x1b[?2027;1$y\x1bP>|ghostty 1.3.1\x1b\\"], // width method: OPENTUI_FORCE_WCWIDTH, Ghostty over SSH
    &[b"\x1b[?2027;0$y"], // width method: OPENTUI_FORCE_UNICODE, Alacritty over SSH
    &[b"\x1b[?2027;0$y"], // width method: OPENTUI_FORCE_NOZWJ over SSH
    &[b"\x1bP>|tmux 3.8\x1b\\", b"\x1b[?2027;0$y"], // width method: tmux 3.8
    &[b"\x1b[?1;2c"], // width method: screen inside tmux 3.8
    &[b"\x1bP>|Zellij(4501)\x1b\\"], // width method: Zellij inside tmux 3.8
    &[b"\x1b[?2027;0$y\x1b[?6c"], // width method: Alacritty inside tmux 3.8
    &[b"\x1b[?2027;0$y\x1b[?1;2c"], // width method: urxvt inside tmux 3.8
    &[b"\x1bP>|tmux 3.8\x1b\\"], // width method: tmux 3.8 inside screen
    &[b"\x1bP>|tmux 3.8\x1b\\"], // width method: tmux 3.8 inside Zellij
    &[b"\x1b[?2027;2$y", b"\x1b[1;1R\x1b[2;2R\x1b[2;3R"], // width method: explicit widths with DECRPM 2027 reset
    &[b"\x1b[?2027;1$y", b"\x1b[1;1R\x1b[2;2R\x1b[2;3R"], // width method: explicit widths with DECRPM 2027 set
    &[b"\x1bP1+r4d73=2570312573\x1b\\"], // XTGETTCAP Ms
    &[b"\x1bP>|iTerm2 3.5.0\x1b\\", b"\x1bP0+r\x1b\\"], // XTGETTCAP all negative keeps the iTerm2 heuristics
    &[b"\x1bP>|kitty(0.40.1)\x1b\\", b"\x1bP0+r4D73\x1b\\"], // XTGETTCAP Ms negative keeps the kitty heuristics
    &[b"\x1bP1+r4d73\x1b\\", b"\x1bP1+r4d73=\x1b\\", b"\x1bP1+r4d73=abc\x1b\\", b"\x1bP1+r4d73=zz\x1b\\", b"\x1bP1+r544e=787465726d\x1b\\"], // malformed XTGETTCAP Ms
    &[b"\x1bP1+r524742=38\x1b\\"], // XTGETTCAP RGB
    &[b"\x1bP1+r5463\x1b\\"], // XTGETTCAP Tc
    &[b"\x1bP1+r4D73=1B5D35323B25703125733B257032257307\x1b\\", b"\x1bP1+r524742=382F382F38\x1b\\"], // XTGETTCAP Ms and RGB from WezTerm
    &[b"\x1bP1+r5463=31\x1b\\"], // XTGETTCAP Tc with a value
    &[b"\x1bP0+r524742\x1b\\", b"\x1bP0+r5463\x1b\\", b"\x1bP0+r\x1b\\"], // XTGETTCAP negative RGB and Tc
    &[b"\x1bP1+r524742=zz\x1b\\", b"\x1bP1+r524742=3\x1b\\", b"\x1bP1+r52474\x1b\\", b"\x1bP1+r5463524742\x1b\\", b"\x1bP2+r5463\x1b\\", b"\x1bP1+r524742=\x1b\\", b"\x1bP1+r5463=\x1b\\"], // malformed XTGETTCAP RGB and Tc
    &[b"\x1bP1+r524742\x1b\\"], // XTGETTCAP RGB without a value
    &[b"\x1bP>|alacritty 0.13.0\x1b\\\x1bP1+r5463\x1b\\\x1b[?6c"], // Alacritty XTVERSION, Tc and DA1 in one read
    &[b"\x1b[?62;22c"], // an inherited TERM_PROGRAM does not name the terminal
    &[b"\x1bP1+r524742=38\x1b\\", b"\x1bP>|kitty(0.40.1)\x1b\\"], // no reply counts for 24-bit color inside screen
    &[b"\x1bP1+r5463\x1b\\", b"\x1bP>|ghostty 1.3.1\x1b\\"], // no reply counts for 24-bit color behind a screen TERM
    &[b"\x1bP1+r5463\x1b\\"], // XTGETTCAP Tc in tmux with a screen TERM
    &[b"\x1bP>|tmux 3.4\x1b\\"], // XTVERSION tmux behind a screen TERM
    &[b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always:u=0,1,2\x1b\\"], // OSC 99 notification reply
    &[b"\x1b]99;i=other:p=?;p=title,body\x1b\\"], // OSC 99 reply for another identifier
    &[b"\x1b]1337;Capabilities=T2NoH\x1b\\"], // iTerm2 feature report with notifications
    &[b"\x1b]1337;Capabilities=T2H\x1b\\"], // iTerm2 feature report without notifications
    &[b"\x1b]1337;Capabilities=T2NoH\x1b\\"], // Zellij ignores an iTerm2 feature report
    &[b"\x1b]1337;Capabilities=T2NoH\x1b\\", b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always\x1b\\"], // Zellij takes an OSC 99 reply
    &[b"\x1bP>|Zellij(0.44.1)\x1b\\"], // XTVERSION Zellij in an inherited tmux environment
    &[b"\x1bP>|Zellij(0.44.1)\x1b\\", b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always\x1b\\"], // XTVERSION Zellij, then an OSC 99 reply
    &[b"\x1b[?62;4c", b"\x1bP>|XTerm(390)\x1b\\"], // DA1 with Sixel, then XTVERSION XTerm, in an inherited tmux environment
    &[b"\x1b]99;i=opentui-notifications:p=?;p=title,body:o=always\x1b\\"], // notifications turned off ignore an OSC 99 reply
    &[b"\x1b]7501;?\x1b\\"], // OSC 7501 ?
    &[b"\x1b]7501;?\x07"], // OSC 7501 ? ended by BEL
    &[b"\x1b]7501; ? : states=idle,working,done,blocked,error : kinds=permission,question,auth\x1b\\"], // OSC 7501 ? with spaced fields
    &[b"\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\"], // OSC 7501 ? with fields
    &[b"\x1b]7501;state=idle\x1b\\"], // OSC 7501 state report
    &[b"\x1b]7501;??\x1b\\"], // OSC 7501 ??
    &[b"\x1b]7501;\x1b\\"], // OSC 7501 empty
    &[b"\x1b]75010;?\x1b\\"], // OSC 75010 is not program status
    &[b"\x1b]99;?\x1b\\"], // OSC 99 query echo is not program status
    &[b"\x1b[7;11R\x1b[2;2R\x1b[2;3R"], // startup cursor report and both probe reports
    &[b"\x1b[7;11R\x1b[2;12R\x1b[2;8R"], // probe reports in the wrong columns
    &[b"\x1b[2;2R\x1b[2;2R\x1b[2;1R\x1b[2;1R"], // repeated reports that did not move
    &[b"\x1b[7;11R\x1b[2;2R\x1b[2;2R"], // foot probe reports (width only)
    &[b"\x1b[7;11R\x1b[2;2R\x1b[2;2R"], // OPENTUI_FORCE_EXPLICIT_WIDTH=0 sends no probe
    &[b"\x1b[7;11R\x1b[2;2R\x1b[2;2R"], // OPENTUI_FORCE_EXPLICIT_WIDTH=true
    &[b"\x1b[7;11R", b"\x1b[2;2R", b"\x1b[2;3R", b"\x1b[?62;4c"], // probe reports, then the sentinel DA1
    &[b"\x1b[7;11R\x1b[2;2R\x1b[2;3R\x1b[?62;4c"], // probe reports and the sentinel DA1 in one read
    &[b"\x1b[7;11R", b"\x1b[?62;4c", b"\x1b[2;2R", b"\x1b[2;3R"], // the sentinel DA1 ends the probe reports
    &[b"\x1b[7;11R", b"\x1b[2;2R", b"\x1b[2;3R", b"\x1b[?62;4c"], // probe reports, then the sentinel DA1, inside tmux
    &[b"\x1b[7;11R", b"\x1b[2;2R", b"\x1b[2;3R", b"\x1b[?62;4c"], // probe reports, then the sentinel DA1, inside screen
    &[b"\x1b]11;rgb:0000/0000/0000\x07"], // OSC 11 background reply
    &[b"\x1b]11;rgb:ffff/ffff/ffff\x1b\\"], // OSC 11 background reply ended by ST
    &[b"\x1b]10;rgb:ffff/ffff/ffff\x07"], // OSC 10 foreground reply
    &[b"\x1b]11;#1e1e1e\x07"], // OSC 11 background reply in #rrggbb
    &[b"\x1b[?2031;2$y", b"\x1b]10;rgb:ffff/ffff/ffff\x07\x1b]11;rgb:0000/0000/0000\x07"], // DECRPM 2031 and the OSC 10 and 11 replies
    &[b"\x1b[?997;1n"], // color scheme notice
    &[b"\x1b[4;800;1200t"], // pixel size reply
];
