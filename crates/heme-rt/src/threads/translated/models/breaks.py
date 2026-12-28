"""breaks.py [N]: lists the mistakes, or puts mistake N into the sources of this directory's parent. The models have to notice each of them.
Take it out again with `git checkout`."""
import os, re, sys

DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + '/'
O = 'rt::sync::Ordering::'
P = 'pool.rs'


def change(file, function, old, new, nth=0):
    """Replaces code in one function, however rustfmt has laid it out. `nth` counts from 0, or from the end when it is negative."""
    def make():
        s = open(DIR + file, encoding='utf-8').read()
        i = re.search(r'fn ' + function + r'[<(]', s).start()
        j = s.find('\n}\n', i)
        words = re.findall(r'\w+|[^\w\s]', old)
        found = list(re.compile(r'\s*'.join((r',?\s*' if w in ')' else '') + re.escape(w) for w in words)).finditer(s, i, j))
        if not found:
            sys.exit(f'{file}: {function} has no `{old}`')
        m = found[nth]
        return s[:m.start()] + new + s[m.end():]
    return file, make


MISTAKES = [
    ('a pop does not order its look at the other end',change(P,'pool_pop_run_on','os::fence('+O+'SeqCst);','')),
    ('a pop takes a job without its stamp',change(P,'pool_pop_run_on','dq_claim_stamp(st_a, st)','true')),
    ('a thief takes a job without its stamp',change(P,'pool_steal_from_matching_on','!dq_claim_stamp(st_a, st)','false')),
    ('the words of a slot are read without the order that its stamp gives',change(P,'dq_read_stamped','Acquire','Relaxed')),
    ('a joiner takes a job without its stamp',change(P,'pool_claim_interior_from','!dq_claim_stamp(st_a, st)','false')),
    ('the injector gives a job twice',change(P,'pool_inj_take_locked_on','pool_st(s.word(JOB_CODE), 0);','')),
    ('who goes to sleep does not look once more',change(P,'pool_park_inner_on','let did_park: bool = !over && !work && !widened;','let did_park: bool = true;')),
    ('who goes to sleep looks before it says so',change(P,'pool_park_inner_on','os::fence('+O+'SeqCst);','')),
    ('the end of a job does not wake a carrier',change(P,'pool_done_wake_filtered','pool_wake_at(page, slot);','')),
    ('the end of a job does not wake a thread from outside',change(P,'pool_done_wake_filtered','pool_wake_ext_if_waiting(page);','')),
    ('a job counts down before it is done',change(P,'pool_done_at','let prev: u64 = live_done(live);\nif !page.is_none() {\npool_done_wake_filtered(page, prev, 0, 0);\n}','if !page.is_none() {\npool_done_wake_filtered(page, 0, 0, 0);\n}\nlive_done(live);')),
    ('a thread from outside does not look once more',change(P,'pool_park_ext_on','if !over && !work && !widened {','if true {')),
    ('a fork wakes nobody',change(P,'pool_fork_with','pool_wake_or_spawn_on(page, tag, false);','')),
    ('a thread that blocks keeps its token',change(P,'pool_block_hint','let _ = pool_p_give(page, me);','')),
    ('a token that is given back wakes nobody',change(P,'pool_block_hint','pool_p_handoff(page);','',-1)),
    ('the end of a blocking job wakes nobody',change('blocking.rs','blocking_done_at','blocking_wake_waiters_at(page);','')),
    ('who waits for a blocking job sleeps on what it has not checked',change('blocking.rs','blocking_wait','.r32(), seq, None, 0)','.r32(), page.w32(BLK_DONE_WAKE_OFF).load('+O+'SeqCst), None, 0)')),
    ('a fire does not say that it still needs the node',change('scopes.rs','cancel_hub_detach_tree','wn.firing_a.r32().store(1, '+O+'Relaxed);','')),
    ('who leaves does not wait for the wake',change('scopes.rs','cancel_wait_detach','cancel_wait_drain(wn.firing_a);','')),
    ('a cancel wakes nobody',change('scopes.rs','cancel_wait_wake_native_chain','os::wake_all(wn.futex_u32_addr.r32());','')),
    ('who waits does not look again under the lock',change('scopes.rs','cancel_wait_link','ha.fired_a.r32().load('+O+'Acquire) != 0 || det_is_cancelled(tok)','false')),
    ('a scope is not on the list of the one around it',change('scopes.rs','cancel_hub_ensure_linked','pa.children_a.r64().store(hub_a.addr(), '+O+'Release);','')),
    ('a scope closes without the lock of its parent',change('scopes.rs','cancel_hub_unlink_parent_with','mutex_lock_at(pa.lock_a.r32(), pa.owner_a.r64());','')),
    ('the word of a waiter does not change with the wake',change('scopes.rs','cancel_wait_wake_native_chain','let _ = wn.futex_u32_addr.r32().fetch_add(1, '+O+'SeqCst);','')),
]

if len(sys.argv) < 2:
    for n, (what, (file, make)) in enumerate(MISTAKES):
        make()
        print(n, file, what)
else:
    file, make = MISTAKES[int(sys.argv[1])][1]
    text = make()
    open(DIR + file, 'w', encoding='utf-8').write(text)
