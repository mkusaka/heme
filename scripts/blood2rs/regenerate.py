"""Generate and patch packages in isolation, then stage reviewable changes."""
from concurrent.futures import ThreadPoolExecutor
import re
import shutil
import subprocess
import sys

import edits


def generate(root, work, env, name):
    scripts = root / 'scripts/blood2rs'
    job = work / name
    job.mkdir(parents=True)
    raw = job / 'raw'
    out = job / 'patched'
    settings = dict(env, B2R_WORK=str(job))
    result = {'package': name, 'issues': []}
    with (job / 'log').open('w') as log:
        def run(script, *args):
            return subprocess.run([sys.executable, scripts / script, *args], cwd=scripts,
                                  env=settings, stdin=subprocess.DEVNULL, stdout=log,
                                  stderr=subprocess.STDOUT).returncode == 0

        if not run('gen.py', name, raw):
            result['issues'].append('generation failed')
            return result
        for key in ('messages', 'omitted'):
            result[key] = len((raw / (key + '.txt')).read_text().strip().splitlines())
        if result['messages']:
            result['issues'].append(f"{result['messages']} translator diagnostics")
        shutil.copytree(raw, out)
        result['patched'] = run('edits.py', 'apply', name, out)
        if not result['patched']:
            result['issues'].append('formatting or patch failed')
    return result


def install(root, work, result):
    name = result['package']
    dest = root / 'crates' / edits.AT[name]
    out = work / name / 'patched'
    files = edits.files(str(out))  # excludes mods.rs, which has hand-maintained imports
    if not files:
        result['issues'].append('no generated Rust files')
        return
    # Source comments are the ownership boundary. Do not replace a crate root
    # or remove a stale file on the assumption that its name belongs to us.
    def source(path):
        with path.open() as f:
            return re.fullmatch(r'//! `.+\.blood`\.', f.readline().rstrip())

    old = {p.relative_to(dest).as_posix() for p in dest.rglob('*.rs') if source(p)}
    for f in sorted(old - set(files)):
        result['issues'].append(f'review stale source: {f}')
    for f in files:
        if (dest / f).exists() and f not in old:
            result['issues'].append(f'handwritten file collision: {f}')
    result['changed'] = [f for f in files if not (dest / f).exists()
                         or (dest / f).read_bytes() != (out / f).read_bytes()]
    if result['issues']:
        return
    for f in result['changed']:
        p = dest / f
        p.parent.mkdir(exist_ok=True, parents=True)
        shutil.copyfile(out / f, p)
    names = root / 'scripts/blood2rs/names' / (name + '.txt')
    used = (out / 'used.txt').read_text().splitlines()
    if not names.exists() or names.read_text().splitlines() != used:
        names.write_text(''.join(line + '\n' for line in used))
    if set(files) - old:
        result['issues'].append('new files: register modules in the crate root; compare patched/mods.rs')


def packages(root, work, env, names, jobs):
    # stage.py creates symlinks and derive.py writes expanded sources. Only
    # the content-addressed parser cache is shared between concurrent jobs.
    def task(name):
        return generate(root, work, env, name)

    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for result in pool.map(task, names):
            if result.get('patched'):
                install(root, work, result)
            yield result
