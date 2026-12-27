"""run.py: a view may outlive a change of its owner only where the converter finds that the change leaves the list alone."""
import os, sys
H = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(os.path.dirname(H)))
import b2r
b2r.CONF = b2r.Conf('views', H + '/src', 'views')
w = b2r.World()
(f,) = w.pkg
e = b2r.Emit(w, f)
e.msgs = []
c = e.file_out()
bad = [i.name for i in w.pkg[f][0] if i.k == 'fn' and i.name.startswith('bad_')]
said = [m for m in e.msgs if 'a view of' in m]
stopped = [n for n in bad if 'todo_view!' in c.split('fn ' + n + '(')[1].split('\nfn ')[0].split('\npub fn ')[0]]
good = c.split('fn good(')[1].split('\npub')[0]
print('\n'.join(said))
assert stopped == bad and len(said) == len(bad), (bad, stopped)
assert 'rt::held' in good and 'todo_view' not in good, good
print('ok:', len(bad), 'stopped')
