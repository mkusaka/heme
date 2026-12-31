"""Bridge an explicit, original call to a canonical NamespacePlan binding.

This is an opt-in proof consumer, not a resolver. A call's source range and
a reference's *target declaration* range have different meanings. Only the
same hash-pinned compiler report used by strict CheckedFacts may supply its
typed-slot references. No leaf lookup, generated-target guessing, or dynamic
dispatch/ownership decisions follow from these receipts.
"""
from collections import Counter, defaultdict
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
from types import MappingProxyType

import bparse
from namespace_plan import Anchor, CheckedBinding, Context, Key, NamespacePlan, PlanError, Unit, path
from checked_facts import (CheckedFacts, FactsError, index_value, relative_file,
    span, snapshot_source_nodes, unchanged_source_node, workspace_digest)
from sibling_private import ScopeError, SiblingPrivateProof, UserPackageScope


@dataclass(frozen=True)
class ReportInput:
    file: Path
    sha256: str


@dataclass(frozen=True)
class TargetReference:
    source_file: str   # report containing the use, NOT the target file
    caller: str
    slot: int | None
    name: str
    kind: str
    provenance: str
    status: str
    file: str | None
    start: int | None
    end: int | None


@dataclass(frozen=True)
class CallReceipt:
    source: Anchor
    caller: str
    body: str
    expr_id: int
    op: int
    slot: int
    callee_kind: str
    callee: str
    definition: str
    member: int | None
    result_ty: str
    report_sha256: str
    reference: TargetReference
    # The exact parser declaration used to prove the native target item
    # anchor; for a trait call this is the owner, not its selected method.
    definition_anchor: Anchor
    binding: CheckedBinding
    target: Key
    sibling_private: SiblingPrivateProof | None = None


@dataclass(frozen=True)
class BindingResult:
    status: str
    receipt: CallReceipt | None = None

    @property
    def resolved(self):
        return self.receipt is not None


def _file_digest(path_):
    h = sha256()
    with Path(path_).open('rb') as handle:
        while chunk := handle.read(1024 * 1024):
            h.update(chunk)
    return h.hexdigest()


def _load_report(spec):
    # Parse the exact bytes that were hashed, not a second read of a path.
    raw = Path(spec.file).read_bytes()
    if sha256(raw).hexdigest() != spec.sha256:
        raise FactsError('canonical binding report digest mismatch')

    def unique(fields):
        result = {}
        for k, v in fields:
            if k in result:
                raise FactsError('duplicate member in canonical binding report')
            result[k] = v
        return result

    def nonfinite(_):
        raise FactsError('nonfinite number in canonical binding report')

    try:
        return json.loads(raw, object_pairs_hook=unique, parse_constant=nonfinite)
    except (UnicodeError, ValueError) as exc:
        raise FactsError('invalid canonical binding report JSON') from exc


def _nodes(value):
    if isinstance(value, bparse.N):
        yield value
        for v in vars(value).values():
            yield from _nodes(v)
    elif isinstance(value, bparse.Attr):
        yield from _nodes(vars(value))
    elif isinstance(value, (tuple, list, dict)):
        for v in value.values() if isinstance(value, dict) else value:
            yield from _nodes(v)


def _same(a, b):
    if type(a) is not type(b):
        return False
    if isinstance(a, bparse.N):
        return _same(vars(a), vars(b))
    if isinstance(a, bparse.Attr):
        return tuple(a) == tuple(b) and _same(vars(a), vars(b))
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(_same(v, b[k]) for k, v in a.items())
    if isinstance(a, (list, tuple)):
        return len(a) == len(b) and all(_same(v, w) for v, w in zip(a, b))
    return a == b


def _trivia_prefix(data, lo, start):
    try:
        return all(t.k == 'eof' for t in bparse.lex(data[lo:start].decode('utf-8')))
    except (UnicodeError, bparse.SyntaxErr):
        return False


def _native_contains(anchor, file, start, end, data):
    # The native query item text may include leading docs. It must have
    # the same END and no extra nontrivia before the original declaration.
    return (anchor.file == file and type(start) is int and type(end) is int
            and 0 <= start <= anchor.start < anchor.end == end <= len(data)
            and _trivia_prefix(data, start, anchor.start))


def _written_member(node):
    # A spelling alone never finds a declaration; it is only a consistency
    # check AFTER the compiler has identified a canonical target. Reject
    # implicit conversions/calls or aliases not proved by this bounded rule.
    f = getattr(node, 'f', None)
    while isinstance(f, bparse.N) and f.k == 'paren':
        f = f.e
    if not isinstance(f, bparse.N) or f.k not in ('name','dot'):
        return None
    written = f.v if f.k == 'name' else f.name
    try:
        return path(written)
    except PlanError:
        return None


def _anchor(file, start, end, data):
    span(data, start, end)
    return Anchor(file, start, end, sha256(data).hexdigest(),
                  data[:start].count(b'\n') + 1)


# Provenances in pinned semantic_project; only typed_slot is a call witness.
_PROVENANCE = frozenset({'typed_slot', 'contract_slot', 'types_walk', 'witness_impl', 'folded'})
_PHASE_FIELDS = ('caller', 'body', 'expr_id', 'op', 'kind', 'ty', 'callee',
                 'callee_kind', 'definition', 'slot', 'trait_name', 'member')


class NamespaceBindings:
    """Load one pinned report set, its original ASTs and immutable binding plan.

    report_inputs maps original root-relative source file -> ReportInput.
    The expected report SHA256 values must come from the already trusted
    compiler-export manifest, NOT be synthesized from arbitrary JSON.
    patch_file and exporter_file are actual pinned adapter/compiler bytes.
    items is the emitter-keyed *original* strict AST inventory; no rewritten
    or synthetic items may establish source identity. The returned .facts
    is the same strict CheckedFacts instance used for initial call validation.

    .bind_call returns a receipt or a reason for refusal. It is a call-target
    identity receipt only: a trait slot is not a resolved implementation
    dispatch, nor is a call receipt permission to insert Rust moves or a
    guessed standard-library implementation.
    """

    @classmethod
    def from_paths(cls, plan, root, source_paths, pin, report_inputs, *,
                   items, patch_file, exporter_file, allow_user_sibling_private=False):
        return cls(plan, root, source_paths, pin, report_inputs, items=items,
                   patch_file=patch_file, exporter_file=exporter_file,
                   allow_user_sibling_private=allow_user_sibling_private)

    def __init__(self, plan, root, source_paths, pin, report_inputs, *,
                 items, patch_file, exporter_file, allow_user_sibling_private=False):
        if not isinstance(plan, NamespacePlan) or not report_inputs:
            raise PlanError('a canonical plan and pinned original reports are required')
        if type(allow_user_sibling_private) is not bool:
            raise PlanError('explicit boolean sibling-private opt-in required')
        self._allow_sibling_private = allow_user_sibling_private
        self._scope_checked = False
        self._user_scope = None
        self.plan = plan
        self.root = Path(root).resolve(strict=True)
        self.paths = MappingProxyType(dict(source_paths))
        self._sources = {}
        self._source_nodes = {}
        self._calls = {}
        self._node_keys = {}
        self._call_owners = {}
        self._pristine_items = {}
        self._original_decls = {}
        reports = {}
        report_shas = {}
        reverse = {v: k for k, v in self.paths.items()}
        if len(reverse) != len(self.paths):
            raise PlanError('ambiguous emitter source paths')

        for file, spec in sorted(report_inputs.items()):
            relative_file(file)
            if not isinstance(spec, ReportInput):
                raise PlanError('an expected report digest is required')
            report = _load_report(spec)
            if type(report) is not dict or report.get('source_file') != file:
                raise FactsError('canonical binding report file mismatch')
            if file not in reverse or file not in plan.files:
                raise PlanError('report source absent from namespace plan')
            data = self._read_source(file)
            if data is None or sha256(data).hexdigest() != plan.files[file]:
                raise FactsError('namespace plan source bytes differ from checked workspace')
            # Independently verify that the supplied ASTs are not merely nodes
            # carrying plausible numeric locations (e.g. copied default args).
            emitter_file = reverse[file]
            original = items.get(emitter_file)
            pristine, _ = bparse.parse_src(data.decode('utf-8'), strict=True)
            if not isinstance(original, (tuple, list)) or not _same(list(original), pristine):
                raise FactsError('canonical binding requires original strict parser ASTs')
            self._source_nodes[emitter_file] = snapshot_source_nodes(original, _nodes)
            self._pristine_items.update(zip(original, pristine))
            self._decl_index(file, data, pristine)
            for n in _nodes(original):
                # A single source AST object must not be adopted by two files.
                previous = self._node_keys.setdefault(n, emitter_file)
                if previous != emitter_file:
                    raise FactsError('ambiguous original node owner')
            reports[file] = report
            report_shas[file] = spec.sha256

        self.facts = CheckedFacts(self.root, self.paths, pin, list(reports.values()),
            strict=True, patch_sha=_file_digest(patch_file),
            exporter_sha=_file_digest(exporter_file), source_nodes=self._source_nodes)
        self.report_sha256 = MappingProxyType(report_shas)
        self.workspace_sha256 = self.facts.context_sha

        # Build one index on exact declaration ends, not on identifier tails.
        self._targets = defaultdict(list)
        for symbol in plan.symbols.values():
            a = symbol.declaration.anchor
            self._targets[(a.file, a.end)].append(symbol)

        for file, report in reports.items():
            refs = self._reference_index(file, report)
            emitter_file = reverse[file]
            explicit = Counter(bparse.fact_span(n) for n in _nodes(items[emitter_file])
                               if n.k == 'call')
            for item in items[emitter_file]:
                caller, ctx = self._caller(file, item, report)
                for n in _nodes(item):
                    if n.k != 'call':
                        continue
                    if n in self._call_owners or explicit[bparse.fact_span(n)] != 1:
                        self._calls[n] = BindingResult('ambiguous_source_node_owner')
                    elif ctx is None:
                        self._calls[n] = BindingResult('caller_declaration_unproven')
                    else:
                        self._calls[n] = self._resolve_call(emitter_file, n, item, caller, ctx, refs)
                    self._call_owners[n] = item, caller
        # Guard the initial read against a workspace changing while reports or
        # referenced declarations are loaded. Receipts thereafter refer to
        # this immutable AST/source snapshot, not to future filesystem state.
        if workspace_digest(self.root) != self.workspace_sha256:
            raise FactsError('checked workspace changed while binding references')
        # Proof validation is not code generation or a used emitter hint.
        self.facts.reset_usage()

    def _read_source(self, file):
        relative_file(file)
        if any(p in ('.git','.blood','__pycache__') for p in Path(file).parts[:-1]):
            raise FactsError('reference source is outside the hashed workspace inventory')
        if file in self._sources:
            return self._sources[file]
        target = self.root
        for part in Path(file).parts:
            target = target / part
            if target.is_symlink():
                raise FactsError('symlinked reference source')
        if not target.is_file():
            return None
        if not target.resolve(strict=True).is_relative_to(self.root):
            raise FactsError('reference source escaped checked root')
        data = target.read_bytes()
        try:
            data.decode('utf-8')
        except UnicodeError as exc:
            raise FactsError('non-UTF-8 reference source') from exc
        self._sources[file] = data
        return data

    def _decl_index(self, file, data, pristine=None):
        if file not in self._original_decls:
            result = {}
            try:
                unit = (Unit.from_items(file,data,pristine) if pristine is not None
                        else Unit.parse(file,data))
                def add(decl):
                    result[decl.anchor.location] = decl
                    for member in decl.members:
                        add(member)
                for d in unit.decls:
                    add(d)
            except (bparse.SyntaxErr, PlanError):
                # A not-yet-supported target declaration cannot establish an
                # original name/visibility proof by its offsets alone.
                result = {}
            self._original_decls[file] = result
        return self._original_decls[file]

    def _original_declaration(self, symbol):
        anchor = symbol.declaration.anchor
        data = self._read_source(anchor.file)
        if data is None or sha256(data).hexdigest() != anchor.source_sha256:
            return False
        # Verify the declaration's original shape, visibility and ordered
        # members independently of numeric spans or a plan-supplied digest.
        # Package-default namespaces not represented in the source need an
        # additional verified namespace producer; don't guess one here.
        return self._decl_index(anchor.file,data).get(anchor.location) == symbol.declaration

    def _reference_index(self, file, report):
        index = defaultdict(list)
        rows = report.get('references')
        if type(rows) is not list:
            raise FactsError('missing canonical reference rows')
        for row in rows:
            if type(row) is not dict:
                raise FactsError('malformed canonical reference row')
            caller, name, kind = (row.get(k) for k in ('caller', 'name', 'kind'))
            provenance, slot, status = (row.get(k) for k in ('provenance', 'slot', 'status'))
            target, start, end = (row.get(k) for k in ('file', 'start', 'end'))
            if (not all(isinstance(v, str) and v for v in (caller, name, kind))
                or not isinstance(provenance,str) or provenance not in _PROVENANCE
                or (not index_value(slot) if provenance.endswith('_slot') else slot is not None)):
                raise FactsError('invalid canonical reference caller/slot')
            if status == 'item_anchor':
                relative_file(target)
                data = self._read_source(target)
                # The reader may expose a known but unstaged dependency; it
                # remains unresolved. Do not use an absent file's numeric range.
                if data is not None:
                    span(data, start, end)
                elif not (index_value(start) and index_value(end) and start < end):
                    raise FactsError('invalid unavailable reference range')
            elif status == 'location_unavailable':
                if (target, start, end) != (None, None, None):
                    raise FactsError('unavailable reference has a target location')
            else:
                raise FactsError('unknown canonical reference status')
            r = TargetReference(file, caller, slot, name, kind, provenance,
                                status, target, start, end)
            if provenance == 'typed_slot':
                # Slot numbers are caller-local, not global, and never select
                # a different report's reference with the same spelling.
                index[caller, slot].append(r)
        return index

    def _caller(self, file, item, report):
        if item.k not in ('fn', 'const', 'test'):
            return None, None  # associated/impl bodies need a separate rule
        data = self._sources[file]
        a = _anchor(file, item.start, item.end, data)
        if item.k == 'test':
            lexical = path(item.ns) if item.ns else ''
            if lexical not in self.plan.file_namespaces[file]:
                return None, None
            caller = '.'.join(x for x in (lexical, item.name) if x)
            ctx = Context(file, lexical)
        else:
            s = self.plan.by_decl(file, item.start, item.end)
            if (s is None or s.declaration.anchor != a or s.declaration.kind != item.k
                or not self._original_declaration(s)):
                return None, None
            caller = s.key.full
            ctx = self.plan.context(s.key)
        # Only the exact canonical compiler declaration of this caller's CFG
        # can establish a source body. No guessed test/impl names are accepted.
        decls = report.get('declarations')
        if type(decls) is not list:
            raise FactsError('missing canonical source declaration rows')
        for phase in ('typed', 'checked'):
            rows = [r for r in decls if type(r) is dict and r.get('caller') == caller
                and r.get('phase') == phase and r.get('body') == caller + '#cfg']
            if len(rows) != 1:
                return caller, None
            r = rows[0]
            if r.get('kind') != item.k or r.get('file') != file or not _native_contains(
                    a, file, r.get('start'), r.get('end'), data):
                return caller, None
        return caller, ctx

    def _user_sibling_proof(self, node, ctx, target):
        if not self._allow_sibling_private:
            return None
        f=getattr(node,'f',None)
        while isinstance(f,bparse.N) and f.k=='paren':
            f=f.e
        if not isinstance(f,bparse.N) or f.k!='name' or not isinstance(f.v,str):
            return None
        if not self._scope_checked:
            try:
                self._user_scope=UserPackageScope(self._read_source,self.workspace_sha256)
            except ScopeError:
                self._user_scope=None
            self._scope_checked=True
        if self._user_scope is None:
            return None
        proof=self._user_scope.prove(ctx,self.plan.files[ctx.file],target,f.v)
        if proof is not None and any(
            k!=target.key and k.space==target.key.space and k.full==target.key.full
            and k.private_file and self._user_scope.owner_root(k.private_file)==proof.package.root
            for k in self.plan.symbols):
            # The bounded rule does not adjudicate another private owner or
            # a file-only companion in the same canonical namespace.
            return None
        return proof

    def _resolve_call(self, emitter_file, node, item, caller, ctx, refs):
        file = self.paths[emitter_file]
        if (not isinstance(node, bparse.N) or node.k != 'call'
            or not (item.start <= node.start < node.end <= item.end)):
            return BindingResult('source_call_unproven')
        try:
            choice = self.facts.choose(emitter_file, node, caller)
        except FactsError:
            return BindingResult('ambiguous_checked_choice')
        if choice is None:
            return BindingResult('missing_checked_choice')

        # Exactly one typed call and its exact checked counterpart. Separate
        # operations or expression identities sharing a span are not interchangeable.
        calls = [r for r in self.facts.records[choice.key] if r['caller'] == caller
                 and r.get('kind') in ('call', 'intrinsic')]
        if len(calls) != 2 or any(r['status'] != 'exact' for r in calls):
            return BindingResult('call_identity_not_unique')
        typed = [r for r in calls if r['phase'] == 'typed']
        checked = [r for r in calls if r['phase'] == 'checked']
        if len(typed) != 1 or len(checked) != 1:
            return BindingResult('call_phase_unproven')
        a, b = typed[0], checked[0]
        if any(a.get(k) != b.get(k) for k in _PHASE_FIELDS):
            return BindingResult('typed_checked_call_disagree')
        if (a['kind'] != 'call' or a.get('callee_kind') not in ('slot', 'trait_op')):
            return BindingResult('unsupported_callee_kind')
        if (a.get('body') != caller + '#cfg' or not index_value(a.get('expr_id'))
                or not index_value(a.get('op')) or not index_value(a.get('slot'))):
            return BindingResult('missing_cfg_call_identity')
        callee, definition = a.get('callee'), a.get('definition')
        try:
            canonical = path(callee) == callee and path(definition) == definition
        except PlanError:
            canonical = False
        if not canonical or choice.callee != callee or choice.intrinsic is not None:
            return BindingResult('missing_canonical_callee')
        if _written_member(node) != callee.rsplit('.', 1)[-1]:
            return BindingResult('explicit_callee_spelling_unproven')

        # The explicit call has the materialized source expression identity
        # emitted by the checker as well as the lowered graph operation.
        values = [r for r in choice.rows if r.get('kind') == 'expression_value'
                  and r['phase'] == 'typed']
        if (len(values) != 1 or values[0].get('expr_id') != a['expr_id']
            or values[0].get('body') != a['body'] or values[0].get('ty') != a['ty']):
            return BindingResult('explicit_source_expression_unproven')

        # Legacy direct-call rows are supplemental; any contradiction blocks
        # the route, but no absent v1 row is invented for trait operations.
        try:
            legacy = self.facts.direct_call(choice, caller)
        except FactsError:
            return BindingResult('legacy_call_conflict')
        if legacy is not None and (legacy.get('op') != a['op'] or legacy.get('result') != a['ty']):
            return BindingResult('legacy_call_conflict')

        candidates = refs.get((caller, a['slot']), ())
        if len(candidates) != 1:
            return BindingResult('typed_slot_reference_not_unique')
        r = candidates[0]
        trait = a['callee_kind'] == 'trait_op'
        if (r.name != definition or r.kind != ('trait' if trait else 'fn')
            or (not trait and (callee != definition or a.get('member') is not None))
            or (trait and a.get('trait_name') != definition)):
            return BindingResult('typed_slot_reference_mismatch')
        if r.status != 'item_anchor':
            return BindingResult('target_anchor_unavailable')
        data = self._sources.get(r.file)
        if data is None or r.file not in self.plan.files:
            return BindingResult('target_outside_plan')
        if sha256(data).hexdigest() != self.plan.files[r.file]:
            return BindingResult('target_source_digest_mismatch')
        spaces = {'trait'} if trait else {'value', 'method'}
        matches = []
        for s in self._targets[(r.file, r.end)]:
            anchor = s.declaration.anchor
            if (s.key.full == definition and s.key.space in spaces and
                s.declaration.kind == r.kind and anchor.source_sha256 == self.plan.files[r.file]
                and _native_contains(anchor, r.file, r.start, r.end, data)):
                matches.append(s)
        if len(matches) != 1:
            return BindingResult('target_declaration_anchor_unproven')
        owner = target = matches[0]
        if not self._original_declaration(owner):
            return BindingResult('target_declaration_shape_unproven')
        if owner.owner is not None and not self._original_declaration(self.plan.symbols[owner.owner]):
            return BindingResult('target_owner_shape_unproven')
        binding = CheckedBinding(target.key.space, target.key.full,
                                 target.declaration.anchor, target.key.private_file)
        answer = self.plan.checked(binding, ctx)
        sibling=None
        if not answer.resolved or answer.symbol != target:
            # Keep the global plan's same-file private rule unchanged.
            # The narrow extra proof is only available after the exact
            # compiler reference and original declaration anchor succeeded.
            if (not trait and self._allow_sibling_private
                and answer.status=='private_identity_required'
                and answer.candidates==(target.key,)):
                sibling=self._user_sibling_proof(node,ctx,target)
                if sibling is None:
                    return BindingResult('target_sibling_private_unproven')
            else:
                return BindingResult('target_' + answer.status)
        member = a.get('member')
        if trait:
            # Match both the actual contract op index and full compiler member
            # name, against the original trait's ordered source members.
            members = owner.declaration.members
            if not index_value(member) or member >= len(members):
                return BindingResult('trait_member_index_unproven')
            decl = members[member]
            target = self.plan.by_decl(*decl.anchor.location)
            if (target is None or target.owner != owner.key or target.key.space != 'method'
                or target.key.full != callee or target.declaration != decl
                or not self._original_declaration(target)):
                return BindingResult('trait_member_identity_unproven')
            binding = CheckedBinding('method', callee, decl.anchor, target.key.private_file)
            answer = self.plan.checked(binding, ctx)
            if not answer.resolved or answer.symbol != target:
                return BindingResult('target_' + answer.status)

        receipt = CallReceipt(_anchor(file, choice.key[1], choice.key[2], self._sources[file]),
            caller, a['body'], a['expr_id'], a['op'], a['slot'], a['callee_kind'],
            callee, definition, member, a['ty'], self.report_sha256[file], r,
            owner.declaration.anchor, binding, target.key, sibling)
        return BindingResult('checked', receipt)

    def bind_call(self, emitter_file, node, *, item, caller):
        """Use a receipt before rewriting the original declaration or call.

        The consumer supplies its current original containing item and caller,
        not merely an expression with valid-looking offsets. A moved call or
        changes to enclosing declarations/local binders invalidate this proof.
        """
        if not isinstance(node, bparse.N) or node.k != 'call':
            return BindingResult('not_explicit_call')
        if self._node_keys.get(node) != emitter_file or node not in self._calls:
            return BindingResult('original_call_required')
        owner, original_caller = self._call_owners[node]
        if item is not owner or caller != original_caller:
            return BindingResult('caller_context_mismatch')
        if not _same(item, self._pristine_items[item]):
            return BindingResult('source_caller_modified')
        originals = self._source_nodes[emitter_file]
        owned = list(_nodes(item))
        if node not in owned or not all(unchanged_source_node(n, originals) for n in owned):
            return BindingResult('source_caller_modified')
        return self._calls[node]
