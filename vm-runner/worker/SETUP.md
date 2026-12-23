# Nasazení Boots Worker 2

Docker i QEMU/KVM používají stejné JSONL rozhraní a lokální nástroj pro správce. Příkazy níže spouštěj z adresáře `vm-runner/worker` pod vyhrazeným účtem bez práv roota. V Boots otevři **Settings → Computers → Linux server**. Zvol Docker nebo QEMU/KVM. S ověřeným SSH přístupem můžeš použít **Connect server**. Pro samostatný provoz s HTTPS vyber **Pair manually**. Na vybraném hostiteli spusť z kořene důvěryhodného checkoutu `python3 -I scripts/boots-setup.py`. Ověř HTTPS adresu serveru a vlož jednorázový kód z aplikace do skryté výzvy. Kód platí pět minut. Pomocníka nech spuštěného.

Ověř název hostitele, závislosti, přesný plán přes **Copy full plan** a SHA-256. Chybějící systémové balíky schvaluj v konzoli hostitele. Po opravě zvol **Retry checks**. Před volbou **Approve & build** zastav všechny stroje. Pomocník provede pouze schválené sestavení bez roota, předá fáze práce aplikaci a ověří výsledek. Při ztrátě spojení nejprve ověř stav přímo na hostiteli. Níže je i samostatný ruční postup.

Tento prototyp provádí jednotlivé operace. Přihlášené CLI uvnitř hostovaného systému vyžaduje samostatný [adaptér pro vzdálené úlohy](../../server/runner-protocol.md#starting-a-supervisor). Samotný Worker nesmí dostat token supervisoru. Lokální šablonu limitů nastav stejně přísně nebo přísněji než politiku serveru. Celkovou kvótu pro archivy a exporty musí vynutit hostitel. Bez těchto kontrol vzdálené úlohy nepovoluj.

| Volba serveru | Docker | KVM |
|---|---|---|
| Spuštění | worker.py --backend docker | worker.py --backend kvm --policy policy.kvm.json |
| Izolace | sdílené jádro, samostatný kontejner | QEMU x86_64, samostatné jádro Debianu a read-only ext4 |
| Výchozí kvóta CPU | 1000 millicores | 1 vCPU, kvóta 100 % |
| Výchozí paměť | 768 MiB | 1024 MiB pro Linux + 256 MiB pro QEMU |
| Rozpočet instance | 2 jádra, 1536 MiB, rezerva 512 MiB | 2 jádra, 2560 MiB, rezerva 1024 MiB |
| Oba režimy | nejvýše 2 aktivní, 32 MiB /work, idle 120 s | stejné |

Výchozí hodnoty jsou návrh konfigurace. Laboratorní měření v README.md platí pouze pro Docker. Na malém serveru začni s max_running=1. Počítej i s pamětí orchestrace a archivů. Doporučujeme jednu instanci řadiče na server. Změny politiky platí po restartu. Během výměny backendu zastav řadič a zazálohuj stav. Pro každý režim použij vlastní adresář stavu. Nikdy neobnovuj data méně důvěryhodné VM v Dockeru.

## Počítač soukromého bota v aplikaci

Po úspěšné kontrole ulož zvolený režim přes **Save limits** a potvrď **Enable computers**. Tím povolíš vlastníkům soukromých botů na tomto serveru používat spárovaného hostitele. Při ručním párování nech na serveru běžet pomocníka. Při automatickém připojení nech otevřenou aplikaci. Po restartu serveru nebo ukončení pomocníka opakuj párování pod stejným účtem se stejnou adresou serveru a režimem. Ověřené obrazy se nepřestavují. Před odpojením v aplikaci nejprve zastav běžící počítače.

V pravém sloupci otevři **Computer → Bot’s computer**. **Wake** spustí počítač a **Open desktop** otevře živou plochu Xfce. **Take control** zapne myš a klávesnici. **Release control**, Escape nebo přepnutí do jiné aplikace vrátí režim sledování. V jednu chvíli může ovládat plochu jen jedno okno vlastníka. Sledování udržuje počítač vzhůru. Pouhé otevření karty ani **Refresh** dobu běhu neprodlužují. Po zavření plochy se počítač při nečinnosti vypne. **Stop** ho zastaví rovnou.

Rozpracované soubory ulož do `/work`. Okna a dočasný domovský adresář při zastavení zaniknou. Hostitel nepotřebuje monitor ani grafické přihlášení. Přístup k internetu je ve výchozím nastavení vypnutý. Správce ho pro Docker zapne přes **Web access → Public HTTPS**. Oprávnění platí pro Chromium i terminál každého soukromého bota. Nepoužívej osobní účty. Starší verze bez živé plochy zobrazí jen snímek pracovního adresáře. V takovém případě aktualizuj server a aplikaci, připoj aktuálního pomocníka a potvrď sestavení nového obrazu.

Úložiště je v privátním adresáři `~/.local/state/boots-computer`, odděleném podle serveru a runtime. Uchovej soubor `.identity` pro bezpečné obnovení správy po výpadku. Hostitelská šablona určuje skutečné parametry stroje. Pokud přesahuje limity serveru, start se odmítne. Použij dohled služby a diskovou kvótu na celý adresář stavu. Samostatný vzdálený CLI adaptér má vlastní úložiště a oprávnění. Aktivní úlohu CLI ruš v chatu.

## Sandbox Chromia

Nová místní VM `boots-lab` při vytvoření nainstaluje profil AppArmor pro kontejnery Boots. Na linuxovém serveru s Dockerem a AppArmorem, který blokuje uživatelské jmenné prostory, musí profil jednorázově nahrát správce. Totéž platí pro starší místní VM. Ze zkontrolované složky `vm-runner/worker` na cílovém Linuxu s AppArmor 4 spusť jako správce následující příkazy. Nezasahují do výchozího profilu Dockeru.

```sh
sha256sum -c SOURCES.sha256
apparmor_parser -Q -T boots-worker-v1
install -o root -g root -m 0644 boots-worker-v1 /etc/apparmor.d/boots-worker-v1
apparmor_parser -r -T /etc/apparmor.d/boots-worker-v1
```

Na hostiteli bez AppArmoru profil neinstaluj. Pro Docker je potřeba vestavěný seccomp, podpora neprivilegovaných uživatelských jmenných prostorů a aktuální obraz. Při přechodu ze starší verze znovu sestav také případné obrazy KVM. Ověření přes **Settings → Computers → Host checks → Chromium sandbox** platí pro Docker. Po připojení ověří pomocník stránku `chrome://sandbox` v dočasném kontejneru bez sítě. Při selhání zůstane veřejný web vypnutý. Zkontroluj výpis jádra pro AppArmor a konfiguraci jmenných prostorů, potom hostitele znovu připoj.

Profil `chromium-seccomp.json` používá výchozí zákaz. Povoluje přesné kombinace příznaků `clone` pro jmenné prostory Chromia, `unshare` jen pro uživatelský prostor a `chroot` uvnitř tohoto prostoru. Pravidla platí pro celý kontejner. Běží pod UID 10001 s prázdnou sadou capabilities a se zapnutým `no-new-privileges`. Profil nepovoluje `mount`, `setns`, `ptrace` ani `process_vm_writev`. Stav Yama v Chromiu se řídí nastavením jádra hostitele. Boots jej nemění.

Profily vycházejí z [Moby seccomp](https://github.com/moby/profiles/blob/8c7b0d245fcc96dcb12ded02e1c2a976933cda90/seccomp/default.json), [Docker 26.1.5](https://github.com/moby/moby/blob/v26.1.5/profiles/seccomp/default.json) a [Moby AppArmor](https://github.com/moby/profiles/blob/8c7b0d245fcc96dcb12ded02e1c2a976933cda90/apparmor/template.go). Copyright The Moby Authors, [Apache License 2.0](LICENSE.moby). Pro Boots jsme zúžili seznam systémových volání a síťových rodin, doplnili podporu sandboxu Chromia a omezili oprávnění AppArmoru.

## 1. Kontrola a příprava správcem

Ze složky workeru spusť následující příkazy pod vyhrazeným účtem.

```sh
sha256sum -c SOURCES.sha256
python3 admin.py probe
python3 admin.py plan docker
python3 admin.py plan kvm
```

Probe pouze čte stav. Vrací JSON s architekturou, dostupnou RAM v MiB, Dockerem, ovladačem cgroups, KVM API, verzí QEMU, dostupností systemd uživatele a kontrolou kernelu, initrd a rootfs. První kontrola před sestavením oznámí chybějící soubory VM. Dostupnost souborů ani /dev/kvm sama nezaručuje, že bude start úspěšný.

Pro sestavení potřebuješ Linux, Python 3.11+, curl, Docker Engine 24+ s BuildKit na unix:///var/run/docker.sock a volné místo pro obraz i mezivrstvy. Na VFS mohou mezivrstvy zabrat desítky GB. Pro oba režimy vyžaduj podporu CPU, paměti a PID v cgroups v2. Pro běh KVM navíc potřebuješ x86_64, přístup ke KVM API 12, /usr/bin/qemu-system-x86_64 ve verzi alespoň 7.2 s podporou seccomp a funkční systemd --user s delegovanými řadiči CPU, RAM a PID včetně memory.swap.max. Vnořená virtualizace musí být povolena poskytovatelem hostitele. Pro běh již sestavené VM Docker potřeba není. Na cílový host přenes chráněný adresář vm-assets z důvěryhodného sestavení a nezávisle ověř jeho manifest.

### Co smí provést Boots

- V admin části zobraz výstup probe a plán pouze přihlášenému správci. Z backendu přijmi jen výběr docker či kvm. Operace agenta nepřijímají instalační parametry. Nepropojuj HTTP vstup přímo s shellem, souborovými cestami, Docker socketem ani argumenty správce.
- Chybějící **systémové balíky** instaluje správce v důvěryhodné konzoli. Plán uvádí pevný seznam pro Debian. Na Debianu 13 ověř podepsané APT zdroje a aktuální metadata pomocí apt-get update. Pro Docker zkontroluj apt-cache policy python3 curl docker.io. Pro KVM navíc zkontroluj apt-cache policy qemu-system-x86 systemd. Po kontrole kandidátních verzí a simulaci apt-get -s install spusť jen schválené balíky ve tvaru balík=verze s apt-get install --no-remove. APT musí ověřit podpisy metadat a hashe balíků, nevypínej ověřování. Pokud verze nestačí, zastav instalaci. Žádný krok skriptu nemění skupiny, repozitáře ani oprávnění. Žádné heslo do Boots.
- **Sestavení v uživatelském účtu** provede lokální CLI až po výslovném schválení konkrétního plánu administrátorem. Kontrolní součet plánu svazuje volbu backendu, architekturu, digest Debianu a obsah instalačních vstupů. Schválení je lokální potvrzení obsahu, nikoli autentizační token. Samotný soubor SOURCES.sha256 chrání proti změně dat jen při důvěryhodném doručení balíčku. V produkci distribuuj podepsané vydání a důvěryhodný manifest mimo zapisovatelný adresář aplikace.
- Pro případnou webovou správu ukládej volbu správce odděleně od agentů. Lokální oprávněný pomocník musí zkontrolovat identitu, roli, jednorázové schválení s expirací a hash lokálně přepočteného plánu. Do auditu zapisuj identitu správce, digest, režim a výsledek. Schválení v aplikaci se vztahuje jen na konkrétní sestavení Workeru.

## 2. Schválené sestavení

Vyber jeden z řádků. Nahraď text v uvozovkách hodnotou approval z odpovídajícího zkontrolovaného plánu. Nikdy automaticky nepotvrzuj právě vygenerovanou hodnotu.

```sh
python3 admin.py apply docker --approve 'schválený SHA-256 pro docker'
python3 admin.py apply kvm --approve 'schválený SHA-256 pro kvm'
```

Oba postupy lokálně vytvoří nebo aktualizují tag boots-worker:local. KVM navíc sestaví jádro, initramfs a 2 GiB read-only disk z obrazu guestu. Po kontrole SHA-256, verze jádra a formátu souborového systému vytvoří adresář vm-assets. Existující adresář nepřepíše. Pro aktualizaci použij novou složku vydání. Zkontroluj výstup probe a v adresáři vm-assets spusť sha256sum -c SHA256SUMS. Balíky z podepsaných Debian repozitářů se při sestavení mohou aktualizovat. Sestavení není bitově deterministické. Binární obrazy do repozitáře nepatří.

## 3. Spuštění a validace

Pro Docker použij příkazy z README. Pro KVM platí tento postup.

```sh
python3 admin.py probe
python3 test_limits.py
python3 test_vm.py
python3 test_cli.py --backend kvm
python3 test_pair.py --backend kvm --policy policy.kvm.json
echo '{"id":1,"agent":"check","op":"shell","cmd":"uname -r && id && df -h /work && ls /sys/class/net"}' | python3 worker.py --backend kvm --policy policy.kvm.json --state state-kvm
echo '{"id":2,"agent":"bench","op":"benchmark"}' | python3 worker.py --backend kvm --policy policy.kvm.json --state state-kvm
python3 worker.py --backend kvm --policy policy.kvm.json --state state-kvm
```

Poslední příkaz nech běžet. Pošli po jednom následující požadavky a vždy počkej na odpověď.

```jsonl
{"id":1,"agent":"check","op":"shell","cmd":"echo restored > note && cat /proc/sys/kernel/random/boot_id"}
{"id":2,"agent":"check","op":"status"}
```

Při běhu z druhého terminálu zkontroluj proces QEMU a jeho scope pomocí systemd-cgls --user a systemctl --user status. V odpovídajícím adresáři /sys/fs/cgroup zkontroluj cpu.max (poměr 1), memory.max (1342177280), memory.swap.max (0) a pids.max (128). Po 120 sekundách bez požadavku má proces zmizet. Pošli další dva řádky.

```jsonl
{"id":3,"agent":"check","op":"status"}
{"id":4,"agent":"check","op":"shell","cmd":"cat note && cat /proc/sys/kernel/random/boot_id"}
```

Očekávej running=false, potom text restored a jiné boot ID. Při aktivní úloze není agent vypnut. Při nedostatku prostředků dostaneš capacity, při souběhu pro stejného agenta busy. Před spuštěním QEMU se kontrolují skutečné hodnoty limitů v cgroup dané scope. Nesplnění ukončí start. Přepínač --trusted-lab-no-cgroups je s KVM zakázán. Žádný automatický přechod do Dockeru ani do emulace.

## Jak VM funguje

QEMU má vlastní Linux, read-only disk bez hostitelských sdílených adresářů, žádné síťové rozhraní kromě loopbacku a binární protokol virtio-serial přes roury. Příkazy se spouštějí jako UID 10001 s no_new_privs. CPU v millicores se zaokrouhluje nahoru pro počet vCPU a časovou kvótu vynucuje host. QEMU dostane pouze minimální prostředí, seccomp, vlastní skupinu procesů a signál při zániku rodiče. Kvóta VM zahrnuje rezervu 256 MiB pro proces QEMU. Paměť navíc nezaručuje konkrétní výkon.

Ukládá se stejný omezený TAR jako v Dockeru. Po uložení se při stopu ukončí QEMU signálem TERM a v případě potřeby KILL. Při novém startu se obnoví soubory a spustí čistý OS. Po vypnutí nezůstávají aktivní guest procesy. Profil Chromia je jednorázový. Web zůstává omezen na statický obsah z povolených HTTPS domén. Benchmark měří procesy uvnitř guestu, výsledek nezahrnuje plnou spotřebu hostitelského QEMU. Pro kapacitní plánování sleduj i memory.peak a cpu.stat jeho scope.

## Ověření v původním laboratorním balíčku Worker v2

- Docker prošel znovu přes JSONL v laboratorním režimu, včetně paralelní dvojice, obnovy, idle, HTTPS přenosu a exportu. V běžném režimu byl bez cgroups odmítnut.
- Pět offline testů ověřilo sestavení argumentů QEMU, kontrolu limitů a poškozených souborů, rámce, odmítnutí bez KVM a simulovaný lifecycle. Nesprávný souhlas s instalací byl odmítnut bez sestavení.
- Oddělený test QEMU s **čistě softwarovou emulací TCG** použil Linux 6.1.0-59-amd64, 1024 MiB RAM, UID 10001, 32 MiB tmpfs a pouze lo. Prošel přenos přes virtio-serial, shell, vykreslení lokálního HTML, PNG 5349 B a přenos a rozbalení TAR 20480 B. Pro pomalou emulaci byl aktualizovaný skript Chromia dodán přes pracovní prostor. Ve výsledném balíčku je oprava zapracovaná do sestavení. Při testu byl sériový výpis nasměrován do diagnostického souboru. Následně bylo zobecněno vyhledání jediného portu guestu.
- **Neověřeno** zůstává skutečné KVM, delegované cgroups pod systemd, finální sestavení přes schválený apply, měření KVM, živá integrace s Boots a privilegovaná instalace balíků. Sandbox neměl /dev/kvm ani uživatelský systemd. Žádný systémový balík se na uživatelův server neinstaloval. Prototyp s Chromiem bez vnitřního sandboxu před nasazením pro cizí kód vyžaduje bezpečnostní audit a oddělený účet hypervizoru.

Technické podklady najdeš v dokumentaci [KVM API](https://docs.kernel.org/virt/kvm/api.html), [startu Linuxu přes QEMU](https://www.qemu.org/docs/master/system/linuxboot.html), [parametrů QEMU](https://www.qemu.org/docs/master/system/invocation.html) a [izolace procesu QEMU](https://www.qemu.org/docs/master/system/security.html).
