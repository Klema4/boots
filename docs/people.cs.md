# Boots pro více lidí

*[English](people.md)*

## Připojení k serveru

Při prvním spuštění vytvoří `boots-server setup` účet správce. Do aplikace Boots Companion zadejte adresu serveru a jednorázový kód z instalace. Platí 15 minut. V **Settings → Account** si nastavte jméno a profilovou ikonu. Ostatní uvidí i krátký identifikátor, podle kterého rozeznají lidi se stejným jménem.

| Co potřebujete | Jak postupovat |
|---|---|
| Pozvat dalšího člověka | V části **Server access** zvolte **Copy invitation**. Pošlete adresu serveru a kód soukromě. Příjemce má 24 hodin na připojení přes **Connect**. Dostane vlastní účet a soukromého bota. |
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

## OpenRouter a výběr modelů

Správce v **Settings → Models** zapne **Limit server models**, vybere jeden nebo více modelů a potvrdí je přes **Save access**. Bez tohoto omezení lze se serverovým klíčem použít celý katalog. Pokud dříve nastavený model už není povolený, server použije povolený výchozí model chatu nebo první model ze seznamu.

V **Settings → Models** můžete přes **Add key** uložit více pojmenovaných klíčů pro svůj účet. V soukromém chatu vyberte klíč a model přes ikonu vedle odesílání, na telefonu přes **+ → Models**. Při chybě osobního klíče se požadavek automaticky neopakuje na účet serveru. Server ukládá klíče šifrovaně a při volání OpenRouteru je dešifruje. Používejte jen server, kterému důvěřujete.

## Vlastní předplatné

Pro použití z telefonu zapněte na počítači v **Settings → Models → Use on my phone** vybrané poskytovatele. Na telefonu spárovaném se stejným účtem otevřete soukromý chat a přes **+ → Models** vyberte poskytovatele v části **On your computer**. Počítač musí být vzhůru a Boots musí běžet. Přihlášení zůstává na počítači. Server přes toto spojení může posílat požadavky, proto ho zapínejte jen na důvěryhodném serveru.

V soukromém chatu klikněte na logo vedle tlačítka pro odeslání. Vyberte model v nabídce Codexu, Claude Code nebo Antigravity. Fajfka označuje aktivní model. Kliknutím na nadpis můžete skupinu sbalit. Výběr se pro daného bota uloží na tomto počítači i po restartu. Položkou **Boots server** se vrátíte k modelu na serveru.

Přes **Sign in** spustíte přihlášení u poskytovatele. Pokud se prohlížeč neotevře, v **Provider settings** zkopírujte přes **Copy command** příkaz, spusťte ho v terminálu a klikněte na **Refresh**. Přes **Retry** lze znovu načíst nabídku modelů. V **Settings → Models** lze zadat i vlastní identifikátor modelu a uložit ho přes **Apply**.

Při každé odpovědi dostane bot identifikátor vybraného modelu. Pokud u Antigravity necháte automatický výběr, nástroj přesný výchozí model neuvádí. Pro jeho určení vyberte konkrétní položku.

Boots používá oficiální nástroj poskytovatele na vašem počítači. Přihlášení v desktopové aplikaci poskytovatele nemusí platit i pro jeho příkazový řádek. Před odesláním zkontrolujte aktivní účet, tarif a případné placené kredity. U Antigravity lze posílat jen text. Codex a Claude Code dostanou i obrázky přiložené k aktuální zprávě.

Přihlášení zůstává u poskytovatele. Server Boots ukládá zprávy a předává aplikaci kontext chatu včetně instrukcí, vybraných vzpomínek a výsledků nástrojů. Aplikace jej posílá zvolenému poskytovateli. Při změně poskytovatele tak může nový poskytovatel dostat i dřívější zprávy. Odpověď se zobrazí po dokončení. Při zastavení zůstávají provedené akce v platnosti.

Sdílení bota nezpřístupní vaše předplatné ostatním. Sdílené chaty a naplánované úlohy používají server. Pokud jste bota začali sdílet, přepněte ho na **Boots server**. Odhlášení z Boots vymaže výběr poskytovatele na zařízení a ponechá přihlášení v nástrojích poskytovatelů.

## Připojení v reálném čase

Aktualizujte server i aplikaci. Boots Companion otevírá jedno spojení na `/v1/live` přes WSS pro HTTPS nebo WS pro HTTP. Změny chatů, reakcí, profilů a sdílení oznamuje server. Obsah si aplikace načítá přes API podle aktuálních práv. Při výpadku se pokusí znovu připojit po 1, 2, 4 a dalších sekundách až do intervalu 30 sekund. Po připojení obnoví seznam botů a otevřený chat.

Při použití vlastního předplatného na počítači se pro každou zprávu otevírá další spojení na `/v1/sessions/{id}/desktop`. Pro telefon počítač udržuje spojení na `/v1/models/desktop/{provider}`. Pokud používáte vlastní reverzní proxy, povolte na všech třech cestách WebSocket Upgrade a předávání hlavičky Authorization. Caddy z instalátoru to dělá samo.

## Nastavení registrací

Správce najde **Server access** na počítači v **Settings → Account**, na mobilu přímo v **Settings**. Přepínač **Public registration** určuje, kdo si může založit účet.

- **Private** je výchozí režim. Noví členové potřebují pozvánku.
- **Public** dovolí registraci každému, kdo zná adresu serveru a případné heslo. Nový člen získá vlastní účet a přístup k botům sdíleným s celým serverem včetně jejich historie. Soukromé chaty zůstanou soukromé.

Změna se projeví ihned a zůstane uložená i po restartu. Návrat do soukromého režimu zachová účty, pozvánky od správce a kódy pro další zařízení. Zruší rozpracované veřejné registrace vydané od aktualizace serveru.

Pokud chcete registraci podmínit heslem, přidejte ho do `~/boots/.env` a spusťte `~/boots/boots restart`. Při instalaci bez Dockeru patří do `secrets.env`.

```dotenv
BOOTS_JOIN_PASSWORD=SEM_VLOZTE_NAHODNE_HESLO
```

Heslo nahraďte náhodnou hodnotou, například výstupem `openssl rand -hex 24`. Server vyžaduje alespoň 16 bajtů. Pokud řádek s heslem vynecháte, může si při povolených registracích účet vytvořit kdokoli s přístupem k serveru.

`BOOTS_ALLOW_REGISTRATION` určuje výchozí režim, dokud správce poprvé nepoužije přepínač. Na starších instalacích se při chybějící volbě použije původní `BOOTS_PAIRING_AUTO_APPROVE`. Poté má přednost volba uložená v databázi.

Počet účtů a botů nemá pevný limit. Kapacitu ovlivňují disk, paměť, souběžné zápisy do SQLite a limity poskytovatele modelu. U serverového modelu všichni používají rozpočet stejného serveru. Před veřejnou registrací nastavte u poskytovatele limit útraty a na vstupu omezení četnosti požadavků.

## Vlastní doména, aktualizace a zálohy

Instalátor nastaví doménu i HTTPS za vás. Postup, nastavení a řešení potíží najdete v anglickém [návodu k serveru](server.md). Nejčastější příkazy na serveru:

```bash
~/boots/boots pair      # nový kód a QR kód pro účet správce
~/boots/boots update    # nejnovější verze, chaty zůstanou
~/boots/boots backup    # záloha chatů a nastavení do jednoho souboru
```

Když se nikdo nemůže přihlásit k jinému účtu, správce stroje vypíše účty a vytvoří pro správný z nich kód:

```bash
cd ~/boots
docker compose exec -u boots boots-server boots-server accounts
docker compose exec -u boots boots-server boots-server accounts --device-code UUID_UCTU
```

Instalaci serveru s daty nikdy nespouštějte znovu přes `boots-server setup`, přepsala by konfiguraci.
