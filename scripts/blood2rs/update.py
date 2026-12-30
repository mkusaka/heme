"""Prepare a reviewable Blood update without modifying the caller's checkout."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

import edits
import regenerate

ROOT = Path(__file__).resolve().parents[2]
PIN = Path('conformance/upstream.toml')
HOSTS = ('linux-x86_64', 'linux-arm64', 'macos-arm64')
TAG = re.compile(r'v[0-9]+\.[0-9]+\.[0-9]+')


def output(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, text=True, stdin=subprocess.DEVNULL).strip()


def resolve_tag(refs, tag):
    ref = 'refs/tags/' + tag
    found = {}
    for line in refs.splitlines():
        oid, name = line.split()
        if name in found or not re.fullmatch('[a-f0-9]{40}', oid):
            raise ValueError('invalid tag lookup')
        found[name] = oid
    if ref not in found:
        raise ValueError(f'no release tag {tag}')
    return found.get(ref + '^{}', found[ref])


def sums(text, tag):
    result = {}
    for host in HOSTS:
        archive = f'blood-{tag[1:]}-{host}.tar.gz'
        values = [line.split()[0] for line in text.splitlines()
                  if len(line.split()) == 2 and line.split()[1].removeprefix('*') == archive]
        if len(values) != 1 or not re.fullmatch('[a-f0-9]{64}', values[0]):
            raise ValueError(f'expected exactly one SHA-256 for {archive}')
        result[host] = values[0]
    return result


def replace_field(text, key, value):
    updated, count = re.subn(rf'(?m)^{re.escape(key)} = "[^"]*"$', f'{key} = "{value}"', text)
    if count != 1:
        raise ValueError(f'expected exactly one {key} in pin section')
    return updated


def pin(path, tag):
    text = path.read_text()
    old = tomllib.loads(text)
    if tag == old['tag']:
        return old
    repo = old['repository']
    ref = 'refs/tags/' + tag
    oid = resolve_tag(output('git', 'ls-remote', '--tags', repo, ref, ref + '^{}'), tag)
    checks = sums(output('curl', '-fsSL', '--retry', '3', '--max-time', '90',
                         f'{repo}/releases/download/{tag}/SHA256SUMS.txt'), tag)
    for field, value in {'tag': tag, 'commit': oid, **checks}.items():
        text = replace_field(text, field, value)
    updated = tomllib.loads(text)
    if updated['toolchain'] != checks or updated['tool'] != old['tool']:
        raise ValueError('unexpected change in pin layout')
    path.write_text(text)
    return updated


def versions(path, tools, bin_dir):
    parts = path.read_text().split('[[tool]]')
    for i, tool in enumerate(tools, 1):
        name = tool['blood']
        line = output(bin_dir / name, '--version', cwd=bin_dir)
        match = re.fullmatch(re.escape(name) + r' ([0-9]+\.[0-9]+\.[0-9]+)', line)
        if not match or tomllib.loads(parts[i])['blood'] != name:
            raise ValueError(f'check --version output for {name}: {line!r}')
        parts[i] = replace_field(parts[i], 'version', match[1])
    path.write_text('[[tool]]'.join(parts))


def snapshot(root, dest):
    # Include local converter fixes and new tests, but not ignored build products.
    paths = subprocess.check_output(['git', 'ls-files', '-co', '--exclude-standard', '-z', '--',
                                     'Cargo.*', '.config', '.gitignore', 'scripts', 'conformance',
                                     'crates', 'libs', 'benchmarks', 'docs', '*.md', 'LICENSE'], cwd=root)
    dest.mkdir()
    for raw in paths.split(b'\0'):
        if not raw:
            continue
        name = Path(os.fsdecode(raw))
        src = root / name
        if src.is_symlink() or not src.resolve().is_relative_to(root):
            raise ValueError(f'cannot stage link: {name}')
        if src.is_file():
            (dest / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dest / name)
    fmt = output('git', 'rev-parse', '--show-object-format', cwd=root)
    output('git', 'init', '-q', '--object-format=' + fmt, cwd=dest)
    output('git', 'add', '-f', '.', cwd=dest)
    # Keep an immutable baseline even if a reviewer stages files later.
    tree = output('git', 'write-tree', cwd=dest)
    output('git', 'update-ref', 'refs/heme/snapshot', tree, cwd=dest)


class Update:
    def __init__(self, run, blood):
        self.run = run
        self.root = run / 'repo'
        self.blood = blood
        self.logs = run
        self.report = {'steps': {}, 'packages': [], 'issues': []}
        self.env = {k: v for k, v in os.environ.items() if not k.startswith('B2R_')}
        self.env.update(BLOOD_DIR=str(blood), HEME_BLOOD_BIN=str(blood / 'bin'), HEME_BLOOD_SOURCES='1',
                        B2R_WORK=str(run / 'work'), B2R_CACHE=str(run / 'cache'), B2R_JOBS='1',
                        CARGO_TARGET_DIR=str(self.root / 'target'), CARGO_TERM_COLOR='never')

    def step(self, name, *args):
        print(f'[{name}]', *args, flush=True)
        with (self.logs / f'{name}.log').open('w') as log:
            try:
                rc = subprocess.run(args, cwd=self.root, env=self.env, stdin=subprocess.DEVNULL,
                                    stdout=log, stderr=subprocess.STDOUT).returncode
            except FileNotFoundError as exc:
                print(exc, file=log)
                rc = 127
        self.report['steps'][name] = rc
        if rc:
            self.report['issues'].append(f'{name} failed: see {name}.log')
        return rc == 0

    def generate(self, names, jobs):
        for item in regenerate.packages(self.root, self.run / 'packages', self.env, names, jobs):
            self.report['packages'].append(item)
            name = item['package']
            print(name, item['issues'] or f"{len(item['changed'])} changed", flush=True)
            self.report['issues'].extend(f'{name}: {msg}' for msg in item['issues'])
        if set(names) == set(edits.AT):
            self.step('runtime', sys.executable, 'scripts/blood2rs/rt.py', 'check', self.run / 'runtime')

    def test_maps(self, tools):
        maps = self.logs / 'maps'
        maps.mkdir()
        self.report['unmatched_tests'] = {}
        for tool in tools:
            name = tool['binary']
            if not self.step('maps/' + name, sys.executable, 'scripts/blood2rs/testmap.py',
                             tool['source'], 'crates/' + tool['crate'] + '/src'):
                continue
            lines = (maps / (name + '.log')).read_text().splitlines()
            missing = [line.split(' ', 2)[2].removesuffix(' missing')
                       for line in lines if line.startswith('LOST ')]
            if missing:
                self.report['unmatched_tests'][name] = missing
                doc = (self.root / 'docs/tools' / (name + '.md')).read_text()
                for test in missing:
                    if test not in doc:
                        self.report['issues'].append(f'{name}: port or document missing test: {test}')

    def verify(self, stop, benchmark, tools):
        exe = self.root / 'target/release/heme-conformance'
        if not self.step('oracle-runner', 'cargo', 'build', '--release', '-p', 'heme-conformance'):
            return
        recorded = self.step('record', exe, '--record')
        if stop == 'record':
            return
        self.step('parser', sys.executable, 'scripts/blood2rs/tests/test_parser.py')
        self.step('properties', sys.executable, 'scripts/blood2rs/tests/run/test_prop.py')
        self.test_maps(tools)
        self.step('std-tests', sys.executable, 'scripts/blood2rs/std_tests.py', self.blood / 'src/std',
                  'crates/heme-rt', 'scripts/blood2rs/std-tests.tsv', '--cli', 'crates/heme-cli',
                  '--nextest', '.config/nextest.toml', '-o', self.logs / 'std-tests.md')
        self.step('fmt', 'cargo', 'fmt', '--all', '--check')
        self.step('clippy', 'cargo', 'clippy', '--workspace', '--all-targets', '--', '-D', 'warnings')
        self.step('tests', 'cargo', 'nextest', 'run', '--workspace', '--no-fail-fast')
        self.step('shear', 'cargo', 'shear')
        if self.step('release', 'cargo', 'build', '--release', '--workspace'):
            if recorded:
                self.step('golden', exe)
            live = self.step('live', exe, '--live')
            if benchmark and live and not self.report['issues']:
                self.step('bench', sys.executable, 'benchmarks/run.py', *[t['binary'] for t in tools],
                          '--runs', '30', '--rounds', '10', '--out', self.logs / 'bench.json')
            elif benchmark:
                self.report['issues'].append('benchmark skipped: resolve the review items first')

    def prepare(self, args):
        old = tomllib.loads((self.root / PIN).read_text())
        if args.resume:
            previous = json.loads((self.run / 'report.json').read_text())
            if (old['tag'] != args.tag or old['commit'] != previous.get('after')
                    or len(previous['packages']) != len(edits.AT)):
                raise ValueError('resume requires a complete generation pass for the same pin')
            self.report['verification_only'] = True
            print('Verification only. Original generation and manual review items remain in report.json.')
        new = pin(self.root / PIN, args.tag)
        self.report.update(tag=args.tag, before=old['commit'], after=new['commit'], stop=args.stop_after)
        if args.stop_after == 'pin':
            return
        src = self.blood / 'src'
        if (src / '.git').is_dir() and output('git', 'status', '--porcelain', cwd=src):
            raise ValueError(f'Blood sources not clean: {src}')
        if not self.step('blood', 'scripts/build-blood.sh', self.blood):
            return
        if output('git', 'status', '--porcelain', cwd=src):
            raise ValueError(f'Blood sources not clean: {src}')
        if args.resume:
            self.verify('verify', args.benchmark, new['tool'])
            return
        if old['commit'] != new['commit']:
            if self.step('base', 'git', '-C', src, 'fetch', '--depth=1', 'origin', old['commit']):
                self.step('upstream', 'git', '-C', src, 'diff', '--name-status', old['commit'], 'HEAD')
                manual = output('git', 'diff', '--name-status', old['commit'], 'HEAD', '--',
                                'pkg/bsqlite', 'pkg/git', 'std', cwd=src)
                (self.run / 'manual.log').write_text(manual + '\n')
                if manual:
                    self.report['issues'].append('review upstream changes outside full generation: manual.log')
        versions(self.root / PIN, new['tool'], self.blood / 'bin')
        self.generate(args.packages or list(edits.AT), args.jobs)
        if args.stop_after != 'generate':
            self.verify(args.stop_after, args.benchmark, new['tool'])

    def finish(self):
        output('git', 'add', '-N', '.', cwd=self.root)
        with (self.logs / 'update.patch').open('wb') as patch:
            subprocess.run(['git', 'diff', '--binary', '--no-ext-diff', 'refs/heme/snapshot', '--'],
                           cwd=self.root, stdout=patch, check=True)
        (self.logs / 'report.json').write_text(json.dumps(self.report, indent=2) + '\n')
        for issue in self.report['issues']:
            print('REVIEW:', issue, file=sys.stderr)
        print(f'Results: {self.logs}\nReview update.patch before applying. No working files changed.')
        return int(bool(self.report['issues']))


def main():
    parser = argparse.ArgumentParser(prog='./scripts/update-blood.sh', description=__doc__,
                                     epilog='Packages: ' + ', '.join(sorted(edits.AT)))
    parser.add_argument('tag', help='exact release tag, e.g. v0.0.28')
    parser.add_argument('--stop-after', choices=('pin', 'generate', 'record', 'verify'), default='verify')
    parser.add_argument('--packages', nargs='+', metavar='NAME', choices=sorted(edits.AT),
                        help='limit a generation-only trial')
    parser.add_argument('--jobs', type=int, default=2, help='parallel package translations')
    parser.add_argument('--resume', type=Path, metavar='RUN',
                        help='re-record and verify a manually repaired full candidate without regenerating it')
    parser.add_argument('--benchmark', action='store_true', help='also measure a successful full run')
    args = parser.parse_args()
    if not TAG.fullmatch(args.tag) or args.jobs < 1:
        parser.error('expected vMAJOR.MINOR.PATCH and positive --jobs')
    if args.packages and (args.stop_after != 'generate' or len(set(args.packages)) != len(args.packages)):
        parser.error('use --packages with --stop-after generate and unique package names')
    if args.benchmark and args.stop_after != 'verify':
        parser.error('--benchmark needs a full run')
    base = ROOT / 'target/blood-update' / args.tag
    base.mkdir(parents=True, exist_ok=True)
    if any(k in os.environ for k in ('GIT_DIR', 'GIT_WORK_TREE', 'GIT_INDEX_FILE')):
        parser.error('unset Git directory and index overrides before staging')
    if args.resume:
        run = args.resume.resolve()
        if (args.stop_after != 'verify' or run.parent != base.resolve() or not run.name.startswith('run-')
                or not (run / 'repo/.git').is_dir() or not (run / 'report.json').is_file()):
            parser.error('expected a previous full RUN directory for this tag')
    else:
        run = Path(tempfile.mkdtemp(prefix='run-', dir=base))
    print(f'Staging in {run}', flush=True)
    update = Update(run, base / 'blood')
    if args.resume:
        update.logs = Path(tempfile.mkdtemp(prefix='verify-', dir=run))
    else:
        snapshot(ROOT, update.root)
    try:
        update.prepare(args)
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        update.report['issues'].append(str(exc))
    return update.finish()


if __name__ == '__main__':
    sys.exit(main())
