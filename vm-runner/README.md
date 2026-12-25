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

## Připojení hostitele v Boots

V **Settings → Computers** může správce připojit jeden hostitelský systém. Při změně hostitele nejdřív zastav počítače a použij **Disconnect**. Limity a dobu nečinnosti upravíš v **Resource limits**.

V **Display mode** zvol **Headless** pro samotný terminál, **On demand** pro spuštění Xfce při otevření plochy nebo **Desktop** pro spuštění Xfce hned při probuzení. Nastavení se uloží kliknutím a platí pro další spuštění počítačů. Výchozí režim je **On demand**.

Po připojení může soukromý bot v chatu spouštět příkazy a Python přes nástroj `computer`. Třeba „Spusť u sebe Python a zjisti jeho verzi.“ Počítač se probudí sám. Příkaz má 12 sekund a model obdrží nejvýše 8 KiB výstupu. Nezadávej tajné údaje. Bot nemá práva roota. Během **Take control** se další příkazy nespouštějí.

Mřížka v docku a lupa na horní liště otevřou nabídku aplikací. Napiš část názvu a stiskni Enter. V nabídce **Window** lze přepínat mezi otevřenými okny a obnovit minimalizovaná okna. **Files** otevře správce souborů Nautilus přímo ve složce **Workspace** (`/work`). Thunar je stále nainstalovaný. Plocha a domovský adresář jsou dočasné. Ikona sítě ukazuje nastavení přístupu na web, dostupnost jednotlivých webů neověřuje.

Model s podporou obrázků si nejprve vyžádá snímek plochy. Pak může klikat, psát text, používat klávesové zkratky, posouvat stránku kolečkem a přetahovat položky levým tlačítkem. Zkus „V Chromiu stiskni Ctrl+L, napiš příliš žluťoučký kůň a počkej.“ V režimu **On demand** nejprve otevři plochu přes **Open desktop**. Po každé akci dostane vybraný model nový snímek. **Take control** zablokuje další snímky i akce bota. Do historie nástroje se ukládá jen souhrn akce.

**Web access** je ve výchozím stavu **Offline**. U Dockeru může správce po zastavení počítačů zvolit **Public HTTPS**. Volba platí pro Chromium i příkazy všech soukromých botů. Proxy povolí veřejné názvy s IPv4 na portu 443. Před povolením webu ověřuje Boots [sandbox Chromia](worker/SETUP.md#sandbox-chromia). Výsledek najdeš v **Host checks**. Používej testovací data a nepřihlašuj se k osobním účtům.

### Linux server

Pro kontejnery zvol **Docker**, pro samostatné virtuální stroje **QEMU/KVM** na x86_64 Linuxu s dostupným KVM. Na serveru stačí příslušný runtime, vyhrazený účet bez roota, Python 3.11+ a [závislosti Workeru](worker/SETUP.md). Grafické prostředí nepotřebuješ.

1. Vyber **Linux server**, zadej ověřený SSH alias nebo `uživatel@server` a klikni na **Connect server**. Použij účet s přihlášením klíčem a ověřeným klíčem hostitele. Vlastní port nastav v konfiguraci SSH. Boots přenese Worker do `~/.local/share/boots/workers/` a ověří jeho soubory.
2. Zkontroluj hostitele a zvol **Enable computers**. Pokud chybí obraz, zkontroluj plán a potvrď **Build & enable**. Při změně režimu může být potřeba nejprve uložit nový runtime přes **Save limits**. Počítače budou dostupné vlastníkům soukromých botů na tomto serveru.

Při automatickém připojení nech aplikaci otevřenou. Pokud má Linux server běžet i po jejím zavření, použij **Pair manually** s ověřenou HTTPS adresou Boots. Z důvěryhodného checkoutu na serveru spusť `python3 -I scripts/boots-setup.py`, ověř adresu a zadej jednorázový kód. Pomocný proces musí dál běžet na serveru. Po restartu pomocníka nebo serveru Boots párování zopakuj pod stejným účtem se stejnou adresou.

### Místní VM

**Local VM** nabízí na Apple Silicon místní Debian ARM64 s Dockerem přes Lima. Vyžaduje `/opt/homebrew/bin/limactl`, systémový Python 3 a OpenSSL. Konfigurace [boots-lab.lima.yaml](boots-lab.lima.yaml) přiděluje 4 CPU, 6 GiB RAM a disk 30 GiB bez sdílených složek. Podle stavu vyber **Create VM**, **Start & connect** nebo **Connect VM** a potvrď stejně jako u serveru.

Při vývoji může spárovaný správce pro server `http://127.0.0.1:8080` spustit Companion s parametrem `--connect-lab`. Pro tento běh připojí existující spuštěnou VM a povolí počítače po úspěšné kontrole. Sestavení chybějícího obrazu musí správce stále potvrdit v aplikaci.

### Spojení a data

Při vývoji s Boots na `http://127.0.0.1:8080` předává aplikace přes TLS jen požadavky na `/v1/runner/installer`. Pomocník ověřuje dočasný certifikát. SSH potřebuje zpětné přesměrování na loopback portu 18443 hostitele. Lima používá `https://host.lima.internal:18443`. Na serveru s veřejnou HTTPS adresou kontaktuje pomocník Boots přímo. Identita a data zůstávají na hostiteli v `~/.local/state/boots-computer`, oddělené podle adresy a režimu.

Stav **Sleeping** znamená, že počítač čeká na **Wake**. Přes **Open desktop** uvidíš živou plochu bota. **Take control** zapne ovládání, **Release control** ho vypne. Soubory ulož do `/work`. **Stop** ukončí kontejner nebo virtuální stroj bota.

### Ruční správa a testování místní VM

Pokud už instance `boots-lab` existuje, spravuj ji příkazy

```sh
limactl start boots-lab
limactl shell boots-lab
limactl stop boots-lab
```

Pro novou instanci nainstaluj Lima pomocí `brew install lima` a z kořene repozitáře spusť

```sh
limactl start --name=boots-lab vm-runner/boots-lab.lima.yaml
limactl shell boots-lab -- mkdir -p boots-worker
tar -C vm-runner/worker -cf - --exclude='state*' --exclude=vm-assets --exclude=__pycache__ . | limactl shell boots-lab -- tar -xf - -C boots-worker
```

Uvnitř VM spusť `cd ~/boots-worker`, nastav `umask 077` a zkontroluj `python3 admin.py plan docker`. Po kontrole plánu sestav obraz podle [SETUP.md](worker/SETUP.md) s proměnnou `DOCKER_BUILDKIT=1`. Při prvním přihlášení může být nutné otevřít novou relaci kvůli členství ve skupině docker. Tato skupina poskytuje oprávnění srovnatelná s rootem uvnitř VM.

Ověření sestaveného obrazu provedou `python3 test_pair.py` a `python3 test_cli.py`. Pro ruční práci spusť `python3 worker.py --state ~/boots-test-state` a posílej JSONL podle [README Workeru](worker/README.md). Připojení k Boots vyžaduje samostatné spárování v nastavení aplikace. Autentizované CLI botů vyžaduje vlastní adaptér popsaný v [protokolu](../server/runner-protocol.md).
