# Sandbox runners

See [the Boots runner guide](../server/runner-protocol.md) for HTTP supervision, limits and the Worker v2 JSONL bridge. Guest images are built separately.

## Český návod

- [Instalace Dockeru a QEMU/KVM, kontrola hostitele a schválení sestavení](worker/SETUP.md)
- [Protokol Worker v2, limity a příklady operací](worker/README.md)

Z kořene repozitáře lze na Linuxu s Pythonem 3.11+ ověřit zdroje a simulované limity bez přihlášení nebo spuštění virtuálního stroje.

```sh
cd vm-runner/worker
sha256sum -c SOURCES.sha256
python3 test_limits.py
python3 test_vm.py
```
