# Boots Worker 2 • Docker a QEMU/KVM

**Začni souborem [SETUP.md](SETUP.md)**. Popisuje volbu režimu správcem, kontrolu serveru, sestavení a ověření KVM. Výchozí režim Docker zachovává první verzi API. Níže uvádíme postup a naměřené výsledky pro Docker.

Lokální prototyp pro **důvěryhodné příkazy a důvěryhodné weby**. Používá Debian, Chromium přes CDP, sh, Python, jq, file a zip. Nepotřebuje cloudový účet, tokeny ani publikované porty. Každý aktivní agent dostane podle volby správce vlastní kontejner nebo vlastní proces QEMU s Linuxem. Vypnutému agentovi zůstane jen archiv a exporty.

## Ruční spuštění Dockeru

Linux, Python ≥ 3.11 bez dalších knihoven, aktuální curl, Docker Engine na lokálním socketu /var/run/docker.sock, cgroups v2 s delegovanými řadiči CPU, paměti a procesů. Příkazy spouštěj z adresáře `vm-runner/worker`. Pro sestavení image a webovou část testu je třeba přístup na internet.

```sh
sha256sum -c SOURCES.sha256
python3 admin.py probe
python3 admin.py plan docker
# Až po ruční kontrole plánu podle SETUP.md
python3 admin.py apply docker --approve '<schválený SHA-256>'
python3 test_limits.py
python3 test_cli.py
python3 test_pair.py
echo '{"id":1,"agent":"demo","op":"shell","cmd":"id && echo ahoj > pozdrav.txt"}' | python3 worker.py
echo '{"id":2,"agent":"demo","op":"export","name":"pozdrav.txt"}' | python3 worker.py
echo '{"id":3,"agent":"mereni","op":"benchmark"}' | python3 worker.py
```

Na stroji bez cgroups se běžný režim odmítne spustit. **Pouze v izolované testovací laboratoři s vlastními pevnými příkazy** lze připojit přepínač `--trusted-lab-no-cgroups` k worker.py, test_cli.py a test_pair.py. Tím se výslovně ruší ochrana CPU, RAM i počtu procesů. Nepoužívej jej pro běžný server ani pro odpovědi modelu.

## Rozhraní pro Boots

[Rust adaptér](../../server/examples/worker_bridge.rs) drží jeden podproces přes Tokio se vstupní a výstupní rourou. Podrobnosti uvádí [protokol runneru](../../server/runner-protocol.md). Pro lokální zkoušku spusť `python3 worker.py` v terminálu. Piš po jednom řádku, vždy počkej na odpověď. Ctrl+D ukončí sezení.

```jsonl
{"id":1,"agent":"adam-1","op":"status"}
{"id":2,"agent":"adam-1","op":"browse","url":"https://example.com/","name":"page.png"}
{"id":3,"agent":"adam-1","op":"download","url":"https://example.com/","name":"example.html"}
{"id":4,"agent":"adam-1","op":"shell","cmd":"file page.png && wc -c example.html"}
{"id":5,"agent":"adam-1","op":"export","name":"page.png"}
{"id":6,"agent":"adam-1","op":"stop"}
{"id":7,"agent":"adam-1","op":"shell","cmd":"ls -lh"}
```

- Server musí po autorizaci přidělit vlastní unikátní ID pro dvojici vlastník a agent. Vstup JSONL je privilegovaný. Sám neověřuje vlastníka. Nepředávej modelu možnost volit ID, cesty hostitele, příznaky procesu ani politiku. Žádné tajné údaje do příkazu či URL.
- Jeden JSON objekt na řádek do 16 KiB, odpovědi páruj podle id. Různí agenti mohou odpovědět v jiném pořadí. Při `busy` už stejný agent pracuje nebo se vypíná. Při `capacity` je vyčerpaný limit. Použij omezené opakování s odstupem. Výstup shellu má strop 64 KiB včetně stderr. Kontroluj i `result.exit`.
- První práce spustí prostředí, status ani stop ho nebudí. Jeden proces vlastní privátní adresář `--state` (výchozí state, režim 0700, zámek flock). Slot se rezervuje před spuštěním. Úklid přeskakuje rozpracované úlohy. Po posledním dokončení běží čas nečinnosti. Stop, EOF a SIGTERM vedou k ukončení kontejneru včetně jeho procesů. Po tvrdém pádu řadiče uklidí zbylé běžící kontejnery až další spuštění se stejnou cestou. Na serveru zajisti dohled nad řadičem.
- Po každém dokončeném shellu (včetně nenulového návratového kódu), stažení a vykreslení se /work uloží atomickým přejmenováním TAR. Archiv se rozbaluje výlučně v novém kontejneru. Timeout či chyba ukládání ukončí kontejner a ponechá poslední platnou verzi. Bez podpory úloh na pozadí. Přetrvají soubory v /work, ztratí se procesy, proměnné a /tmp. Chromium má čistý dočasný profil při každém vykreslení. Cookies ani přihlášení se nepřenesou.
- Web používá HTTPS GET přes hostitelský curl, jen přesná povolená DNS jména, veřejné IPv4, přímé spojení s připnutou IP, kontrola TLS, bez přesměrování, max. 4 MiB. Při nastavené proxy musí stejná omezení vynutit i důvěryhodná proxy, která sama řeší DNS. Do seznamu patří pouze kontrolované veřejné servery. Chromium je offline, z odpovědi vrátí text, odkazy a PNG 1024 × 768. CSP omezuje skripty a externí obsah. Interaktivní weby s JavaScriptem, externí CSS, formuláře a přihlášení nejsou podporovány.
- Export čte jediný běžný soubor do 4 MiB bez následování odkazů, do nového náhodného souboru .bin. Vrátí lokální cestu, počet bajtů a SHA-256. Server má obsah doručit jako přílohu jen vlastníkovi a poté odebrat spotřebovaný soubor. Přílohy nikdy automaticky nespouštěj. Limit je 16 čekajících exportů na agenta.

## Trezor v počítači bota

Spárovaný Docker podporuje od 0.2.1 také [chráněné proměnné prostředí](../../docs/vault.md#use-postgresql-on-a-bots-computer). Správce povoluje přístup odděleně od webu. Pro tento režim je třeba znovu sestavit image. Běžný shell běží pod UID 10001, jednorázový klient s přihlašovacími údaji pod UID 10002. Hostitele Dockeru i správce serveru je nutné považovat za důvěryhodné. Samostatné JSONL rozhraní a KVM tento režim nenabízejí.

Na testovacím Linuxu lze z kořene repozitáře spustit `python3 -I server/tests/computer_vault_docker.py boots-worker:local`. Test používá dočasnou instanci PostgreSQL, testovací TLS certifikát a lokální HTTPS odpověď.

## Nastavení správce

Uprav `policy.json` a restartuj řadič nebo použij `--policy cesta.json`. Jedna šablona určuje limity **každého** sandboxu v této instanci.

| Klíč | Výchozí | Vynucení |
|---|---:|---|
| cpu_milli | 1000 | 1 jádro časovou kvótou Dockeru |
| ram_mib | 768 | paměť kontejneru, stejný limit memory-swap |
| work_mib | 32 | tmpfs /work, 1024 inodů, stejný strop i pro TAR včetně hlaviček |
| idle_s | 120 | od konce poslední úlohy |
| job_s | 20 | práce včetně přenosu a uložení, po startu a obnově |
| max_running | 2 | současné aktivní kontejnery včetně startujících |
| budget_milli, budget_mib | 2000, 1536 | součet přidělených kvót jedné instance |
| reserve_mib | 512 | odečte se od RAM Dockeru a kontroluje se MemAvailable před startem |
| allowed_hosts | example.com | přesná jména, prázdný seznam zakáže web |

Nejvýše 256 procesů a vláken dohromady v běžném režimu Dockeru, 128 MiB /tmp a 64 MiB /dev/shm. Start má samostatný timeout 90 s, obnova 30 s. Kapacita je minimum počtu slotů a celých přídělů CPU a paměti po rezervě. Například při 768 MiB na sandbox a rozpočtu 1536 MiB se vejdou dva, při rozpočtu 767 MiB žádný. Kontrola rezervy je okamžitý test, nezamyká RAM pro jiné služby. Pro společný rozpočet používej jedinou instanci. Zohledni i paměť řadiče při kopírování archivů, dočasně dvě verze archivu, exporty, cache a metadata Dockeru. Pro mnoho uložených agentů musí správce nastavit samostatnou diskovou kvótu na adresář stavu a retenci.

## Co bylo ověřeno v Dockeru

V cloudovém sandboxu byl použit rootless Docker 29.9.2, Debian bookworm a Chromium 156.0.8078.159. Běžný režim správně odmítl Docker s CgroupDriver=none. Skutečné kontejnery se testovaly s výslovnou laboratorní výjimkou. Vynucení CPU, RAM a PID na cgroups a provoz microVM nebylo možné ověřit. Konfigurace cgroups a kontrola hraničních hodnot mají samostatný simulovaný test. Pro reálné ověření spusť testy výše bez laboratorního přepínače. Závislosti image se aktualizují při novém sestavení.

Následující výsledky pocházejí z laboratorního měření příkazem benchmark v původním balíčku Worker v2. Běží na novém ID, bez webu, a kontejner po měření odstraní. Vzorkuje /proc přibližně po 50 ms a nezahrnuje vzorkovací proces, řadič, Docker ani čas startu kontejneru. PSS rozpočítává sdílené stránky. Součet RSS je započte vícekrát. Krátké špičky mohou vzorkům uniknout.

| Stav | Naměřená paměť procesů PSS | CPU a doba |
|---|---:|---|
| Běžící kontejner bez Chromia | 1,23 MiB | 0,00 CPU s za 3,046 s při rozlišení čítačů |
| 3 samostatná spuštění Chromia, jednoduché HTML a PNG | špičky 388–405 MiB | 1,02–1,62 CPU s za 0,419–0,661 s na úlohu, průměrně 2,44–2,53 jádra bez kvóty |
| Po odstranění | žádné procesy sandboxu | zůstává řadič, data a případně cache |

Sdílený image má 803 181 329 bajtů (766 MiB), zapisovatelná vrstva měla 0 B a dočasné svazky v benchmarku do 2,07 MiB. V testu malého souboru zabral uložený TAR 10 240 B. Pro web s těžkým obsahem ani rychlost při kvótě jednoho jádra tyto hodnoty nejsou předpovědí.

## Hranice izolace

Docker sdílí jádro hostitele. Používáme neprivilegované UID, odstraněné capabilities, no-new-privileges, read-only rootfs, žádné bind mounty, síť ani Docker socket v kontejneru. Chromium spouštíme s vlastním [sandboxem](SETUP.md#sandbox-chromia) v grafickém i bezokenním režimu. Veřejný web je v Boots dostupný jen volitelně přes filtrovanou HTTPS proxy. Bezpečnostní souvislosti popisují [Docker Engine](https://docs.docker.com/engine/security/), [rootless cgroups](https://docs.docker.com/engine/security/rootless/tips/), [Playwright](https://playwright.dev/docs/docker) a [OWASP k SSRF](https://cheatsheetseries.owasp.org/cheatsheets/Server_Side_Request_Forgery_Prevention_Cheat_Sheet.html).

Pro VM používá tato verze QEMU/KVM a virtio-serial. Nasazení pro nedůvěryhodné uživatele vyžaduje samostatný bezpečnostní audit.
