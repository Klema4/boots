"""Offline launch checks. No SSH login, Docker build or pairing credentials."""
import base64
import json
import os
from pathlib import Path
import runpy
import shlex
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
launcher = runpy.run_path(str(ROOT / "scripts/boots-lab.py"))
host = runpy.run_path(str(ROOT / "scripts/boots-host.py"))


class HostLauncher(unittest.TestCase):
    def test_browser_profiles(self):
        folder = ROOT / "vm-runner/worker"
        template = (folder.parent / "boots-lab.lima.yaml").read_text()
        embedded = template.split("<<'BOOTS_PROFILE'\n", 1)[1].split("    BOOTS_PROFILE\n", 1)[0]
        profile = (folder / "boots-worker-v1").read_text()
        self.assertEqual(profile, "".join(line.removeprefix("    ") for line in embedded.splitlines(True)))
        self.assertIn("deny mount,", profile)
        self.assertIn("userns create,", profile)
        spec = json.loads((folder / "chromium-seccomp.json").read_text())
        self.assertEqual(spec["defaultAction"], "SCMP_ACT_ERRNO")
        rules = [r for r in spec["syscalls"] if r["action"] == "SCMP_ACT_ALLOW"]
        names = {name for rule in rules for name in rule["names"]}
        self.assertFalse(names & {"setns", "mount", "ptrace", "clone3", "process_vm_writev", "bpf"})
        self.assertEqual([rule["args"] for rule in rules if "unshare" in rule["names"]],
                         [[dict(index=0, op="SCMP_CMP_EQ", value=0x10000000)]])
        for rule in rules:
            if "clone" in rule["names"]:
                arg, = rule["args"]
                if arg["op"] == "SCMP_CMP_MASKED_EQ":
                    self.assertEqual(arg["value"], 0x7e020000)
                    self.assertEqual(arg.get("valueTwo", 0), 0)
                else:
                    self.assertEqual(arg["op"], "SCMP_CMP_EQ")
                    self.assertIn(arg["value"], (0x10000011, 0x70000011, 0x20000011))
        for filename in ("Dockerfile", "desktop.py", "guest.py"):
            self.assertNotIn("--no-sandbox", (folder / filename).read_text())

    def test_one_ssh_destination(self):
        for invalid in ("", "-option", "a@b@c", "a b", "a\nb", "a;echo", "a" * 256):
            with self.assertRaises(ValueError):
                launcher["ssh_command"](invalid, None, "pass")
        guest = (ROOT / "scripts/boots-host.py").read_text()
        cmd = launcher["ssh_command"]("boots@worker-1", None, guest)
        self.assertIn("-oStrictHostKeyChecking=yes", cmd)
        self.assertIn("-oBatchMode=yes", cmd)
        self.assertIn("-oClearAllForwardings=yes", cmd)
        self.assertNotIn("-R", cmd)
        self.assertEqual(cmd[-2], "boots@worker-1")
        self.assertEqual(shlex.split(cmd[-1]), ["python3", "-I", "-c", guest])

    def test_dev_tunnel_only_uses_loopback(self):
        cmd = launcher["ssh_command"]("lab", 33041, "pass")
        self.assertEqual(cmd[cmd.index("-R") + 1], "127.0.0.1:18443:127.0.0.1:33041")

    def test_reuse_verified_bundle_without_replacing_assets(self):
        base = ROOT / "vm-runner/worker"
        manifest = base / "SOURCES.sha256"
        files = [manifest, *(base / line.split()[1] for line in manifest.read_text().splitlines())]
        bundle = {str(f.relative_to(ROOT)): base64.b64encode(f.read_bytes()).decode() if f.suffix==".ttf" else f.read_text() for f in files}
        with tempfile.TemporaryDirectory() as home, patch.dict(os.environ, HOME=home):
            with self.assertRaises(ValueError):
                host["unpack"]({"../bad": "invalid"})
            path = host["unpack"](bundle)
            self.assertEqual(path.stat().st_mode & 0o077, 0)
            assets = path / "vm-runner/worker/vm-assets"
            assets.mkdir()
            self.assertEqual(host["unpack"](bundle), path)
            self.assertTrue(assets.is_dir())
            (path / "vm-runner/worker/admin.py").write_text("changed")
            with self.assertRaises(ValueError):
                host["unpack"](bundle)


if __name__ == "__main__":
    unittest.main()
