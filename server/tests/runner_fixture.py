"""Exercise the real supervisor with an isolated fake CLI or remote adapter."""
import os
from pathlib import Path
import pty
import subprocess
import sys

base, folder, target, consent = sys.argv[1:]
root = Path(folder)
fake = """#!""" + sys.executable + r'''
import sys, os, signal, time, json
from pathlib import Path
assert "BOOTS_RUNNER_TOKEN" not in os.environ
assert "OPENROUTER_API_KEY" not in os.environ
name = Path(sys.argv[0]).name
buf = sys.stdin.read()
if name=="adapter":
    job=json.loads(buf)
    if sys.argv[1]=="probe":
        print(json.dumps(dict(linux=True,python=True,curl=True,unprivileged=True,docker=True,cgroups=True,image=True)))
    else:
        assert job["runtime"]=="docker" and len(job["workspace"])==48
        if sys.argv[1]=="prepare":
            assert job["limits"]["vcpu"]==1
            print('{"ready":true}')
        if sys.argv[1]=="run":
            print('{"result":"guest only"}')
        if sys.argv[1]=="stop":
            print('{"stopped":true}')
    sys.exit()
assert "README" in buf and all("README" not in arg for arg in sys.argv)
sys.stderr.write("private"*20000)
sys.stderr.flush()
if "overflow" in buf:
    sys.stderr.write("x" * 3000000)
if "fail" in buf:
    sys.exit(17)
if "wait" in buf:
    def stop(*_):
        Path(os.environ["HOME"],"terminated").touch()
        sys.exit()
    signal.signal(signal.SIGTERM,stop)
    Path(os.environ["HOME"],"started").touch()
    time.sleep(25)
if name=="codex":
    assert sys.argv[1]=="exec" and sys.argv[-1]=="-"
    print('{"type":"item.completed","item":{"type":"agent_message","text":"codex ok"}}')
    print('{"type":"turn.completed"}')
if name=="claude":
    assert "--print" in sys.argv
    print('{"type":"result","subtype":"success","is_error":false,"result":"claude ok"}')
if name=="agy":
    assert json.loads(buf)["event"]=="user"
    print('{"event":"result","result":{"status":"SUCCESS","response":"antigravity ok"}}')
'''
for name in ("codex", "claude", "agy", "adapter"):
    path = root / name
    path.write_text(fake)
    path.chmod(0o700)
cmd = [sys.executable, "-I", "../scripts/boots-runner.py", "--server", base,
       "--target", target, "--root", str(root / "work"), "--once"]
if target == "remote":
    cmd += ["--backend", str(root / "adapter")]
master, slave = pty.openpty()
os.write(master, (consent + "\n").encode())
env = dict(PATH=str(root), HOME=str(root), BOOTS_RUNNER_TOKEN=os.environ["BOOTS_RUNNER_TOKEN"],
           OPENROUTER_API_KEY="dummy")
subprocess.run(cmd, stdin=slave, env=env, timeout=12, check=True)
