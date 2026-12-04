# RealmKeeper: FAQ und Fehlerbehebung

[English version](faq.md) · [Version française](faq.fr.md) · [Versión en español](faq.es.md)

Jede Fehlermeldung im Launcher hat einen Link **Hilfe** zum passenden
Abschnitt unten. Wenn dir hier nichts hilft, nutze **Problem melden** unten
im Launcher. Klicke vorher auf **Diagnose kopieren** und füge sie in die
Meldung ein: Deine persönlichen Ordner sind darin ausgeblendet.

- [Bevor du anfängst](#start)
- [Der Spielordner](#client)
- [Installationsort und Speicherplatz](#location)
- [Virenschutz und fehlende Serverdateien](#antivirus)
- [Ports und andere Server](#ports)
- [Downloads und Internet](#network)
- [Eine unterbrochene oder fehlgeschlagene Änderung](#operations)
- [Server, die nicht starten](#servers)
- [Sicherungen und Wiederherstellungen](#backups)
- [Mehrere Realms, Umzug auf einen anderen Computer](#realms)
- [Auf einem anderen Computer spielen](#handoff)
- [Im lokalen Netzwerk spielen](#lan)
- [Steam Deck und Spielmodus](#steam-deck)
- [Spielleiter-Bereich und Accounts](#gm)
- [Für Fortgeschrittene: die Datenbank des Realms](#database)
- [Etwas anderes](#other)

<a id="start"></a>
## Bevor du anfängst

- **Was brauche ich?** Windows 10 oder 11 (64 Bit), etwa 10 GB freien
  Speicherplatz pro Realm und deinen eigenen World-of-Warcraft-Client für
  die gewünschte Version (3.3.5a, Build 12340, für Wrath of the Lich King).
  Der Launcher lädt den Spielclient nie herunter und gibt ihn nie weiter.
- **Brauche ich Administratorrechte?** Nein. Alles wird in deinem
  Benutzerordner oder im gewählten Ordner installiert. Nur die optionale
  Firewall-Regel für das Spiel im lokalen Netzwerk fragt nach erhöhten
  Rechten.
- **Wird das Spiel verändert?** Der Launcher schreibt die Adresse des
  Realms und fügt nur die Dateien der Moduloptionen hinzu, die du
  einschaltest (zum Beispiel einen Client-Patch oder das Add-on MultiBot).
  Diese Dateien werden entfernt, wenn du die Option ausschaltest. Deine
  eigenen Dateien werden beiseitegelegt und wieder zurückgelegt.

<a id="client"></a>
## Der Spielordner

- **„In diesem Ordner wurde kein Spiel gefunden“**: Wähle den Ordner, der
  `Wow.exe` enthält, nicht seinen Ordner `Data` und keine Verknüpfung. Der
  Launcher sucht das Spiel auch selbst auf diesem Computer und schlägt vor,
  was er findet (**Diesen Client verwenden**).
- **„Dieses Spiel ist Build …“**: Jeder Realm braucht genau eine
  Client-Version (3.3.5a ist Build 12340). Andere Builds können sich nicht
  verbinden.
- **„Der Launcher kann in diesem Spielordner nicht schreiben“**: Spiele
  unter `C:\Program Files` sind von Windows geschützt. Verschiebe den
  Spielordner woandershin (zum Beispiel `C:\Spiele`) und wähle ihn erneut.
- **„Eine Datei in deinem Spielordner würde ersetzt“**: Die Details nennen
  die Datei. Verschiebe sie aus dem Spielordner (behalte sie, wenn sie dir
  gehört) und versuche es erneut.
- **„Eine Spieldatei wird gerade verwendet“**: Schließe das Spiel und
  versuche es erneut.

<a id="location"></a>
## Installationsort und Speicherplatz

- **Welchen Ordner soll ich wählen?** Einen leeren Ordner auf einem
  internen Laufwerk im Format NTFS (das übliche Windows-Format), zum
  Beispiel `D:\RealmKeeper`.
- **„… wird von OneDrive / Dropbox / Google Drive synchronisiert“**: Eine
  Datenbank in einem synchronisierten Ordner wird beschädigt, weil Dateien
  hochgeladen werden, während der Server sie schreibt. Windows legt
  „Dokumente“ und „Desktop“ oft in OneDrive: Wähle einen Ordner außerhalb
  davon.
- **„… kann die Serverdateien nicht aufnehmen“**: USB-Sticks in
  FAT32/exFAT und die meisten Netzlaufwerke können die Ordnerverknüpfungen
  nicht aufnehmen, die die Server brauchen. Wähle ein internes
  NTFS-Laufwerk.
- **„Nicht genug Speicherplatz“**: Die Meldung nennt den benötigten und den
  freien Platz. Schaffe Platz oder wähle vor der ersten Installation einen
  anderen Ort. Der Launcher prüft das, bevor er etwas herunterlädt.
- **Ich habe den Ordner umbenannt oder verschoben.** Beim nächsten Start
  bittet dich der Launcher, ihn zu suchen. Ein verschobener Realm zeigt auf
  seinem Tab Startseite **Pfade aktualisieren**.

<a id="antivirus"></a>
## Virenschutz und fehlende Serverdateien

Der Launcher und die Serverprogramme sind keine bekannten Anwendungen und
tragen keine Herausgebersignatur, deshalb stellt ein Virenschutz sie
manchmal unter Quarantäne (`RealmKeeper.exe`, `worldserver.exe`,
`authserver.exe`, `legacy.dll`, …), oft direkt nach einem Update oder einem
neuen Realm, wenn die Dateien für ihn neu sind.

1. Öffne deinen Virenschutz und stelle die entfernten Dateien wieder her
   (Windows-Sicherheit › Viren- & Bedrohungsschutz › Schutzverlauf; Avast
   oder AVG: Menü › Schutz › Virenquarantäne). Du kannst diesen Schritt
   auch überspringen.
2. Füge eine **Ausschlussregel** für **beide** RealmKeeper-Ordner hinzu:
   - den Launcher: `%LOCALAPPDATA%\RealmKeeper`;
   - seine Realms und Downloads: `%LOCALAPPDATA%\RealmKeeperData` oder den
     Ordner, den du vor deiner ersten Installation gewählt hast.

   Windows-Sicherheit › Viren- & Bedrohungsschutz › Einstellungen verwalten
   › Ausschlüsse; Avast oder AVG: Menü › Einstellungen › Allgemein ›
   Ausnahmen.
3. Klicke im Launcher auf **Reparieren** (Startseite › Wartung). Er lädt
   die Serverdateien erneut herunter und prüft sie. Deine Charaktere und
   Accounts bleiben erhalten.

**Mit Controller spielen:** Mit Optionen › Spiel › Mit Controller spielen
lädt der Launcher auch WoWpadX (`WoWpadX.exe`, das Programm, das den
Controller in Tasten umsetzt) in den Ordner `assets` des Datenordners. Es
sendet Tastendrücke an das Spiel, was manche Antivirenprogramme bei einem
unbekannten Programm nicht mögen. Die Ausnahme für den Datenordner oben
deckt es ab; wurde es entfernt, stelle es wieder her und schalte das
Spielen mit Controller aus und wieder ein.

**Avast und AVG:** Ihr CyberCapture schickt jedes Programm, das es noch
nicht kennt, an ihr Labor, bevor es laufen darf, und jedes Launcher-Update
ist für es ein neues Programm. Hält es RealmKeeper fest, warte auf das
Ergebnis oder melde es über
[Avasts Fehlalarm-Formular](https://www.avast.com/report-false-positive): Ist eine Version
einmal freigegeben, wird sie auf anderen Computern nicht mehr angehalten.

Der Launcher lädt nur Dateien herunter, deren Signatur oder Prüfsumme er
geprüft hat, und startet nie Skripte im Hintergrund: Die einzige
Administratorabfrage ist die optionale LAN-Firewallregel, und sie nennt
RealmKeeper selbst.

<a id="ports"></a>
## Ports und andere Server

Ein Realm lauscht auf den Ports 3724 (Anmeldung), 8085 (Welt) und 7878
(SOAP) sowie auf einem privaten Datenbankport ab 3307.

- **„Port … wird von … verwendet“**: Ein anderes Programm belegt den Port.
  Oft ist es ein anderer WoW-Server oder ein zweiter Realm dieses Launchers,
  der noch läuft. Schließe ihn und versuche es erneut. Es läuft immer nur
  ein Realm gleichzeitig.
- **„Es wurde kein freier Netzwerkport gefunden“**: Schließe andere
  Datenbankserver und versuche es erneut.

<a id="network"></a>
## Downloads und Internet

- **„Ein Download ist fehlgeschlagen“**: Prüfe deine Verbindung und führe
  dieselbe Aktion erneut aus. Downloads machen dort weiter, wo sie
  aufgehört haben, und werden am Ende geprüft.
- **„Die Liste der Server-Builds konnte nicht überprüft werden“**: Die
  signierte Liste der Server-Builds konnte nicht abgerufen werden, oder
  ihre Signatur ist falsch. Versuche es später erneut. Wenn ein Proxy oder
  eine Firewall GitHub filtert, erlaube `github.com` und
  `objects.githubusercontent.com`.
- **Braucht das Spiel Internet?** Nein. Einmal installiert, läuft ein Realm
  offline. Installieren, Aktualisieren und Importieren brauchen Internet.

<a id="operations"></a>
## Eine unterbrochene oder fehlgeschlagene Änderung

Installationen, Updates, Moduländerungen, Wiederherstellungen und Importe
laufen Schritt für Schritt. Jeder Schritt wird festgehalten, also geht
nichts verloren, wenn einer stoppt.

- **„Abgebrochen“ / „Ein Schritt ist fehlgeschlagen“ / ein geschlossener
  Launcher / ein Stromausfall**: Führe dieselbe Aktion erneut aus oder
  klicke auf dem Tab Startseite auf **Fortsetzen**. Es geht mit demselben
  Plan weiter.
- **„Die Änderung ist fehlgeschlagen und wurde rückgängig gemacht“**: Alles
  ist wie vorher. Versuche es erneut. Wenn es wieder fehlschlägt, melde das
  Problem mit den technischen Details.
- **„… konnte nicht vollständig rückgängig gemacht werden“**: Versuche es
  nicht erneut. Melde das Problem mit den technischen Details und der
  Diagnose. Die vor der Änderung gemachten Sicherungen findest du im Tab
  Sicherungen.
- **Darf mein Computer während einer Installation in den Ruhezustand
  gehen?** Der Launcher hält ihn wach, solange er arbeitet.

<a id="servers"></a>
## Server, die nicht starten

- **„…: Der Start ist fehlgeschlagen. Seine Konsole zeigt den Grund.“**:
  Öffne **Terminals** unten im Launcher und lies die letzten Zeilen dieses
  Servers.
  - Ein Datenbankfehler bedeutet, dass ein anderes Programm seinen Port
    belegt oder dass das Laufwerk voll ist.
  - Fehlende Dateien: siehe [Virenschutz](#antivirus).
- **Der Weltserver braucht lange.** Mit 500 Bots dauert es 1 bis 4
  Minuten. Der Balken unter „Server“ zeigt, wie weit er ist.
- **„Der Ordner dieses Realms wurde umbenannt oder verschoben“**: Klicke
  auf dem Tab Startseite auf **Pfade aktualisieren**.
- **Windows herunterfahren, während die Server laufen**: Der Launcher hält
  sie vorher sauber an, damit die Welt gespeichert wird. Windows zeigt bis
  zu einer Minute lang an, worauf es wartet.

<a id="backups"></a>
## Sicherungen und Wiederherstellungen

- **Was wird gesichert?** Accounts, Charaktere und Bots: die Spielerdaten.
  Die Spielwelt selbst wird aus dem Server-Build neu aufgebaut.
- **Wann?** Eine tägliche Sicherung entsteht, wenn die Server anhalten
  (falls eingeschaltet), und eine vollständige vor jedem Update, jeder
  Reparatur und jeder Wiederherstellung. Du kannst auch auf **Jetzt
  sichern** klicken, sogar während die Server laufen: Die Spieler werden
  zuerst gespeichert, dann werden ihre Daten kopiert, ohne den Realm
  anzuhalten.
- **Wiederherstellen** setzt die Spielerdaten so zurück, wie die Sicherung
  sie enthält (die Server müssen angehalten sein). Der aktuelle Stand wird
  vorher gesichert, also lässt sich eine Wiederherstellung rückgängig
  machen.
- **„Diese Datei enthält keine Spielerdaten dieses Realms“**: Die Datei
  stammt von einem anderen Emulator, oder sie ist keine Sicherung.

<a id="realms"></a>
## Mehrere Realms, Umzug auf einen anderen Computer

- **Duplizieren** (Startseite, über dem Realm) kopiert einen angehaltenen
  Realm mit seinen Modulen, Einstellungen, Accounts und Charakteren. Nutze
  es, um andere Module ohne Risiko auszuprobieren. Die Kopie belegt so viel
  Platz wie ihre Datenbank (1-2 GB). Es läuft immer nur ein Realm
  gleichzeitig.
- **Exportieren** schreibt einen angehaltenen Realm in eine einzige Datei
  `.rkrealm`: Module, Einstellungen, Accounts und Charaktere, ohne die
  Spielwelt, die neu aufgebaut wird.
- **Realm importieren** auf dem anderen Computer installiert aus dieser
  Datei einen neuen Realm und setzt dann seine Accounts und Charaktere
  zurück. Dafür braucht es Internet, wie bei einer ersten Installation.
- **„Dieser Realm verwendet …, was dieser Launcher nicht anbietet“**:
  Aktualisiere zuerst den Launcher auf diesem Computer.
- **„Diese Datei ist kein von RealmKeeper exportierter Realm“**: Die Datei
  ist beschädigt oder von anderer Art. Exportiere sie erneut.
- Ein Export enthält die Accountnamen und ihre Passwortprüfwerte (nicht die
  Passwörter selbst). Gib ihn nur weiter wie einen Spielstand.

<a id="handoff"></a>
## Auf einem anderen Computer spielen

- **Anderer PC** (Startseite, über dem Realm) teilt einen Realm mit deinen
  anderen Computern über einen Ordner, den deine Synchronisierungssoftware
  schon zwischen ihnen kopiert: Google Drive für Desktop (`G:\Meine
  Ablage`), OneDrive, Dropbox… Wähle auf jedem Computer denselben Ordner.
  Nur die Spielerdaten reisen (einige Dutzend MB); der Server und seine
  Datenbanken bleiben auf jedem Computer.
- **Mit meinen anderen Computern teilen** schickt den Realm sofort. Öffne
  auf dem anderen Computer **Anderer PC** und klicke daneben auf **Hier
  installieren**.
- Nach jedem sauberen Anhalten der Server wird das Spiel geschickt. Auf
  dem anderen Computer wird aus Spielen **Spiel übernehmen**: Die
  Spielerdaten werden zurückgesetzt (der aktuelle Stand wird vorher
  gesichert), was einige Minuten dauert.
- **„Noch nicht vollständig angekommen“**: Deine
  Synchronisierungssoftware hat die Datei noch nicht fertig kopiert. Lass
  den Computer, auf dem gespielt wurde, an, bis sie geschickt ist, oder
  warte.
- **Zwei verschiedene Spielstände**: Beide Computer haben gespielt, seit
  sie den Realm zuletzt ausgetauscht haben. RealmKeeper führt sie nie
  zusammen: Wähle den, mit dem du weitermachst. Der andere bleibt in den
  Sicherungen des Realms oder im Ordner.
- Nutze einen persönlichen Ordner, nie einen deines Arbeitgebers
  („OneDrive - Firma“): Die Dateien enthalten deine Accountnamen und
  Passwortprüfwerte (nicht die Passwörter selbst) und deine Charaktere.

<a id="lan"></a>
## Im lokalen Netzwerk spielen

- Der Gastgeber installiert den Realm mit der Wahl **Lokales Netzwerk**.
  Freunde klicken auf **Einem Spiel im lokalen Netzwerk beitreten** und
  geben die Adresse des Gastgebers ein (auf seinem Tab Startseite
  angezeigt, zum Beispiel `192.168.1.20`).
- Wenn Freunde sich nicht verbinden können, blockiert wahrscheinlich die
  Windows-Firewall des Gastgebers die Ports 3724 und 8085. Auf dem Tab
  Startseite des Gastgebers fügt **In der Firewall zulassen** eine Regel
  nur für die Server dieses Realms hinzu (Windows fragt einmal nach
  Administratorrechten); **Regel entfernen** nimmt sie wieder weg.
- Die Regel gilt für **private** Netzwerke. Wenn der Launcher sagt, dass
  Windows dein Netzwerk als öffentlich behandelt, öffne die
  Windows-Einstellungen › Netzwerk und Internet › deine Verbindung und
  wähle **Privates Netzwerk**.
- Moduloptionen, die Client-Dateien hinzufügen (Patches, Add-ons), müssen
  auch in den Spielordnern der Freunde installiert sein.

<a id="steam-deck"></a>
## Steam Deck und Spielmodus

- Unter Linux legt **Optionen** (Zahnrad, oben rechts) > **Steam** >
  **Zu Steam hinzufügen** RealmKeeper selbst in deine Steam-Bibliothek.
  Schließe Steam vorher: Es würde die Änderung überschreiben. Starte Steam
  neu, um den Eintrag zu sehen.
- Öffne ihn im Spielmodus und bewege dich mit dem Controller: Steuerkreuz
  oder linker Stick zum Bewegen, **A** zum Bestätigen, **B** für zurück oder
  um ein Fenster zu schließen, **LB**/**RB** für die Reiter, **LT**/**RT**
  für die Spielversion. Solange du den Controller benutzt, zeigt die untere
  Zeile des Launchers diese Tasten.
- In einem Textfeld (Accountname, Passwort) öffnet **A** die Tastatur von
  Steam. Sonst drücke **Steam** + **X**.
- **Startseite** > **Zu Steam hinzufügen** fügt stattdessen einen einzelnen
  Realm hinzu: Aus der Bibliothek gestartet, startet er Server und Spiel auf
  einmal, und alles stoppt, wenn du das Spiel verlässt.
- Zum Beenden schließe den Launcher mit seinem **×** und lass ihn fertig
  werden: Die Server speichern die Spieler und stoppen zuerst sauber, was
  mit vielen Bots eine Minute dauern kann. **Spiel beenden** in Steam
  verlangt dasselbe, aber den Launcher selbst zu schließen ist sicherer.

<a id="gm"></a>
## Spielleiter-Bereich und Accounts

- Lege deinen Account im Tab **Account** an. Eine Spielleiter-Stufe über 0
  gibt im Spiel Zugriff auf die GM-Befehle. Die neue Stufe gilt ab deiner
  nächsten Anmeldung.
- Der Tab **Account**, Bereich **Spielleiter**, sendet fertige Befehle
  (Teleport, Stufe, Wiederbeleben, Gegenstand oder Gold schicken, Ansage),
  während die Server laufen. Die Werte werden vorher geprüft.

<a id="database"></a>
## Für Fortgeschrittene: die Datenbank des Realms

- Jeder Realm hat seinen eigenen MySQL-Server, der mit den Servern des
  Realms läuft. Um die Datenbanken ohne das Spiel zu öffnen, nutze die
  Schaltfläche **Starten** (▶) in der Zeile der Datenbank unter **Server**
  (Tab Startseite): Nur MySQL startet. Stoppe es auf dieselbe Weise;
  Änderungen am Realm warten, bis es gestoppt ist.
- Die Schaltfläche **Verbindung** (Stecker) in derselben Zeile nennt Host,
  Port, Benutzer und Passwort für ein Werkzeug wie HeidiSQL oder MySQL
  Workbench. MySQL hört nur auf diesem Computer.
- Ändere nichts, während die Spielserver laufen: Starte nur die Datenbank.
  Klicke zuerst auf **Jetzt sichern** und ändere nur, was du verstehst. Vor
  jedem Start schreibt der Launcher einiges selbst neu: die Realmliste, die
  NPCs der Module und die Moduleinstellungen, die in Tabellen liegen.

<a id="other"></a>
## Etwas anderes

Nutze **Problem melden** unten im Launcher. Klicke vorher auf **Diagnose
kopieren** und füge sie in die Meldung ein: Sie enthält die Versionen, die
Realms und die letzten Logzeilen, mit ausgeblendeten persönlichen Ordnern.
