"""Verify the release source ZIP against the checked-out Git commit."""

import hashlib
import stat
import subprocess
import sys
from zipfile import ZipFile


def git(*args):
    return subprocess.check_output(["git", *args])


def check(path):
    commit = git("rev-parse", "HEAD").strip()
    algorithm = git("rev-parse", "--show-object-format").strip().decode()
    tracked = {}
    directories = {"MacRes/"}
    for entry in git("ls-tree", "-rzt", "--full-tree", commit).split(b"\0"):
        if not entry:
            continue
        metadata, name = entry.split(b"\t", 1)
        mode, kind, oid = metadata.split()
        if kind == b"tree":
            directories.add("MacRes/" + name.decode() + "/")
            continue
        if kind != b"blob" or mode not in (b"100644", b"100755"):
            raise SystemExit(f"Unexpected source file type in Git: {name!r}")
        tracked["MacRes/" + name.decode()] = (mode == b"100755", oid)

    with ZipFile(path) as archive:
        if archive.comment != commit:
            raise SystemExit("Source ZIP does not identify the checked-out commit")
        if sorted(archive.namelist()) != sorted(directories.union(tracked)):
            raise SystemExit("Source ZIP file list differs from Git")
        for entry in archive.infolist():
            # Git omits Unix mode metadata on ordinary files and folders.
            mode = entry.external_attr >> 16
            expected = stat.S_IFDIR if entry.is_dir() else stat.S_IFREG
            if stat.S_IFMT(mode) not in (0, expected):
                raise SystemExit(f"Unexpected source file type for {entry.filename}")
            if entry.is_dir():
                continue
            executable, oid = tracked[entry.filename]
            if bool(mode & 0o111) != executable:
                raise SystemExit(f"Executable bit differs for {entry.filename}")
            # Git hashes a blob header followed by the file bytes. Compare in
            # memory without extracting files or launching Git once per path.
            data = archive.read(entry)
            digest = hashlib.new(algorithm, f"blob {len(data)}\0".encode())
            digest.update(data)
            if digest.hexdigest().encode() != oid:
                raise SystemExit(f"Source content differs for {entry.filename}")
    print(f"Verified {len(tracked)} source files at {commit.decode()}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 scripts/check-source.py SOURCE.zip")
    check(sys.argv[1])
