#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 1 ]]; then
    printf '%s\n' 'Usage: scripts/install.sh /path/to/chatbot-cli-version-platform.tar.gz' >&2
    exit 2
fi

python3 - "$1" "${INSTALL_DIR:-$HOME/.local/bin}" <<'PY'
import hashlib
import os
from pathlib import Path
import shutil
import sys
import tarfile
from tempfile import TemporaryDirectory
import zipfile

archive = Path(sys.argv[1]).resolve()
destination = Path(sys.argv[2]).resolve()
basename = archive.name
if basename.endswith(".tar.gz"):
    root = basename.removesuffix(".tar.gz")
elif basename.endswith(".zip"):
    root = basename.removesuffix(".zip")
else:
    raise SystemExit("Expected a .tar.gz or .zip release archive")

if not root.startswith("chatbot-cli-"):
    raise SystemExit("Expected a chatbot-cli release archive")

expected = []
for line in archive.with_name("SHA256SUMS").read_text(encoding="ascii").splitlines():
    digest, separator, name = line.partition("  ")
    if separator and name == basename:
        expected.append(digest)
with archive.open("rb") as stream:
    actual = hashlib.file_digest(stream, "sha256").hexdigest()
if expected != [actual]:
    raise SystemExit("Archive does not match its release checksum")

windows = root.endswith("-windows-x86_64")
program = "chatbot.exe" if windows else "chatbot"
alias = "chatbot-cli.exe" if windows else "chatbot-cli"
member = f"{root}/{program}"
destination.mkdir(parents=True, exist_ok=True)
with TemporaryDirectory(prefix=".chatbot-install-", dir=destination) as directory:
    prepared = Path(directory)
    with (prepared / program).open("wb") as output:
        if basename.endswith(".zip"):
            with zipfile.ZipFile(archive) as bundle, bundle.open(member) as executable:
                shutil.copyfileobj(executable, output)
        else:
            with tarfile.open(archive, "r:gz") as bundle:
                entry = bundle.getmember(member)
                if not entry.isfile():
                    raise SystemExit("Archive executable must be a regular file")
                with bundle.extractfile(entry) as executable:
                    shutil.copyfileobj(executable, output)
    (prepared / program).chmod(0o755)
    shutil.copy2(prepared / program, prepared / alias)
    for filename in (program, alias):
        os.replace(prepared / filename, destination / filename)
print(f"Installed {program} and {alias} in {destination}")
PY
