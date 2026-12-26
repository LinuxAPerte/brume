"""Appends the files of Brume to the program of the installer: setup.py OUTPUT PROGRAM VERSION FOLDER.

installer/src/package.rs describes the format, which scripts/package.ps1 writes for Windows."""

import hashlib
import pathlib
import struct
import sys

output, program, version, folder = sys.argv[1:]


def text(value):
    return struct.pack("<H", len(value.encode())) + value.encode()


files = sorted(path for path in pathlib.Path(folder).rglob("*") if path.is_file())
content = text(version) + struct.pack("<I", len(files))
for path in files:
    data = path.read_bytes()
    content += text(path.relative_to(folder).as_posix()) + struct.pack("<Q", len(data)) + data
everything = pathlib.Path(program).read_bytes() + content + struct.pack("<QI", len(content), 1) + b"BRUMESET"
pathlib.Path(output).write_bytes(everything + hashlib.sha256(everything).digest())
