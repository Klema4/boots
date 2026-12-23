"""Map the reviewed Boots Worker v2 admin.py probe JSON to runner capabilities."""
import json
import os
import subprocess
import sys


def docker_info():
    env = {k: v for k, v in os.environ.items()
           if k not in {"DOCKER_CONTEXT", "DOCKER_HOST", "DOCKER_TLS",
                        "DOCKER_TLS_VERIFY", "DOCKER_CERT_PATH"}}
    try:
        return json.loads(subprocess.check_output(
            ["docker", "--host=unix:///var/run/docker.sock", "info", "--format", "{{json .}}"],
            env=env, stderr=subprocess.DEVNULL, timeout=5))
    except (OSError, subprocess.SubprocessError, ValueError):
        return {}


def capabilities(probe, docker):
    version = probe.get("docker", "").split(".")[0]
    return dict(
        linux=probe.get("linux") is True, python=sys.version_info >= (3, 11),
        unprivileged=probe.get("unprivileged") is True, curl=bool(probe.get("curl")),
        docker=version.isdigit() and int(version) >= 24 and bool(docker),
        image=bool(probe.get("docker_image")),
        cgroups=(docker.get("CgroupVersion") == "2"
                 and docker.get("CgroupDriver") in ("systemd", "cgroupfs")
                 and all(docker.get(k) is True for k in ("MemoryLimit", "CpuCfsQuota", "PidsLimit"))),
        kvm=probe.get("arch") == "x86_64" and probe.get("kvm_api") == 12,
        qemu=probe.get("qemu_supported") is True,
        assets_verified=probe.get("assets_verified") is True,
        systemd_user=probe.get("systemd_run") is True and probe.get("systemd_user") is True,
        cgroup_v2=probe.get("cgroup_v2") is True)


if __name__ == "__main__":
    print(json.dumps(capabilities(json.load(sys.stdin), docker_info())))
