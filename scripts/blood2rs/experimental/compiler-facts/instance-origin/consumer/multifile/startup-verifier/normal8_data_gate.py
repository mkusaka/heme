"""Portable source-only loader for the exact reviewed actual validators.
No archive dependencies, compiler/target execution or validation relaxations.
"""
from pathlib import Path
import importlib.util
import baseline_core as b
H = {'validate-template-contract-effects-draft.py': '8f7be82d3b44165d4e45ce510dbba32dfb3478df3830b1f3a9297351a1803c03', 'validate-place-contract-supplement.py': '64c9c099312748847e363a3e1144a93bb39112a715102159288d4cb7b07ddf77', 'validate-lifetime-contract-supplement.py': 'd08629d648b5c9db95683941da6a7a960bc8f62958afb2abcf4761af86301cfe', 'validate-template-contract-draft.py': '62889311473b236c8ad73c5a5310b084b0c2aa1b0fd9b7ff50fe3ce347cbf9be', 'validate-effects-draft.py': '9a87201a68a2c33de8de205f58ccf39108cbe42520c91fd714a451ba986914a6'}
def validator(name):
    root=Path(__file__).resolve().with_name("validators")
    for n,d in H.items():b.pinned(root/n,d)
    b.need(name in H,"unexpected reviewed validator")
    p=root/name
    m=importlib.util.spec_from_file_location(name.replace("-","_").removesuffix(".py"),p)
    q=importlib.util.module_from_spec(m);m.loader.exec_module(q)
    return q
