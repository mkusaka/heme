"""Run after target.py --target targets/switchblade-plugin.json --verify.

Usage: python3 tests/check_plugin_service.py /absolute/path/to/target-output

Pass only your own trusted local build. This consumer runs separately, with
no edits in the generated source, and is not counted as a translated test.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    out = parser.parse_args().output.resolve()
    receipt = json.loads((out / "receipt.json").read_bytes())
    if receipt.get("status") != "tested" or not receipt.get("rust"):
        parser.error("expected a successful --verify run")
    crate = out / "crate"
    src = crate / "src"
    digests = {p.relative_to(src).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
               for p in src.rglob("*.rs")}
    if digests != receipt["rust"]:
        parser.error("generated sources have changed since --verify")
    with tempfile.TemporaryDirectory(prefix="blood2rs-consumer-") as temp:
        dest = Path(temp)
        shutil.copyfile(Path(__file__).with_name("plugin_service.rs"), dest / "lib.rs")
        (dest / "Cargo.toml").write_text(
            '[workspace]\n[package]\nname = "plugin-consumer"\nversion = "0.0.0"\n'
            'publish = false\nedition = "2024"\n[lib]\npath = "lib.rs"\n[dependencies]\n'
            f'switchblade-plugin = {{ path = {json.dumps(str(crate))} }}\n')
        subprocess.run(["cargo", "test", "--lib", "--offline"], cwd=dest, check=True)


if __name__ == "__main__":
    main()
