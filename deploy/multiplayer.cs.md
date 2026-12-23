# Boots pro více lidí

## Připojení k serveru

Při prvním spuštění vytvoří `boots-server setup` účet správce. Do aplikace Boots Companion zadejte adresu serveru a jednorázový kód z instalace. Platí 15 minut. V **Settings → Account** si nastavte jméno a profilovou ikonu. Ostatní uvidí i krátký identifikátor, podle kterého rozeznají lidi se stejným jménem.

| Co potřebujete | Jak postupovat |
|---|---|
| Pozvat dalšího člověka | Správce zvolí **Settings → Account → Copy invitation**. Pošlete adresu serveru a kód soukromě. Příjemce má 24 hodin na připojení přes **Connect**. Dostane vlastní účet a soukromého bota. |
| Připojit druhý počítač ke svému účtu | Zvolte **Copy my device code**. Do 15 minut použijte kód na druhém počítači. Kód poskytuje plný přístup k vašemu účtu včetně práv správce, pokud je máte. |
| Založit účet bez pozvánky | Na přihlašovací obrazovce zvolte **Create a new account**, zadejte případné heslo serveru a stiskněte **Register**. Server musí registrace povolit. |

Každý kód funguje jednou. Heslo serveru slouží pouze k registraci. Při dalším spuštění aplikace používá uložený přístupový token s platností 90 dní. Před odhlášením si připravte nový kód nebo si ponechte přihlášené druhé zařízení.

## Kdo uvidí moje zprávy

V hlavičce chatu klikněte na ikonu sdílení nebo v nabídce bota vyberte **Share bot**. Na kartě **Sharing** klikněte vedle jména člena na **Share**. V delším seznamu můžete hledat podle jména nebo ID. Příjemci se bot objeví po oznámení ze serveru přes WebSocket.

Pokud člen na serveru ještě nemá účet, správce mu může přes **Copy invite code** vytvořit pozvánku na 24 hodin. Spolu s kódem mu předejte adresu serveru. Po připojení mu na kartě **Sharing** přidělte přístup k vybranému botovi.

Jméno, avatar, instrukce a modely bota upravíte v samostatném okně **Bot settings**. Otevřete ho z profilu bota, z jeho nabídky nebo z pravého panelu. Pro zkopírování přepisu aktuálního chatu použijte **Copy transcript** v pravém panelu.

**Sdílení zpřístupní i celou dosavadní historii, obrázky, přílohy ve zprávách a uloženou paměť bota.** Pro tým bez starší historie vytvořte nového bota. Osobní instrukce, paměť účtu pro všechny boty a konektory se při společném chatování nepoužívají. Jejich obsah už ale může být součástí dřívějších odpovědí. Do instrukcí bota neukládejte tajné údaje.

- Členové mohou otevírat i zakládat společné chaty, psát, reagovat a přidávat vzpomínky. Vlastník spravuje přístup a nastavení a může mazat chaty a vzpomínky.
- **Remove** odebere přístup. Dříve stažené kopie tím nezmizí.
- Správce může u svého bota zapnout **Everyone on this server** a potvrdit volbu přes **Share with everyone**. Přístup automaticky získají i budoucí členové. Po vypnutí zůstávají platná individuální oprávnění označená **Direct access**.
- Zpráva uživatele se ostatním zobrazí po uložení. Odpověď bota uvidí po jejím dokončení. V jednom chatu může probíhat jedna odpověď. Při souběhu vyčkejte na dokončení a zprávu po kontrole odešlete znovu.

## Vlastní předplatné

V soukromém chatu klikněte na logo vedle tlačítka pro odeslání. Vyberte model v nabídce Codexu, Claude Code nebo Antigravity. Fajfka označuje aktivní model. Kliknutím na nadpis můžete skupinu sbalit. Výběr se pro daného bota uloží na tomto počítači i po restartu. Položkou **Boots server** se vrátíte k modelu na serveru.

Přes **Sign in** spustíte přihlášení u poskytovatele. Pokud se prohlížeč neotevře, v **Provider settings** zkopírujte přes **Copy command** příkaz, spusťte ho v terminálu a klikněte na **Refresh**. Přes **Retry** lze znovu načíst nabídku modelů. V **Settings → Models** lze zadat i vlastní identifikátor modelu a uložit ho přes **Apply**.

Při každé odpovědi dostane bot identifikátor vybraného modelu. Pokud u Antigravity necháte automatický výběr, nástroj přesný výchozí model neuvádí. Pro jeho určení vyberte konkrétní položku.

Boots používá oficiální nástroj poskytovatele na vašem počítači. Přihlášení v desktopové aplikaci poskytovatele nemusí platit i pro jeho příkazový řádek. Před odesláním zkontrolujte aktivní účet, tarif a případné placené kredity. U Antigravity lze posílat jen text. Codex a Claude Code dostanou i obrázky přiložené k aktuální zprávě.

Přihlášení zůstává u poskytovatele. Server Boots ukládá zprávy a předává aplikaci kontext chatu včetně instrukcí, vybraných vzpomínek a výsledků nástrojů. Aplikace jej posílá zvolenému poskytovateli. Při změně poskytovatele tak může nový poskytovatel dostat i dřívější zprávy. Odpověď se zobrazí po dokončení. Při zastavení zůstávají provedené akce v platnosti.

Sdílení bota nezpřístupní vaše předplatné ostatním. Sdílené chaty a naplánované úlohy používají server. Pokud jste bota začali sdílet, přepněte ho na **Boots server**. Odhlášení z Boots vymaže výběr poskytovatele na zařízení a ponechá přihlášení v nástrojích poskytovatelů.

## Připojení v reálném čase

Aktualizujte server i aplikaci. Boots Companion otevírá jedno spojení na `/v1/live` přes WSS pro HTTPS nebo WS pro HTTP. Změny chatů, reakcí, profilů a sdílení oznamuje server. Obsah si aplikace načítá přes API podle aktuálních práv. Při výpadku se pokusí znovu připojit po 1, 2, 4 a dalších sekundách až do intervalu 30 sekund. Po připojení obnoví seznam botů a otevřený chat.

Při použití vlastního předplatného se pro každou zprávu otevírá další spojení na `/v1/sessions/{id}/desktop`. Pokud používáte vlastní reverzní proxy, povolte na obou cestách WebSocket Upgrade a předávání hlavičky Authorization. Pro konfiguraci Caddy níže stačí stávající reverse_proxy.

## Nastavení registrací

Ve výchozím stavu fungují jen pozvánky. Pro vlastní instalaci upravte soubor `secrets.env` používaný službou. V Docker Compose nastavte stejné proměnné v prostředí při spuštění kontejneru.

```dotenv
BOOTS_ALLOW_REGISTRATION=true
BOOTS_JOIN_PASSWORD=SEM_VLOZTE_NAHODNE_HESLO
```

Heslo nahraďte náhodnou hodnotou, například výstupem `openssl rand -hex 24`. Server vyžaduje alespoň 16 bajtů. Pokud řádek s heslem úplně vynecháte, může si při povolených registracích účet vytvořit kdokoli s přístupem k serveru. Pro uzavřený server ponechte `BOOTS_ALLOW_REGISTRATION=false`. Na starších instalacích se při chybějící nové volbě použije původní `BOOTS_PAIRING_AUTO_APPROVE`. Po změně restartujte službu nebo znovu vytvořte kontejner.

Počet účtů a botů nemá pevný limit. Kapacitu ovlivňují disk, paměť, souběžné zápisy do SQLite a limity poskytovatele modelu. U serverového modelu všichni používají rozpočet stejného serveru. Před veřejnou registrací nastavte u poskytovatele limit útraty a na vstupu omezení četnosti požadavků.

## Vlastní doména a HTTPS v Docker Compose

1. Na VPS s veřejnou IP nainstalujte Docker s Compose a naklonujte projekt. Příkazy níže spouštějte z kořene repozitáře.
2. V DNS přidejte záznam A pro `bot.example.com` na veřejnou IPv4 serveru. AAAA přidejte pouze při funkčním IPv6. Ve firewallu povolte příchozí TCP 80 a 443. Doma přesměrujte stejné porty na server v místní síti. Za CGNAT budete potřebovat veřejnou adresu, tunel nebo VPS.
3. Nahraďte obsah `deploy/Caddyfile` následujícím blokem a dosaďte vlastní doménu. Caddy běží v samostatném kontejneru, takže používá jméno služby. Port 8080 ponechte dostupný pouze lokálně.

```caddyfile
bot.example.com {
    reverse_proxy boots-server:8080
}
```

4. Spusťte služby. Při prvním spuštění můžete do prostředí přidat `OPENROUTER_API_KEY`. Bez něj server používá testovací odpovědi.

```bash
export BOOTS_PUBLIC_URL=https://bot.example.com
export BOOTS_ALLOW_REGISTRATION=false
docker compose -f deploy/docker-compose.yml up -d --build
docker compose -f deploy/docker-compose.yml logs boots-server
curl -fsS https://bot.example.com/health
```

5. Počkejte na odpověď `ok` a použijte instalační kód z logu. Log obsahuje citlivé údaje. Nesdílejte ho. Při problémech zkontrolujte DNS, dostupnost portů a `docker compose -f deploy/docker-compose.yml logs caddy`. Vydání a obnovu certifikátu zajišťuje [Caddy](https://caddyserver.com/docs/automatic-https). Podrobnosti popisuje [návod k reverzní proxy](https://caddyserver.com/docs/quick-starts/reverse-proxy).

Při nativní instalaci s Caddy na stejném stroji nahraďte cíl proxy hodnotou `127.0.0.1:8080`. V `secrets.env` nastavte `BOOTS_PUBLIC_URL=https://bot.example.com` a ponechte `BOOTS_LISTEN=127.0.0.1:8080`.

## Aktualizace a obnova přístupu

Před aktualizací zastavte službu a zálohujte datový adresář včetně SQLite a konfigurace. Zachovejte původní `BOOTS_JWT_SECRET` o délce alespoň 32 bajtů. Migrace zachová účty, boty a zprávy. Dosavadní instalační účty označené „Setup device“ získají roli správce. Staré šestimístné kódy přestanou fungovat. Již vydané tokeny platí do vypršení při zachování podpisového klíče.

Pokud kód vypršel, správce stroje může vygenerovat nový. Ověřte totožnost žadatele a použijte správné ID ze seznamu. Opětovné spuštění instalace by přepsalo konfiguraci.

```bash
docker compose -f deploy/docker-compose.yml exec boots-server boots-server accounts
docker compose -f deploy/docker-compose.yml exec boots-server boots-server accounts --device-code UUID_UCTU
```

Na nativním serveru použijte přímo `boots-server accounts` a `boots-server accounts --device-code UUID_UCTU` se stejným `BOOTS_ENV_FILE` jako běžící služba.
