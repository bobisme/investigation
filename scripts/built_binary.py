"""The `investigation` executable the test build makes, for the checks `just check` runs.

`cargo build -p investigation-cli` resolves dependency features without the workspace's
dev-dependencies (syn, regex and getrandom gain features through them), so it compiles a
second copy of most of the graph beside the test build's: about 12 s after an edit to core
and a whole extra graph in a fresh workspace (bn-312l). The test build's own `investigation`
binary is the one the cargo tests run, and is up to date once `just test` has built; when it
has not, this builds it (and the test targets) once. Run this file to
print the path, or load it with runpy:

    BINARY = runpy.run_path(str(ROOT / "scripts/built_binary.py"))["built_binary"]
"""

import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def built_binary():
    child = subprocess.run(["cargo", "test", "--locked", "--quiet", "--workspace", "--all-features",
                            "--no-run", "--message-format=json"],
                           cwd=ROOT, capture_output=True, text=True)
    if child.returncode:
        raise SystemExit(child.stderr)
    for line in child.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message["target"]["name"] == "investigation" \
                and message["target"]["kind"] == ["bin"] and not message["profile"]["test"] \
                and message.get("executable"):
            return Path(message["executable"])
    raise SystemExit("cargo built no investigation executable")


if __name__ == "__main__":
    print(built_binary())
