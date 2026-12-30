"""Collects the licence texts of all dependencies for a binary package.

Usage: licenses.py <target triple> <output folder>
"""

import json
import shutil
import subprocess
import sys
from pathlib import Path

triple, output = sys.argv[1], Path(sys.argv[2])
command = ["cargo", "metadata", "--locked", "--format-version=1"]
command += ["--filter-platform", triple]
metadata = json.loads(subprocess.check_output(command))

# Only what ends up in the program: no build or test dependencies.
nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
packages = {package["id"]: package for package in metadata["packages"]}
waiting = [id for id, package in packages.items() if package["name"] == "editor-app"]
used = set()
while waiting:
    id = waiting.pop()
    if id in used:
        continue
    used.add(id)
    for dependency in nodes[id]["deps"]:
        if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
            waiting.append(dependency["pkg"])

names = ("license", "licence", "copying", "copyright", "notice", "unlicense", "ofl")
overview = []
for id in sorted(used, key=lambda id: packages[id]["name"]):
    package = packages[id]
    if package["source"] is None:
        continue
    title = f"{package['name']}-{package['version']}"
    folder = Path(package["manifest_path"]).parent
    texts = [
        path
        for path in folder.rglob("*")
        if path.is_file()
        and path.suffix.lower() in ("", ".txt", ".md", ".mit", ".apache")
        and any(name in path.name.lower() for name in names)
    ]
    for text in texts:
        target = output / title / text.relative_to(folder)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(text, target)
    note = "" if texts else " (no licence text in the package)"
    source = package["repository"] or ""
    overview.append(f"{title}: {package['license']} {source}{note}")
output.mkdir(parents=True, exist_ok=True)
(output / "OVERVIEW.txt").write_text("\n".join(overview) + "\n")
print(f"{len(overview)} dependencies")
