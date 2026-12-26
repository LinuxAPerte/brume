"""Writes the licences of every library that is in the programs: licenses.py FILE. See scripts/package.ps1 for Windows."""

import json
import pathlib
import re
import subprocess
import sys

TARGET = "x86_64-unknown-linux-gnu"
NAMES = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)", re.IGNORECASE)


def cargo(*arguments):
    return subprocess.run(["cargo", *arguments, "--locked"], check=True, capture_output=True, text=True).stdout


# The metadata also lists the libraries of the tests, which are not in the program.
programs = ("--package", "brume", "--package", "brume-setup")
tree = cargo("tree", *programs, "--edges", "normal,build", "--target", TARGET, "--prefix", "none", "--format", "{p}")
used = {tuple(line.split(" ")[:2]) for line in tree.splitlines() if line}
packages = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))["packages"]
with open(sys.argv[1], "w", encoding="utf-8") as output:
    for package in sorted(packages, key=lambda package: package["name"]):
        if not package["source"] or (package["name"], "v" + package["version"]) not in used:
            continue
        folder = pathlib.Path(package["manifest_path"]).parent
        files = sorted(file for file in folder.iterdir() if file.is_file() and NAMES.match(file.name))
        # Some libraries are published without the text of their licence.
        files = files or [pathlib.Path("licenses/crates", package["name"] + ".txt")]
        print("=" * 80, file=output)
        print(package["name"], package["version"], "-", package["license"], "-", package["repository"], "\n", file=output)
        for file in files:
            print(file.read_text(encoding="utf-8", errors="replace"), file=output)
