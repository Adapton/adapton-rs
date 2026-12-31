"""Verify the historical catalog against the installed replacement before retirement."""
import hashlib
import io
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tomllib

source, target, runner = map(Path, sys.argv[1:])
data = source.read_bytes()
if hashlib.sha256(data).hexdigest() != "d56c6adde3f1ccbb008fa853d791b1a75debdfab9e18dafa13ad8e9b42cae2aa":
    raise SystemExit("Unexpected adapton-lab 0.1.0 archive")
target.mkdir()
with tarfile.open(fileobj=io.BytesIO(data)) as archive:
    archive.extractall(target, filter="data")
root = target / "adapton-lab-0.1.0"
catalog = (root / "src/bin/catalog/mod.rs").read_text()
names = re.findall(r'^\s*labdef!\(name_of_str\("([^"]+)"\)', catalog, re.M)
listed = subprocess.check_output([runner, "--list"], text=True).splitlines()
if len(set(names)) != 15 or sorted(names) != sorted(listed):
    raise SystemExit("Catalog mismatch")
for demand in (0, 1, 33, 256):
    lines = subprocess.check_output([runner, "all", "127", "6", str(demand)], text=True)
    if sorted(line.split()[0] for line in lines.splitlines()) != sorted(names):
        raise SystemExit("Missing benchmark output")
print("Verified all 15 historical names against Fresh at four demands")

notice = Path(__file__).with_name("NOTICE.md").read_text()
readme = root / "README.md"
readme.write_text(notice + "\n" + readme.read_text())
manifest = root / "Cargo.toml"
text = manifest.read_text().replace('version = "0.1.0"', 'version = "0.1.1"', 1)
text = text.replace('Testing and performance evaluation suite for Adapton',
                    'Retired. Use adapton-bench for Adapton benchmarks and replay.')
text = text.replace('http://adapton.org"', 'https://adapton.github.io/adapton-reports/benchmarks/"')
text = text.replace('[package]', '[package]\ninclude = ["src/**", "README.md", "LICENSE*", ".gitignore", ".travis.yml", "travis.sh"]')
text += '\n[badges]\nmaintenance = { status = "deprecated" }\n'
manifest.write_text(text)
subprocess.run(["cargo", "generate-lockfile"], cwd=root, check=True)
# The original crate depends on removed nightly features. Verify the actual
# packaged sources byte for byte instead of compiling the legacy program.
subprocess.run(["cargo", "package", "--locked", "--no-verify"], cwd=root, check=True)
with tarfile.open(root / "target/package/adapton-lab-0.1.1.crate") as archive:
    def read(name):
        return archive.extractfile("adapton-lab-0.1.1/" + name).read()
    meta = tomllib.loads(read("Cargo.toml").decode())["package"]
    if (meta["name"], meta["version"]) != ("adapton-lab", "0.1.1") or "adapton-bench" not in meta["description"]:
        raise SystemExit("Wrong package metadata")
    if not read("README.md").startswith(notice.encode()):
        raise SystemExit("Missing retirement notice")
    with tarfile.open(fileobj=io.BytesIO(data)) as old:
        for entry in old:
            name = entry.name.split("/", 1)[-1]
            if entry.isfile() and name not in ("Cargo.toml", "README.md"):
                if read(name) != old.extractfile(entry).read():
                    raise SystemExit("Changed historical file " + name)
print("Verified archive, retirement metadata, historical sources and licenses")
