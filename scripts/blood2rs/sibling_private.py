"""Bounded evidence for ordinary Blood same-package User-realm private calls.

The pinned compiler permits a same-package kin sibling's *unqualified*
private definition (ingest/index.blood ix_priv_gate / ix_priv_kin). This is
not a general import resolver or a relaxation of NamespacePlan.checked().
A caller must already possess an exact checked target declaration anchor.
Only explicit pure staged package roots and ordinary user namespaces are
proved; unknown/glob manifests, platform realms and file-only companions
remain unavailable.
"""
from dataclasses import dataclass
from hashlib import sha256
from pathlib import PurePosixPath
from types import MappingProxyType
import re

import bparse
from namespace_plan import Key, Symbol, Context, file_name


class ScopeError(ValueError):
    pass


def _sha(data):
    return sha256(data).hexdigest()


class _Manifest:
    """Literal-only subset. No evaluation, imports, glob guessing or defaults."""
    def __init__(self,data):
        self.data=data
        self.tokens=bparse.lex(data.decode('utf-8'))
        self.i=0

    @property
    def token(self):
        return self.tokens[self.i]

    def eat(self,k,v=None):
        t=self.token
        if t.k!=k or (v is not None and t.v!=v):
            raise ScopeError('manifest does not use proved literal record syntax')
        self.i+=1
        return t

    def punctuation(self,v):
        return self.token.k=='p' and self.token.v==v

    def string(self):
        t=self.eat('str')
        if len(t.v)!=1 or t.v[0][0]!='s' or not isinstance(t.v[0][1],str):
            raise ScopeError('interpolated manifest literal')
        value=t.v[0][1]
        if self.data[t.start:t.end]!=('"'+value+'"').encode('utf-8'):
            raise ScopeError('escaped/nonliteral manifest spelling')
        return value

    def array(self):
        self.eat('p','[')
        result=[]
        while not self.punctuation(']'):
            result.append(self.string())
            if self.punctuation(','):
                self.eat('p',',')
            elif not self.punctuation(']') and not self.token.nl:
                raise ScopeError('missing literal manifest list separator')
        self.eat('p',']')
        return result

    def record(self,name,fields):
        self.eat('id',name)
        self.eat('p','{')
        result={}
        while not self.punctuation('}'):
            k=self.eat('id').v
            if k in result or k not in fields:
                raise ScopeError('duplicate or unsupported package metadata field')
            self.eat('p',':')
            result[k]=self.array() if fields[k]=='array' else self.string()
            if self.punctuation(','):
                self.eat('p',',')
            elif not self.punctuation('}') and not self.token.nl:
                raise ScopeError('missing literal manifest record separator')
        self.eat('p','}')
        self.eat('eof')
        return result


def _root_name(root):
    if (not isinstance(root,str) or not root or '\\' in root
        or PurePosixPath(root).is_absolute() or PurePosixPath(root).as_posix()!=root
        or any(not re.fullmatch(r'[A-Za-z0-9_][A-Za-z0-9_.-]*',p)
               for p in root.split('/'))):
        raise ScopeError('nonliteral, hidden or noncanonical package root')
    return root


def _ordinary_namespace(value):
    return bool(value) and value.split('.')[0] not in ('std','blood','compiler')


@dataclass(frozen=True)
class PackageRoot:
    root: str
    name: str
    manifest_sha256: str


@dataclass(frozen=True)
class SiblingPrivateProof:
    workspace_sha256: str
    workspace_manifest_sha256: str
    package: PackageRoot
    caller_file: str
    caller_source_sha256: str
    target_file: str
    target_source_sha256: str
    lexical_namespace: str
    unqualified_name: str
    target: Key
    realm: str = 'User'
    rule: str = 'checked_unqualified_user_kin_sibling'


class UserPackageScope:
    """Derive longest explicit member roots from a verified workspace snapshot.

    read_source must read original root-relative .blood bytes covered by the
    already-verified workspace digest. This helper only proves the bounded
    pure package root shape produced by the staged closure pipeline.
    """
    def __init__(self,read_source,workspace_sha):
        if not isinstance(workspace_sha,str) or not re.fullmatch(r'[0-9a-f]{64}',workspace_sha):
            raise ScopeError('verified workspace dependency digest required')
        raw=read_source('workspace.blood')
        if not isinstance(raw,bytes):
            raise ScopeError('missing explicit workspace manifest')
        try:
            workspace=_Manifest(raw).record('Workspace',{'toolchain':'str','members':'array'})
            if workspace.get('toolchain')!='0.0.28':
                raise ScopeError('unproved workspace toolchain')
            members=tuple(_root_name(v) for v in workspace.get('members',()))
        except (UnicodeError,bparse.SyntaxErr,IndexError) as exc:
            raise ScopeError('unproved workspace manifest') from exc
        if not members or len(set(members))!=len(members):
            raise ScopeError('missing or duplicate explicit package roots')
        packages={}
        names=set()
        # All declared roots participate in longest-prefix selection, even
        # if their manifests are non-pure and not usable by this adapter.
        for root in members:
            manifest=read_source(root+'/package.blood')
            if not isinstance(manifest,bytes):
                raise ScopeError('declared member manifest unavailable')
            if root.split('/')[0] in ('std','compiler','blood'):
                continue
            try:
                pkg=_Manifest(manifest).record('Package',
                    {'name':'str','version':'str','caps':'array'})
            except (ScopeError,UnicodeError,bparse.SyntaxErr,IndexError):
                continue
            name=pkg.get('name')
            if (not isinstance(name,str) or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_.-]*',name)
                or 'caps' not in pkg or pkg['caps']):
                continue
            if name in names:
                raise ScopeError('duplicate package label')
            names.add(name)
            packages[root]=PackageRoot(root,name,_sha(manifest))
        self._read_source=read_source
        self._owner_cache={}
        self.workspace_sha256=workspace_sha
        self.workspace_manifest_sha256=_sha(raw)
        self.members=members
        self.packages=MappingProxyType(packages)

    def owner_root(self,file):
        file_name(file)
        # Ordinary non-platform paths are User realm regardless of the
        # vouch carried by the compiler package table (resolve/names.blood).
        if file.split('/')[0] in ('std','compiler','blood') or any(
                p.startswith('.') or not re.fullmatch(r'[A-Za-z0-9_][A-Za-z0-9_.-]*',p)
                for p in file.split('/')):
            return None
        if file in self._owner_cache:
            return self._owner_cache[file]
        roots=[root for root in self.members if file.startswith(root+'/')]
        root=max(roots,key=len) if roots else None
        if root is not None:
            # Don't claim ownership across a nested manifest absent from the
            # proved explicit member inventory.
            for parent in PurePosixPath(file).parents:
                rel=parent.as_posix()
                if rel==root:
                    break
                if self._read_source(rel+'/package.blood') is not None:
                    root=None
                    break
        self._owner_cache[file]=root
        return root

    def prove(self,caller,caller_digest,target,spelling):
        """Return extra evidence only for an exact already-checked plain priv fn.

        The target symbol must have been independently matched to the
        compiler's actual typed_slot reference and original declaration.
        This function cannot select a target by spelling.
        """
        if not isinstance(caller,Context) or not isinstance(target,Symbol):
            return None
        if (not isinstance(caller_digest,str) or not re.fullmatch(r'[0-9a-f]{64}',caller_digest)
            or not isinstance(spelling,str) or not spelling.isidentifier()
            or not _ordinary_namespace(caller.lexical)):
            return None
        k=target.key;d=target.declaration;a=d.anchor
        if (k.space!='value' or not k.private_file or k.private_file!=a.file
            or a.file==caller.file or not d.private or d.kind!='fn'
            or d.external or d.nominal or d.members or target.owner is not None
            or d.written!=spelling or d.lexical!=caller.lexical
            or k.full!=caller.lexical+'.'+spelling):
            return None
        root=self.owner_root(caller.file)
        if root is None or self.owner_root(a.file)!=root:
            return None
        package=self.packages.get(root)
        if package is None:
            return None
        return SiblingPrivateProof(self.workspace_sha256,self.workspace_manifest_sha256,
            package,caller.file,caller_digest,a.file,a.source_sha256,caller.lexical,spelling,k)
