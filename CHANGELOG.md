# Änderungen

## 2.3.7 – 2026-12-23

- Neu unter Einstellungen → Protokoll: „Diagnose kopieren“. Kopiert Version, System, Anlage, angemeldeten Benutzer, Zustand des Softphones, alle eigenen Telefone (mit primärem Telefon), den eigenen Status bei der Anlage und das Protokoll der letzten 15 Minuten (höchstens 2000 Zeilen) in die Zwischenablage, zum Einfügen in ein GitHub-Issue
- Protokoll: Benutzer stehen mit Name, Nummer und Kurz-ID statt nur mit der ID darin, der eigene als „ich“. So sieht man, ob eine Statusmeldung einen selbst oder einen Kollegen betrifft. Die Anmeldung nennt den eigenen Benutzer, Änderungen am eigenen Status stehen auch ohne ausführliches Protokoll darin
- Protokoll: Jeder Wählversuch steht darin, mit dem Telefon, über das gewählt wird, dem Zustand des Softphones und der Antwort der Anlage. Ruft die Anlage das Softphone danach nicht an, steht auch das als Warnung darin (#247)

## 2.3.6 – 2026-12-17

- Softphone: Scheitert das regelmässige Neu-Anmelden des Softphones bei der Anlage (z. B. nach rund 54 Minuten an einer STARFACE Cloud, #247), startet StarCLX das Softphone selbst neu, mit frischen Zugangsdaten, frisch aufgelöster Adresse und neuer Zertifikatsprüfung. Vorher blieb es abgemeldet: Anrufe klingelten nicht und Wählen tat nichts, bis man sich ab- und wieder anmeldete. Wartezeit 15 s, danach länger (höchstens 5 Minuten); während eines Gesprächs erst danach

## 2.3.5 – 2026-12-14

- Zertifikate: Anlagen mit gültigem Zertifikat (z. B. Let's Encrypt) fragen nicht mehr nach. Das Zertifikat wird jetzt so geprüft, wie es das Betriebssystem tut; unter Windows holt das fehlende Zwischen- und Stammzertifikate selbst nach, die vorher zu einer Rückfrage führten
- SIP-Zertifikat: Nutzt die Anlage für SIP ein eigenes Zertifikat, gilt es ohne Rückfrage, sobald Web oder gRPC der Anlage ein gültiges Zertifikat haben, auch wenn es sich später ändert. Beim Anmelden wird ein eigenes Zertifikat am gRPC-Port aus demselben Grund ohne Rückfrage übernommen
- Ein einmal bestätigtes selbstsigniertes Zertifikat bleibt wie bisher gespeichert; nachgefragt wird nur, wenn es sich ändert
## 2.3.4 – 2026-12-13

- Linux: Absturz beim Start unter Wayland behoben (Debian 13 mit GNOME, „Speicherzugriffsfehler“, #241). StarCLX lud beim Start testweise gtk-layer-shell und entlud es wieder; ab gtk-layer-shell 0.9 führt das Entladen zum Absturz. Unter GNOME und X11 wird die Bibliothek jetzt gar nicht mehr geladen und sonst nie mehr entladen

## 2.3.3 – 2026-12-12

- Unterbau aktualisiert: Tauri 2.13 (Fenster- und Webansicht-Grundlage, Rust- und Oberflächenteil gemeinsam), dazu GTK-Anbindung 0.19 und WebKitGTK-Anbindung 3 unter Linux. Keine sichtbare Änderung beabsichtigt
- Abhängigkeiten aktualisiert: serde, serde_json, rustls 0.23.48, rcgen, getrandom, cc (Fehlerbehebungen, keine sichtbare Änderung)

## 2.3.2 – 2026-12-05

- Abhängigkeit aktualisiert: rustls 0.23.47 (TLS-Bibliothek, Fehlerbehebungen, keine sichtbare Änderung)

## 2.3.1 – 2026-12-05

- Abhängigkeiten aktualisiert: sha2 0.11.3 und cc 1.12.0 (Fehlerbehebungen, keine sichtbare Änderung)

## 2.3.0 – 2026-12-05

- Softphone: Rauschen beim Gegenüber lässt sich unterdrücken. Neu unter Einstellungen → Telefonie → Audio → „Ton des Gegenübers“: „Rauschen beim Gegenüber unterdrücken“ filtert Rauschen, Lüfter und Tastaturgeräusche heraus (RNNoise 0.2, BSD-Lizenz, fest eingebaut, Linux und Windows). Die Stimme bleibt praktisch gleich laut; bei sehr schlechten Leitungen kann sie etwas künstlich klingen. Kostet rund 20 ms zusätzliche Verzögerung. Standard: aus. Vorgabe per starclxrc: `rx_denoise`
- Softphone: Leise Gesprächspartner lassen sich ausgleichen. Ebenfalls unter „Ton des Gegenübers“: „Leise Gesprächspartner automatisch ausgleichen“ hebt leise Stimmen um bis zu 18 dB an und dämpft sehr laute; dazu eine feste Zusatzverstärkung von 0 bis +12 dB. Ein Begrenzer verhindert Übersteuern. Gilt nur für das, was man hört (das eigene Mikrofon bleibt unverändert), unter Linux und Windows, sofort nach dem Speichern, auch im laufenden Gespräch. In Pausen bleibt die Verstärkung stehen, damit Rauschen nicht hochgezogen wird. Standard: aus. Vorgaben per starclxrc: `rx_agc`, `rx_gain_db`

## 2.2.9 – 2026-12-03

- Softphone: G.722 (HD-Telefonie) wird jetzt wirklich angeboten. Die Codec-Liste des Kontos nannte G.722 ohne Abtastrate; baresip suchte deshalb „G.722 mit 8 kHz“, fand nichts und meldete „audio codec not found: g722/8000/1“. Gespräche liefen bisher nur mit G.711 (PCMA/PCMU)
- Linux: G.722 kommt jetzt wie unter Windows aus libg722 statt aus spandsp. Das spandsp-Modul stürzte beim ersten Kodieren ab (im Test gefunden, bisher verdeckt, weil G.722 nie ausgehandelt wurde). Damit entfällt spandsp (LGPL) ganz
- Windows: Kein Fehlalarm „Anlage nach dem Aufwachen nicht erreichbar“ mehr, wenn der Rechner erneut einschläft, während StarCLX nach dem Aufwachen noch auf das Netz wartet. Die Wartefrist (2 Minuten) lief im Standby weiter und war beim nächsten Aufwachen sofort abgelaufen; StarCLX schickte dann sofort einen Bericht an StarDash. Die Frist beginnt jetzt nach jedem Schlaf neu
- Windows: Ebenso kein Fehlalarm „Softphone seit 2 Minuten abgemeldet“ mehr kurz nach dem Aufwachen, wenn das Softphone schon vor dem Standby (Netz weg) abgemeldet war. Die 2 Minuten zählen jetzt erst ab dem Aufwachen

## 2.2.8 – 2026-12-02

- Windows: Die VIP-Leiste war höher als der Platz, den sie oben freihält. Der Rest unter der Leiste zeigte einen alten Bildschirminhalt und verdeckte die Titelleiste maximierter Fenster. Das Fenster belegt jetzt genau den freigehaltenen Streifen; weicht die Höhe ab, richtet sich der freigehaltene Platz nach dem echten Fenster. Das Protokoll nennt beide Masse
- Windows: Läuft ein Programm im Vollbild (z. B. Remotedesktop/mstsc, Präsentation, Video), blenden sich VIP-Leiste und angedockte Schnellwahl aus und erscheinen wieder, sobald das Vollbild verlassen oder ein anderes Fenster aktiv wird. Bisher verdeckte die VIP-Leiste den oberen Rand des Vollbilds

## 2.2.7 – 2026-12-02

- VIP-Leiste: Der farbige Ring um die Bilder (frei, besetzt, klingelt …) und die Abzeichen wurden oben und unten abgeschnitten. Jetzt vollständig sichtbar

## 2.2.6 – 2026-12-02

- VIP-Leiste: Benutzerbilder erscheinen jetzt auch nach dem Start, nach dem erneuten Verbinden und nach einem Kontowechsel. Bisher blieben sie leer, wenn die Leiste sie vor der Anmeldung laden wollte
- VIP-Leiste unter Linux: Kein Mauszeiger „Grösse ändern“ mehr am oberen und unteren Rand; die Leiste lässt sich nicht mehr versehentlich in der Grösse ändern
- VIP-Leiste etwas höher (40 statt 36 Pixel), Symbole etwas grösser

## 2.2.5 – 2026-12-01

- Linux mit X11: Wurde die VIP-Leiste eingeschaltet, während die Schnellwahl schon angedockt war, hielt sie oben keinen Platz frei und verdeckte die Titelleisten anderer Fenster (erst nach einem Neustart richtig). Die Leiste meldet ihren Platz jetzt schon beim ersten Anlegen an

## 2.2.4 – 2026-12-01

- Sicherheit: Abhängigkeit `cookie` (über Tauri) auf 0.18.3 aktualisiert (RUSTSEC-2026-0594). StarCLX war nicht betroffen, weil die betroffenen „privaten“ verschlüsselten Cookies nicht genutzt werden

## 2.2.3 – 2026-12-01

- Linux mit Wayland ohne layer-shell (z. B. GNOME): StarCLX blieb seit 2.2.1 beim Start bei „Verbinde …“ hängen. Der Stand für die GNOME-Erweiterung wurde ausserhalb des GTK-Hauptthreads geschrieben, das brach die Anmeldung ab. Läuft jetzt immer im Hauptthread

## 2.2.2 – 2026-12-01

- VIP-Leiste gilt jetzt pro Konto: Ein- und Ausschalten und die VIPs gehören zum jeweiligen Konto. Ein Konto ohne eigene VIP-Einstellungen beginnt ohne VIP-Leiste und ohne VIPs, statt die des vorigen Kontos zu übernehmen. Beim Kontowechsel erscheint oder verschwindet die Leiste sofort
- Hinweis zum Umstieg von 2.2.0/2.2.1: Hat ein Konto die VIPs eines anderen schon übernommen, diese dort einmal unter Einstellungen → Personalisierung → VIP-Leiste entfernen

## 2.2.1 – 2026-12-01

- GNOME mit Wayland: VIP-Leiste und angedockte Schnellwahl bleiben jetzt auch dort am Bildschirmrand, scharf und ohne XWayland. Das übernimmt die mitgelieferte GNOME-Erweiterung „StarCLX-Leisten“: In den Einstellungen (Personalisierung → VIP-Leiste bzw. Darstellung) auf „Erweiterung installieren“ klicken, dann einmal ab- und wieder anmelden. Die Erweiterung legt die Leisten an den Rand, hält sie im Vordergrund und auf allen Arbeitsflächen, reserviert ihren Platz und fährt die Schnellwahl bei Mausberührung aus. StarCLX hält sie bei jedem Start auf dem eigenen Stand. Unterstützt ab GNOME 43; nicht im Flatpak
- Ohne die Erweiterung erscheint die VIP-Leiste unter GNOME-Wayland mit Titelleiste, damit man sie verschieben kann

## 2.2.0 – 2026-12-01

- Neu: **VIP-Leiste**. Eine schmale, feste Leiste am oberen Bildschirmrand (36 px, fährt nie ein) mit selbst gewählten VIPs: Kollegen, Gruppen oder beliebige Rufnummern, als Symbol mit Bild oder Initialen und farbigem Ring für den Telefonstatus (frei, im Gespräch, klingelt, Bitte nicht stören). Klick ruft an, holt einen klingelnden Anruf heran oder macht im Gespräch eine Rückfrage. Abzeichen zeigen ungelesene Chat-Nachrichten (blau) und verpasste Anrufe (rot) je VIP; rechts stehen die Zähler für alle Chats und verpassten Anrufe. Ein Klick auf ein Abzeichen öffnet das Hauptfenster im Chat (beim richtigen Gespräch) bzw. in der Rufliste, auch bei „Frei anordnen“
- Einschalten und VIPs bearbeiten unter Einstellungen → Personalisierung → VIP-Leiste (Suche nach Benutzern und Gruppen der Anlage oder Rufnummer mit Namen, Reihenfolge per Pfeil). Die VIPs gelten pro Konto
- Die Leiste hält ihren Platz frei wie ein Panel (Linux X11, KDE/Sway/Hyprland mit gtk-layer-shell, Windows als AppBar) und liegt auf demselben Bildschirm wie die angedockte Schnellwahl. Die Schnellwahl bleibt, wie sie ist, und fährt über die VIP-Leiste aus. GNOME unter Wayland erlaubt kein Andocken; dort erscheint die Leiste als normales Fenster
- Vorgabedatei: `vip_bar=true` schaltet die Leiste ein

## 2.1.3 – 2026-11-26

- Fehlerberichte an StarDash: Abmelden und Herunterfahren gelten jetzt als sauberes Beenden und lösen keinen Bericht „Letzte Sitzung nicht sauber beendet“ mehr aus. Unter Windows auch, wenn ein Setup StarCLX über den Neustart-Manager schliesst; unter Linux beenden SIGTERM und SIGHUP StarCLX sauber (Softphone wird abgegeben). Beenden über den Task-Manager oder `kill -9` zählt weiter als nicht sauber (#216)
- Der Bericht „Letzte Sitzung nicht sauber beendet“ nennt jetzt, wann die abgebrochene Sitzung gestartet wurde und wann ihre letzte Meldung war; die letzte Protokollzeile erscheint als Warnung unter „Fehler und Warnungen“. Das Protokoll vermerkt „StarCLX beendet“ beim sauberen Beenden

## 2.1.2 – 2026-11-26

- Bluetooth-Headsets (z. B. AirPods): Gespräche endeten nach etwa einer Sekunde. Beim Wechsel ins Telefonie-Profil schickt das Headset selbst „Pause“, und das galt als Auflegen. In den ersten 2 Sekunden nach Gesprächsbeginn bzw. nach dem Umlegen aufs Bluetooth-Headset zählt Play/Pause jetzt nicht. Annehmen beim Klingeln ist nicht betroffen (Beitrag von @custosonlinux, #214)

## 2.1.1 – 2026-11-24

- Profilmenü → Primäres Telefon: App-Telefone erscheinen mit lesbarem Namen statt der Kennung der Anlage, z. B. „Softphone Windows“ statt „1004.WinClient“, „Softphone Linux“ statt „1004.LnxClient“, dazu Softphone Mac, iPhone, iPad, Android, Webbrowser, Microsoft Teams und Mobiltelefon (iFMC). Unbekannte Telefone (z. B. Tischtelefone) behalten ihren Namen. Gibt es einen Typ mehrfach, steht die Kennung in Klammern dahinter; beim Darüberfahren zeigt ein Hinweis immer den Originalnamen

## 2.1.0 – 2026-11-24

StarCLX gibt es jetzt auch für Windows. Die bisherige Windows-Version StarCMX ist in StarCLX aufgegangen: ein Programm, eine Versionsnummer, ein Release mit allen Paketen. Das Repo crazmoe/StarCMX wird archiviert.

### Windows
- Neu im Release: `StarCLX_<version>_x64-setup.exe` (Installation pro Benutzer, ohne Administratorrechte) und `sfctl-<version>-windows-x64.exe`. Alle Funktionen von StarCMX 2.0.0 sind enthalten
- Umstieg von StarCMX: Das Setup beendet und entfernt ein installiertes StarCMX still. Einstellungen, Konten, Instanzprofile und die gespeicherte Anmeldung bleiben, niemand muss sich neu anmelden. Autostart, Rufnummern-Links und der Eintrag unter „Standard-Apps“ heissen danach StarCLX
- Vorgabedatei neu `C:\ProgramData\StarCLX\starclxrc`. Solange es sie nicht gibt, gilt weiter `C:\ProgramData\StarCMX\starcmxrc`
- Firmenverteilung: neue Skripte `StarCLX-herunterladen.ps1` und `StarCLX-anmeldeskript.ps1` unter `packaging/windows`. **Die alten StarCMX-Skripte finden keine neuen Versionen mehr** und müssen ersetzt werden (Abschnitt „Umstieg von StarCMX“)
- winget: künftig Paket `crazmoe.StarCLX`

### Linux
- Meldungen von baresip (Softphone) stehen jetzt im Protokoll von StarCLX statt auf der Konsole

### Alle
- „Frei anordnen“: Eigene Ansichten bekommen neu hinzugekommene Kacheln (z. B. Favoriten) nur noch ausgeblendet. Bisher tauchten sie ungefragt in Ansichten auf, die vor der Funktion angelegt worden waren

## 2.0.0 – 2026-11-22

Ab dieser Version eignet sich StarCLX für Firmennetze: Fehlerberichte und Statusmeldungen gehen auf Wunsch an [StarDash](https://github.com/crazmoe/StarDash), die Support-Übersicht, die eine Firma auf ihrem eigenen Server betreibt.

### Fehlerberichte an den Support
- Einschalten nur durch die Firma in der Vorgabedatei, Gruppe `[Support]` (`url`, `token`, `auto`, `verbose`, `heartbeat`, `internal_numbers`). Ohne diese Vorgabe sendet StarCLX nie etwas, und Benutzer können es nicht ein- oder ausschalten. Werte auch auf Englisch (`auto=off`, `internal_numbers=hidden`)
- Einstellungen → Protokoll → „Protokoll an Support senden“ mit Feld „Was ist passiert?“; danach zeigt StarCLX eine Bericht-Nr. wie `K7-2F9A`, die man am Telefon durchgeben kann. Die zuletzt gesendeten Berichte stehen darunter
- Automatische Berichte nach Absturz, SIP-Fehler (Softphone länger abgemeldet), gescheiterter Anmeldung und fehlender Verbindung nach dem Standby; höchstens einer pro Stunde und Anlass, zehn am Tag. Ohne Verbindung warten Berichte und gehen später raus
- Vor dem Senden bereinigt: externe Nummern gekürzt und mit Fingerabdruck, Namen, E-Mail-Adressen, Chat-Texte und Zugangsdaten entfernt. Interne Nummern bleiben lesbar, ausser `internal_numbers=unkenntlich`. Statt des Benutzers steht der Rechnername im Bericht
- Statusmeldung alle 15 Minuten (und bei Änderungen) nur mit dem Zustand des Programms: Anlage, Chat, Softphone, Ton, Version. Keine Benutzer, keine Präsenz, keine Gespräche
- Beim ersten Start mit eingeschaltetem Support einmal ein Hinweis, dass Fehlerprotokolle an den IT-Support gehen

## 1.15.16 – 2026-11-21

### Lizenz
- Neuer Punkt Einstellungen → Konto → Lizenz: Hinweis, dass StarCLX kein Produkt der STARFACE GmbH ist, und darunter die Lizenzen aller verwendeten Fremdkomponenten. Die Lizenztexte liegen auch in den Paketen unter /usr/share/doc/starclx/
- Ohne Recht oder Lizenz „uci_autoprovisioning“ weicht StarCLX nicht mehr auf das App-Telefon der Mac-App aus. Es gilt, was der Administrator auf der Anlage freigegeben hat; angerufen wird dann über das primäre Telefon
- Im Quelltext liegen nur noch die Schnittstellenbeschreibungen, die StarCLX tatsächlich nutzt

## 1.15.15 – 2026-11-20

### Softphone
- Hat der Benutzer auf der Anlage kein Softphone (Lizenz oder Recht „uci_autoprovisioning“ fehlt), zeigt StarCLX das nicht mehr als Fehler an. Das Softphone wird dann nicht angeboten, die Softphone-Einstellungen sind ausgegraut, und StarCLX macht sich nie zum primären Telefon. Angerufen wird über das primäre Telefon der Anlage. Erteilt der Administrator das Recht später, startet das Softphone von selbst

## 1.15.14 – 2026-11-18

### Oberfläche
- Ein Rechtsklick ins Programm zeigt nicht mehr das Browser-Menü (Zurück, Neu laden …). In Eingabefeldern und bei markiertem Text bleibt Kopieren/Einfügen möglich
- Die Einstellung „Gespräch auf Kollegen ziehen“ steht jetzt unter Telefonie → Vermitteln statt bei der Schnellwahl
- Die eingefahrene Schnellwahlleiste öffnet sich erst, wenn die Maus etwa eine Sekunde am Rand bleibt. Wer nur kurz über den Rand hinaus fährt, öffnet sie nicht mehr. Die Wartezeit ist unter Allgemein → „Ausfahren nach“ einstellbar (sofort bis 2 Sekunden)

## 1.15.13 – 2026-11-18

### Gespräche
- Behoben: Sobald der Kollege eine Rückfrage annahm, erkannte das Programm das Gespräch nicht als aktiv (die Anlage meldet es dann als „Rückfrage“). Deshalb fehlten „Zurück“ und „Vermitteln“, ebenso Stummschalten und die Reiter. Das gilt auch beim Makeln zwischen den beiden Gesprächen
- „Vermitteln“ nach dem Makeln nutzt den Rückfrage-Bezug der Anlage, egal welches der beiden Gespräche gerade aktiv ist

## 1.15.12 – 2026-11-18

### Gespräche
- Ein Gespräch auf einen Kollegen zu ziehen startet jetzt wieder eine Rückfrage. Neue Einstellung unter Allgemein → „Gespräch auf Kollegen ziehen“: „Rückfrage starten“ (Standard), „Direkt vermitteln“ oder „Jedes Mal fragen“ (nach dem Ablegen erscheint ein kleines Menü)
- „Zurück“ und „Vermitteln an …“ stehen jetzt in einer eigenen Zeile unter dem Gespräch und verdecken den Namen nicht mehr
- „Vermitteln“ erscheint erst, wenn der Kollege abgenommen hat, und bleibt danach sichtbar, auch wenn die Anlage den Bezug zum gehaltenen Gespräch anders meldet
- Vermitteln probiert beide Wege der Anlage (Rückfrage verbinden und zwei Gespräche verbinden), bevor ein Fehler erscheint

## 1.15.11 – 2026-11-18

### Gespräche
- Wer während eines Gesprächs einen Kollegen anruft (Klick auf Favorit, Besetztlampenfeld, Direktwahl, Suche oder Ruflisten-Eintrag), startet jetzt eine Rückfrage. Bisher war das ein zweiter, unabhängiger Anruf, der sich nicht vermitteln liess
- „Vermitteln“ erscheint auch, wenn neben dem aktiven Gespräch genau eines gehalten wird, das nicht über Rückfrage entstand; es verbindet beide Gespräche
- „Vermitteln“ geht schon, während es beim Kollegen noch klingelt, und auch dann, wenn die Anlage die Rückfrage nicht als solche kennzeichnet
- Ein gehaltenes Gespräch auf den Kollegen zu ziehen, mit dem man gerade spricht, verbindet die beiden, statt es an seine (besetzte) Nummer weiterzuleiten

## 1.15.10 – 2026-11-18

### Gespräche
- Ein Gespräch auf eine Taste oder einen Favoriten in der Schnellwahl (oder im Hauptfenster) zu ziehen, vermittelt es jetzt direkt an den Kollegen. Bisher startete das Ziehen nur eine Rückfrage, und im Call Manager liess sich danach nur makeln oder auflegen
- Während einer Rückfrage zeigt das Gespräch jetzt gut sichtbar die Knöpfe „Vermitteln“ (verbindet das gehaltene Gespräch mit dem Rückfrage-Partner) und „Zurück“
- „Auflegen vermittelt“ bei einer Rückfrage aus einem Favoriten-Ablauf gilt jetzt in beiden Fenstern, nicht nur in dem, in dem die Rückfrage gestartet wurde

## 1.15.9 – 2026-11-17

### Gespräche
- Tastentöne lassen sich während eines Gesprächs direkt über die Tastatur senden: Ziffern (auch Ziffernblock), * und #. Das gilt im Hauptfenster und in der Schnellwahlleiste, solange kein Eingabefeld (Suche, Chat, Notiz) den Fokus hat und genau ein Gespräch verbunden ist

## 1.15.8 – 2026-11-17

### Softphone
- Tastentöne (Ziffernblock im Gespräch, DTMF-Funktionstasten, Tür öffnen) sendet das Softphone jetzt selbst per SIP, wie ein Tischtelefon. Bisher spielte die Anlage sie ein; Sprachmenüs (IVR-Module) auf derselben Anlage erkannten sie dann nicht, am Softphone war nur eine kurze Unterbrechung zu hören
- Neue Einstellung unter Telefonie → Softphone: „Tastentöne (DTMF) senden als“ RFC 4733/2833 (Standard), SIP INFO, Automatisch oder „Über die Anlage“ (bisheriges Verhalten). Gespräche an anderen Telefonen steuert weiter die Anlage

## 1.15.7 – 2026-11-17

### Softphone
- Die SIP-Anmeldung findet die Anlage jetzt über die Namensauflösung des Betriebssystems. Bisher fragte das Softphone selbst einen DNS-Server und scheiterte bei manchen Anlagen (z. B. Starface Cloud mit gültigem Zertifikat) mit „SIP-Registrierung fehlgeschlagen: destination address required“, obwohl die Anlage erreichbar war

## 1.15.6 – 2026-11-16

### Bauen
- StarCLX lässt sich auch unter Fedora und anderen RPM-Distributionen selbst kompilieren, die spandsp nur als gemeinsame Bibliothek liefern; dort wird spandsp dynamisch gelinkt (Beitrag aus einem Fork)

## 1.15.5 – 2026-11-12

### Konten
- Jedes Konto hat seine eigene Oberfläche: Arbeitsbereich, Ansichten und Kacheln, Spalten der Funktionstasten, Favoriten-Abläufe, Inhalt der Schnellwahl, Farbschema und Akzentfarbe. Beim Kontowechsel erscheint die Oberfläche des anderen Kontos
- Auch die Nextcloud-Verbindung und ihre Einstellungen gehören jetzt zum Konto. Beim Kontowechsel verbindet StarCLX die Nextcloud des anderen Kontos und lädt deren Kontakte
- Nach dem Update übernehmen alle Konten die bisherige Oberfläche; eine bestehende Nextcloud-Verbindung bleibt beim zuletzt benutzten Konto
- Geräte, Klingeltöne, Sprache, Busylight und Tastenkürzel bleiben für alle Konten gleich

## 1.15.4 – 2026-11-12

### Benachrichtigungen
- Verpasste Gruppen- und Warteschlangenanrufe melden sich nur noch, wenn du in dieser Gruppe bzw. Warteschlange angemeldet bist

## 1.15.3 – 2026-11-12

### Profil
- Das eigene Profilbild wird oben links und im Profilmenü rund in den Kreis zugeschnitten; nicht quadratische Bilder ragten vorher über den Ring und verdeckten den Namen

## 1.15.2 – 2026-11-12

### Schnellwahl
- Die Favoriten erscheinen in der Schnellwahl gleich beim Start; vorher wurden sie erst beim nächsten Einblenden geladen, angedockt also nie

## 1.15.1 – 2026-11-12

### Schnellwahl
- Neue Einstellung **Schnellwahl zeigt**: Funktionstasten und Favoriten, nur Funktionstasten oder nur Favoriten
- In den Einstellungen trennt ein Strich die Schnellwahl-Einstellungen von „Immer im Vordergrund“

## 1.15.0 – 2026-11-12

### Favoriten
- Neue Schritte im Ablauf beim Klick: „In Gruppen anmelden“, „Aus Gruppen abmelden“ und „Gruppen an-/abmelden“ (wie die Funktionstaste); die Gruppen werden im Ablauf angehakt, bei einem Gruppen-Favoriten gilt ohne Auswahl dessen Gruppe
- Bei Gruppen-Favoriten stehen die drei Aktionen auch direkt im Menü

## 1.14.5 – 2026-11-12

### Schnellwahl
- In die eingefahrene Leiste lässt sich nach dem Ausfahren wieder tippen: Ein Klick hinein gibt ihr den Tastaturfokus

## 1.14.4 – 2026-11-11

### Schnellwahl
- Die angedockte Leiste bleibt im Vordergrund: Sie wird beim Ausklappen und bei jedem Wechsel des aktiven Fensters wieder nach oben geholt; vorher konnten andere Fenster (auch das Hauptfenster mit „Immer im Vordergrund“) sie verdecken
- Andocken erkennt X11 jetzt an GTK selbst, damit es auch mit XWayland (GDK_BACKEND=x11) greift

## 1.14.3 – 2026-11-11

### Favoriten
- Sortieren mit den Pfeilen geht wieder richtig: Die Anlage zählt die Positionen ab 1, „Nach oben“ sprang deshalb zwei Plätze und „Nach unten“ tat nichts

## 1.14.2 – 2026-11-11

### Favoriten
- Neue Favoriten bekommen ohne eigenen Namen den Namen des Kollegen bzw. die Nummer; auf der Anlage und in den STARFACE-Apps war der Anzeigename sonst leer

## 1.14.1 – 2026-11-11

### Favoriten
- Stift und Haken stehen nicht mehr unter dem Rollbalken, wenn die Liste scrollt

## 1.14.0 – 2026-11-11

### Favoriten
- Neuer Reiter bzw. neue Kachel **Favoriten**: dieselben Favoriten wie in den STARFACE-Apps
  (Windows, Mac, iPhone, Android), auf der Anlage gespeichert, mit Kategorien, Kollegen
  (mit Status wie im Besetztlampenfeld), Gruppen und Rufnummern. Änderungen aus anderen Apps
  erscheinen sofort
- Mit dem Stift: Kategorien und Favoriten anlegen, umbenennen, verschieben (auch in eine
  andere Kategorie) und löschen
- Klick ruft an bzw. holt einen klingelnden Anruf heran; ⋯ oder Rechtsklick zeigt alle Aktionen
  (Anrufen, Heranholen, Rückfrage, Weiterleiten, Chat, E-Mail, Nummer kopieren)
- **Ablauf beim Klick** je Favorit: mehrere Schritte nacheinander, z. B. Chat-Nachricht senden
  und dann anrufen, oder eine URL bzw. ein Programm öffnen (gilt nur auf diesem Rechner)
- Die Favoriten stehen auch in der Schnellwahlleiste; ein Gespräch lässt sich zum Vermitteln
  auf einen Favoriten ziehen

## 1.13.0 – 2026-10-29

### Warteschlangen
- Die Reiter „Angenommen“ und „Verpasst“ lassen sich auf **Heute** oder die letzten **7 Tage**
  begrenzen; die Wahl bleibt gespeichert
- Die Agenten stehen jetzt oben, direkt unter der Statistik und vor den Reitern

## 1.12.1 – 2026-10-29

### Warteschlangen
- Der Verlauf kommt jetzt wie im Windows-Client aus der Rufliste der Anlage: Reiter
  **Warteschlange**, **Angenommen** (mit „angenommen von“ und Dauer) und **Verpasst** (mit Rückruf).
  Er enthält damit auch Anrufe, während das Programm nicht lief, und die Notizen und
  Rückruf-Markierungen aus der Rufliste
- Der selbst mitgeschriebene Verlauf aus der Vorversion entfällt

## 1.12.0 – 2026-10-29

### Warteschlangen
- Neuer **Verlauf** je Warteschlange: welcher Anrufer von wem angenommen wurde (mit Wartezeit und
  Gesprächsdauer) und welche Anrufer nicht angenommen wurden (mit Wartezeit und bei wem es
  geklingelt hat). Filter Alle/Angenommen/Verpasst, Rückruf per Knopf, Verlauf leeren
- Die Anlage liefert keinen Verlauf. Das Programm schreibt ihn selbst mit, solange es läuft, und
  merkt sich die letzten 500 Anrufe. Ob ein Anrufer aufgelegt hat oder die Wartezeit abgelaufen
  ist, meldet die Anlage nicht; beides erscheint als „nicht angenommen“

## 1.11.0 – 2026-10-28

### Schnellwahl am Bildschirmrand
- Bei mehreren Bildschirmen lässt sich wählen, an welchem die Schnellwahl andockt
  (Einstellungen → Personalisierung → Bildschirm)
- Wird ein Bildschirm an- oder abgesteckt (z. B. Laptop ab- oder angedockt), wechselt die Leiste
  von selbst an den Hauptbildschirm und wieder zurück an den gewählten Bildschirm

## 1.10.0 – 2026-10-27

### Schnellwahl am Bildschirmrand
- Neu unter Einstellungen → Personalisierung → **Schnellwahl am Bildschirmrand**: Die Schnellwahl
  dockt links oder rechts an, randlos, immer im Vordergrund und so hoch wie der Bildschirm. Andere
  Fenster machen ihr Platz wie bei einem Panel
- Wahlweise **einfahren**: Nur ein schmaler Streifen bleibt am Rand; berührt die Maus ihn, fährt
  die Leiste aus und danach wieder ein
- Angedockt fehlt „Schnellwahl“ im Menü des Infobereichs
- Unter X11 auf jedem Desktop; unter Wayland mit gtk-layer-shell (KDE, Sway, Hyprland u. a.).
  GNOME unter Wayland unterstützt das nicht, dort fehlt die Einstellung

## 1.9.0 – 2026-10-27

### Schnellwahl
- Das Schnellwahl-Fenster zeigt neben den Besetztlampenfeldern auch die **Direktwahltasten**
- Laufende Gespräche erscheinen oben im Schnellwahl-Fenster. Eine Gesprächskarte lässt sich auf
  ein Besetztlampenfeld oder eine Direktwahltaste ziehen: Das startet die Rückfrage, Auflegen
  vermittelt. Direktwahltasten sind jetzt auch im Hauptfenster Vermittlungsziel

## 1.8.0 – 2026-10-27

### Nextcloud
- Neu unter Einstellungen → Personalisierung → **Nextcloud**: Die Verbindung läuft über die
  Anmeldung im Browser (auch mit Zwei-Faktor). StarCLX bekommt nur ein App-Passwort und legt es
  im Schlüsselbund ab. „Trennen“ widerruft es. Im Instanzenbetrieb hat jede Anlage ihre eigene
  Nextcloud (oder keine)
- **Kontakte:** Die Nextcloud-Adressbücher erscheinen im Adressbuch als weitere Ordner und in
  der Suche. Kontakte darin lassen sich anlegen, bearbeiten und löschen, wobei unbekannte Angaben
  (Fotos, weitere Nummern) erhalten bleiben. Abgleich beim Start, alle 15 Minuten und auf Knopfdruck. Welche
  Adressbücher mitmachen, lässt sich einzeln wählen
- Liefert die Anlage keinen Namen für einen Anrufer, ergänzt StarCLX ihn aus den
  Nextcloud-Kontakten (abschaltbar), auch in der Rufliste
- **Teilen:** Aufzeichnungen (Wolken-Knopf) und Anrufnotizen („Anruf weitergeben“ →
  „Nextcloud-Link …“) werden in Nextcloud abgelegt, dazu entsteht ein Link zum Kopieren. Ordner,
  Ablauf des Links (Standard 7 Tage) und Passwortschutz sind einstellbar
- Der Ordner „Gesprächsnotizen“ ist für spätere Zusammenfassungen von Gesprächen vorbereitet

## 1.7.1 – 2026-10-27

### Arbeitsbereich
- Das **+** für eine neue Ansicht erscheint nur noch im Bearbeiten-Modus (Stift oben)

## 1.7.0 – 2026-10-27

### Arbeitsbereich
- Mehrere Ansichten bei „Frei anordnen“: Links steht eine Leiste mit den Ansichten, ein Klick
  zeigt deren Kacheln. Jede Ansicht hat ihre eigene Anordnung, ein Modul darf in mehreren
  Ansichten vorkommen. **+** legt eine neue, leere Ansicht an
- Im Bearbeiten-Modus (Stift oben) öffnet ein Klick auf die gewählte Ansicht Name, Symbol und
  Löschen; Ziehen ändert die Reihenfolge. „Abbrechen“ nimmt alles zurück
- An der Ansicht steht die Zahl ungelesener Chats, neuer Voicemails usw. ihrer Kacheln
- Beim Start kommt die zuletzt gewählte Ansicht. Die bisherige Anordnung wird zur „Übersicht“.
  Im Instanzenbetrieb hat jede Anlage ihre eigenen Ansichten

## 1.6.6 – 2026-10-27

### Rufliste
- Neuer Schalter „Eigene“: blendet Gruppenanrufe aus, die verpasst oder von jemand anderem
  angenommen wurden. Er lässt sich mit den Filtern kombinieren, etwa „Eigene“ + „Verpasst“, und
  bleibt nach dem Neustart eingestellt
- Neuer Filter „Angenommen“ für angenommene eingehende Anrufe

## 1.6.5 – 2026-10-26

### Adressbuch
- Die Detailansicht eines Kontakts zeigt neben den Rufnummern auch Nachname, Vorname, Strasse,
  PLZ, Ort, Land, E-Mail und Webseite, soweit die Anlage sie gespeichert hat. E-Mail und Webseite
  lassen sich anklicken

### Oberfläche
- Die Funktionstasten nutzen die ganze Fensterbreite: Die Spalten richten sich nur noch nach dem
  verfügbaren Platz. Die eingestellte Spaltenzahl gilt weiter für den Editor in den Einstellungen

## 1.6.4 – 2026-10-26

### Zwei Clients am selben Konto
Liefen StarCLX und StarCMX (oder die Windows-App) gleichzeitig am selben Konto, nahm Annehmen an
einem Client den Anruf auch am anderen ab.

- Ohne das Recht „Autoprovisionierung“ nimmt StarCLX jetzt das App-Telefon der Mac-App statt das
  der Windows-App. Das hat StarCMX, beide Clients teilten sich so ein Telefon. Beim ersten Start
  legt die Anlage dafür ein neues App-Telefon an
- Ein Anruf, der an einem anderen eigenen Telefon angenommen wurde, steht im Call-Manager als
  „An einem anderen Telefon angenommen“, ohne Stummschalter. Das Headset geht dafür nicht mehr
  ins Gespräch, und seine Taste legt dieses Gespräch nicht auf

### Verbindung nach langem Standby
Nach einem langen Standby blieben Softphone und Verbindung zur Anlage getrennt, die Module zeigten
Fehler. Die Neuverbindung lief los, bevor WLAN oder VPN wieder da waren, und hing dann an toten
Verbindungen fest; baresip versuchte die Registrierung danach erst nach bis zu 30 Minuten erneut.

- Unter Linux meldet logind das Aufwachen direkt (`PrepareForSleep`); der Uhrvergleich bleibt als
  Rückfall
- Nach dem Aufwachen wird zuerst eine neue Verbindung zur Anlage aufgebaut und gewartet, bis sie
  antwortet (bis zu 2 Minuten, danach übernimmt die Verbindungsüberwachung)
- Das Softphone startet danach neu: frische SIP-Zugangsdaten, frisch aufgelöste Adresse der Anlage
  (zu Hause über VPN oft eine andere als im Büro) und neue TLS-Verbindung. Läuft ein Gespräch, wird
  nur die SIP-Verbindung neu aufgebaut
- Die Token-Erneuerung hat Zeitgrenzen und nutzt keine aufgehobenen Verbindungen mehr, die nach
  dem Standby tot sind
- Geht die Verbindung zur Anlage verloren, baut StarCLX sie sofort neu auf, statt auf die
  Keepalive-Pings zu warten

### Oberfläche
- Im hellen Erscheinungsbild sind der Auswahlbalken in den Gerätelisten und die eigenen
  Chat-Nachrichten wieder lesbar. Beide hatten feste dunkle Farben unter dunkler Schrift und
  folgen jetzt der Akzentfarbe.

## 1.6.3 – 2026-10-23

### Audio
- Ist ein Gerät gewählt (etwa bt-headset-hid), bleibt das Gespräch dort, auch wenn ein
  Bluetooth-Headset im Freisprechprofil verbunden ist. Bisher legte WirePlumber die Streams wegen
  ihrer Rolle „Communication“ auf die Freisprech-Nodes des Headsets um.

## 1.6.2 – 2026-10-22

### Audio
- Gesprächston und Mikrofon landen wieder zuverlässig auf dem gewählten Gerät. baresip band die
  Streams zusätzlich an eine PipeWire-Node-ID, die nach einem Bluetooth-Profilwechsel, dem
  Neuverbinden eines Geräts oder einem Neustart von PipeWire nicht mehr existierte; dann nahm
  WirePlumber das Standardgerät. Jetzt zählt nur noch der Gerätename.

### Fenster
- Mit „Beim Minimieren nur als Symbol im Infobereich anzeigen“ liess sich das minimierte
  Hauptfenster unter Linux (X11, etwa Zorin OS oder Ubuntu) nicht mehr öffnen: „Öffnen“ im Tray
  versteckte es gleich wieder. Jetzt erscheint es wieder und bekommt den Fokus.

## 1.6.1 – 2026-10-22

### Headset
- Bluetooth-Headset als „Systemstandard“: Auch dann schaltet StarCLX es im Gespräch ins
  Telefonie-Profil und nimmt sein Mikrofon. Bisher geschah das nur, wenn das Headset
  ausdrücklich in der Gerätereihenfolge stand.
- Klingelt es auf einem Bluetooth-Headset, schaltet StarCLX es schon zum Klingeln ins
  Telefonie-Profil. Im Musikprofil schickte die Headset-Taste Play/Pause, und der Anruf liess sich
  mit bt-headset-hid nicht per Taste annehmen.
- Neue Einstellung „Play/Pause als Anruftaste“: „Nur ohne Headset mit Telefonietasten“
  (Standard), „Immer“ oder „Nie“. Headsets wie das Jabra Evolve 65 (über bt-headset-hid)
  senden für die Gesprächstaste sowohl die Telefonietaste als auch Play/Pause; bisher nahm der
  eine Druck an und der andere legte gleich wieder auf. Während eines Anrufs startet die
  ignorierte Taste trotzdem keine Musik.

## 1.6.0 – 2026-10-20

### Kleine Fenster
- Das Hauptfenster lässt sich bis 600 × 480 Pixel verkleinern, ohne dass etwas abgeschnitten wird,
  z. B. als halber Bildschirm neben einem anderen Programm.
- Passen nicht alle Reiter, zeigen die nicht gewählten nur ihr Symbol (Name im Tooltip). In
  schmalen Fenstern zeigt die Kopfzeile nur das Logo, Suche und Call Manager rücken zusammen.
- Freier Arbeitsbereich: In schmalen Fenstern stehen höchstens zwei Kacheln nebeneinander, in sehr
  schmalen eine. Die gespeicherte Anordnung bleibt erhalten und gilt wieder, sobald das Fenster
  breiter ist.
- Funktionstasten rücken in weniger Spalten zusammen, wenn sie sonst zu schmal würden.
- Voicemail: In schmalen Kacheln stehen die Aktionen unter dem Eintrag.
- Menü am Profilbild und Funktionstasten-Dialog scrollen in niedrigen Fenstern, statt unten
  abgeschnitten zu werden. Die Bereiche der Einstellungen brechen in schmalen Fenstern um.

### Mehrere Anlagen gleichzeitig (Instanzenbetrieb)
- Tray › „Weitere Anlage öffnen“ startet ein weiteres StarCLX mit eigenem Profil, je eins pro
  Anlage. Ab zwei Instanzen zeigen Titelleiste und Tray-Menü die Anlage; Tray- und
  Taskleistensymbol sind je Instanz anders eingefärbt, auch unter Wayland.
- `tel:`/`sip:`-Links, Tastenkürzel, Headset und Busylight bedient der Hauptclient (die erste
  Instanz) für alle. Fällt er aus, übernimmt die älteste andere Instanz.
- „Beenden“ im Hauptclient beendet nach Rückfrage alle Instanzen; beim nächsten Start öffnen sich
  die zuletzt offenen wieder.
- Telefoniert eine Instanz, klingeln Anrufe in den anderen weiter, Annehmen und Wählen sind dort
  aber gesperrt, bis aufgelegt ist.

### Headset
- Bluetooth-Kopfhörer und -Headsets: Die Play/Pause-Taste nimmt während eines Anrufs an bzw.
  legt auf. Ohne Anruf bleibt sie beim Musikspieler.
- Die Headset-Einstellungen zeigen verbundene Bluetooth-Geräte an
- Bluetooth-Headsets schalten für ein Gespräch am Softphone ins Telefonie-Profil, damit ihr
  Mikrofon verwendet wird; nach dem Auflegen zurück ins Musikprofil
- Jabra Link 380 (und andere Jabra-Geräte, die ihre Tasten als konstant beschreiben) wird als
  Headset mit Telefonietasten erkannt
- Die Headset-Einstellungen sagen, dass Telefonietasten, Klingeln und LEDs nur über USB (Kabel
  oder Dongle) gehen, bei direktem Bluetooth nur Play/Pause

### Audio
- Bluetooth-Geräte bleiben in der Gerätereihenfolge erhalten, wenn sie zwischen Musik- und
  Headset-Profil wechseln. Fehlt eins, steht sein Name (vom Bluetooth-Dienst des Systems)
  statt `bluez_output.…` da.
- Dasselbe für USB-Headsets wie den Jabra Link 380: Abgesteckt steht ihr Name statt
  `alsa_output.usb-…` da, und sie bleiben beim Profilwechsel (Stereo/Mono) dasselbe Gerät.
- Mit nur einem Bluetooth-Headset steht bei den Headset-Tasten statt des gesperrten
  Klingeltests ein Hinweis auf die Klingeltöne

### Tray
- „Schnellwahl“ und „Abmelden“ sind ohne Anmeldung ausgegraut

### Sicherheit
- Die Anmeldung schickt Passwort und Tokens nur noch verschlüsselt (HTTPS) an die Anlage, auch
  nach einer Weiterleitung. Eine `http://`-Adresse wird abgelehnt; unverschlüsseltes HTTP ist
  nur noch zum eigenen Rechner (localhost) möglich.

## 1.5.0 – 2026-10-16

### Aufzeichnungen
- Neuer Reiter bzw. neue Kachel „Aufzeichnungen“: Gesprächsaufnahmen, die auf der Anlage
  gespeichert sind, mit Anrufer, Angerufenem, Beginn und Dauer. Anhören, als Datei speichern,
  löschen und zurückrufen; Suche nach Name oder Nummer. Neue und gelöschte Aufnahmen erscheinen
  sofort. Nur mit dem Aufzeichnungsrecht auf der Anlage; die Kachel ist anfangs ausgeblendet.
- `sfctl recordings list|download|delete` für dieselben Aufnahmen auf der Kommandozeile

### Mehrere Konten
- Konten an verschiedenen Anlagen (oder mehrere Benutzer derselben Anlage) bleiben gespeichert.
  Gewechselt wird im Profilmenü oder im Tray unter „Konto wechseln“, ohne Anlage und
  Zugangsdaten erneut einzugeben. Es ist immer ein Konto verbunden; das bisherige wird getrennt,
  bleibt aber angemeldet. Während eines Gesprächs ist kein Wechsel möglich.
- „Konto hinzufügen“ fragt im Login immer nach den Zugangsdaten, auch an derselben Anlage
- Die Anmeldeseite zeigt die gespeicherten Konten zum Verbinden oder Entfernen
- Bestehende Anmeldungen ziehen beim ersten Start automatisch in die Kontenliste um, ebenso das
  vorherige primäre Telefon und die Umleitungstasten; beides gilt jetzt je Konto

### Warteschlangen (iQueue)
- Neuer Reiter bzw. neue Kachel „Warteschlangen“ für Agenten einer iQueue: wartende Anrufer mit
  Platz, Wartezeit und dem Agenten, bei dem es gerade klingelt, dazu freie Agenten, mittlere
  Wartezeit, Anrufe und verpasste Anrufe. Alles kommt live von der Anlage.
- In der Queue an- und abmelden; ein wartender Anruf lässt sich aufs eigene Telefon holen
- Die Nachbearbeitung nach einem Queue-Gespräch erscheint als eigener Status (orange), auch im
  Besetztlampenfeld der Kollegen. Setzen oder vorzeitig beenden lässt sie sich nicht; das bietet
  die Anlage nicht an.
- Meldet die Anlage einen Agenten selbst ab (etwa „Untätige Agenten automatisch ausloggen“),
  zeigt StarCLX einen Hinweis

### Verbindungsabbruch
- Ist die Anlage nicht mehr erreichbar (z. B. VPN getrennt), zeigt das Hauptfenster einen einzigen
  Hinweis „Keine Verbindung zur Anlage“ statt Fehlermeldungen in jedem Modul; die Einzelfehler
  stehen nur im Protokoll. Aktionen brechen ohne Verbindung sofort ab, statt zu hängen.
- Sobald die Anlage wieder antwortet, verbindet StarCLX automatisch neu und lädt alles nach wie
  nach dem Standby (Token, Softphone, Funktionstasten, Voicemail, Umleitungen, Adressbuch)

### Rechte der Anlage
- StarCLX richtet sich nach den Rechten des Benutzers auf der Anlage (Benutzer → Rechte) und
  blendet aus, was fehlt, statt mit einer gRPC-Fehlermeldung zu scheitern: Rufliste, Voicemail,
  Adressbuch, Chat und Konferenzen als Reiter bzw. Kachel samt ihren Einstellungen, Umleitungen,
  Gruppenumleitungen, Parallelruf und Voicemail-Ansage in den Einstellungen, „Voicemail“ bei
  eingehenden Anrufen, Gesprächsaufnahme und Funktionstasten „Modul aktivieren“. Ohne „iFMC →
  Ändern“ ist der Parallelruf nur lesbar.
- Ohne Recht „Tasten“ fehlen der Reiter Funktionstasten und die Einstellung dazu, statt dass
  „403 … no permission for quickdial“ erscheint. Der eigene Status wird weiter verfolgt.
- Ändert sich ein Recht, holt StarCLX zuerst ein frisches Token: Die Funktionstasten (REST-API)
  richten sich nach den Rechten im Token und verschwinden bzw. erscheinen so sofort, nicht erst
  nach erneutem Anmelden
- Änderungen an den Rechten greifen sofort, ohne Neuanmeldung
- Fehlt ein Recht für einen Ereignisstrom, fragt StarCLX nur noch alle fünf Minuten und ohne
  Warnung im Protokoll nach
- Meldet die Anlage ein fehlendes Recht als „Internal error“ (z. B. Voicemail), wird das ebenfalls
  als fehlendes Recht erkannt

### Rufliste
- Aufbau wie in der STARFACE-App: Kontakt oder „---“, darunter die Nummer; Gruppe und Annehmer
  in eigener Spalte, feste Spalten für Uhrzeit und Dauer
- Notiz und „zurückgerufen“ in eigener Spalte; die Notiz zeigt beim Überfahren Text, Autor und
  Zeitpunkt
- Aktionen erscheinen erst beim Überfahren; Notiz, Weitergeben und „Ins Adressbuch“ stehen im
  ⋯-Menü neben „Anrufen“
- Einträge lassen sich nicht mehr löschen, damit die Rufliste in Firmen vollständig bleibt;
  Löschungen von anderswo werden weiter übernommen

### Oberfläche
- Personalisierung: eigene Akzentfarbe statt Orange, mit Zurücksetzen; Text auf Akzentflächen
  bleibt lesbar
- Arbeitsbereich: Kacheln ohne Rahmen mit eigenem Hintergrund; Suchfelder passen in schmale
  Kacheln, Filterleisten sind in allen Reitern gleich hoch
- Funktionstasten zeigen den Gesprächspartner im Tooltip, Klingeln ist gelb
- Ruhe wird am eigenen Profilbild in der Kopfzeile angezeigt
- Profilmenü: „Rufnummer signalisieren“ verhält sich wie in der STARFACE-App, jede Nummer ist
  wählbar; gesperrte Einträge sind sichtbar ausgegraut
- Konto wechseln: lange Kontenlisten lassen sich scrollen

### Pakete
- Debian- und RPM-Paket ergänzen fehlende Laufzeit-Abhängigkeiten (zlib, libdbus) und empfehlen
  Audio-Server, Secret Service und ffmpeg für RTSP-Türkameras

### Behoben
- Kuando Busylight: Das Licht ging im Leerlauf alle paar Sekunden kurz aus und wieder auf
  Grün. Statt eines eigenen Keep-Alive-Pakets wird jetzt der aktuelle Zustand erneut gesendet.

## 1.4.0 – 2026-10-10

### Tischtelefon steuern
- Gewählt wird über das primäre Telefon aus dem Profilmenü: Ist es das Tischtelefon, ruft die
  Anlage beim Wählen zuerst dieses an (gilt auch für Heranholen, Parken und Voicemail über
  Telefon). Bisher wählte StarCLX immer über das Softphone.
- Der Call Manager zeigt und steuert Anrufe auch ohne Softphone (auflegen, halten, Rückfrage,
  verbinden, Konferenz usw.); annehmen und stummschalten gehen weiterhin nur am Softphone
- Ist das Softphone das primäre Telefon, gibt StarCLX diese Rolle beim Beenden, Abmelden oder
  Ausschalten des Softphones an das vorher primäre Telefon zurück; die Anlage stellt das nicht
  selbst um, sonst liefe Wählen aus anderen Clients ins Leere

### Tastenkürzel unter KDE und Wayland
- Globale Tastenkürzel (markierte Nummer wählen, annehmen, auflegen usw.) gehen jetzt auch unter
  KDE Plasma und anderen Desktops, die das GlobalShortcuts-Portal anbieten, auch im
  Flathub-Flatpak. Der Desktop fragt beim ersten Einschalten nach; geändert werden die Kürzel
  danach in seinen Systemeinstellungen. Sie wirken, solange StarCLX läuft. Unter GNOME bleibt
  es beim direkten Eintrag in den GNOME-Einstellungen.

### Vorgaben für alle Benutzer
- Admins können Einstellungen systemweit in `/etc/xdg/starclxrc` vorbelegen oder sperren
  (Format der KDE-Konfigdateien, Sperre mit `[$i]` wie beim KDE-Kiosk). Gesperrte Einstellungen
  sind in StarCLX ausgegraut, eine gesperrte Anlage lässt sich beim Anmelden nicht ändern.
- Vorlagen in `packaging/vorlagen/etc/xdg`: alle Einstellungen kommentiert, Autostart und
  `tel:`-Links für alle Benutzer (GNOME und KDE)

### Behoben
- Chat: Die Anmeldung prüft das Zertifikat gegen den eingetragenen Servernamen statt gegen die
  Chat-Domäne der Anlage. Bisher schlug sie mit „certificate not valid for name“ fehl, wenn die
  Anlage per Namen mit gültigem Zertifikat erreicht wird, ihre Chat-Domäne aber noch die IP ist.
- Nach einem Kontowechsel zeigte der Chat noch Gespräche und letzte Nachrichten des vorher
  angemeldeten Kontos; sie werden jetzt beim Abmelden verworfen
- Unter Einstellungen → Erreichbarkeit → Umleitungen fehlten Umleitungen, solange es für sie
  keine Funktionstaste „Umleitung“ gab; jetzt sind alle Umleitungen immer einstellbar
- Umleitungen ohne Funktionstaste ließen sich in den Einstellungen nicht ändern; StarCLX
  schaltet und ändert sie jetzt wie die Web-Oberfläche über die REST-API der Anlage

## 1.3.9 – 2026-10-08

Wie 1.3.8, nur kommen die Pakete jetzt auch über die apt-, dnf- und Flatpak-Quelle; die standen
noch auf 1.2.1, weil ihre Aktualisierung seit 1.3.0 fehlschlug.

## 1.3.8 – 2026-10-08

Zwischenrelease zum Testen vor 1.4.0. Rückmeldungen gerne als Issue, besonders zu Gruppen,
Modulen und Türsprechstellen.

### Türsprechstellen
- Ruft eine Türsprechstelle an, zeigt der Call Manager ihr Kamerabild; im Gespräch öffnet
  „Tür öffnen“ die Tür per Tastenton
- Kameras lassen sich mit Name und URL in den Einstellungen anlegen und als Kachel „Türkamera“
  anzeigen (RTSP über ffmpeg, MJPEG oder Einzelbilder per HTTP(S))

### Funktionstasten
- Gruppe An-/Abmelden und Modul aktivieren mit Auswahl der Gruppen bzw. Module im Editor
- „Umleitung (Art)“ fragt auf Wunsch beim Einschalten nach dem Ziel und stellt beim
  Ausschalten die vorherige Umleitung wieder her; jede Art gibt es nur einmal als Taste
- „Umleitung auf Ziel“ gilt nur noch als aktiv, wenn die Umleitung auch zu ihrem Ziel führt

### Rufliste
- Ein Klick auf einen Anruf zeigt Details: Rufnummer, Status, Dauer, Gruppe, angenommen von,
  Zurückgerufen (markierbar) und Kommentar (bearbeitbar)

### Einstellungen und Konto
- Ein Reiter pro Bereich (Telefonie, Erreichbarkeit, Chat, Personalisierung, Konto) statt einer
  langen Seite; die Funktionstasten stehen unter Personalisierung
- Profilbild ändern oder entfernen und eigenes Passwort ändern
- Im Menü am Profilbild heißt „Meine Immer-Umleitungen“ jetzt „Umleitungen“

### Oberfläche
- Kein versehentliches Zoomen mehr per Touchpad oder Strg+Mausrad

### sfctl
- `sfctl chat send` und `sfctl chat contacts` für Chat-Nachrichten, `sfctl status` für Nicht
  stören und Statustext
- `sfctl say`: Anruf mit Sprachansage und optionaler Tastenbestätigung
- Eigene README mit allen Befehlen und Skript-Beispielen

### Intern
- Softphone, Busylight, Rufliste, Adressbuch, Funktionstasten, Voicemail, Erreichbarkeit und
  Chat sind als Plugins neu geordnet

## 1.3.0 – 2026-10-07

### Funktionstasten wie in der STARFACE-App
- Besetztlampenfeld mit Benutzerbild (sonst Initialen), Telefonzustand als Fläche (grün frei, rot
  im Gespräch, grau ohne Telefon oder bei Ruhe), Ruhe, Chat-Status, Umleitung und Statustext;
  auch Gruppen bekommen ihren Zustand
- Ruhe, Modul aktivieren, Umleitungen, Rufnummer anzeigen und Gruppe An-/Abmelden als Schalter;
  Umleitungen „teilaktiv“, wenn nur manche an sind
- Neu: Modul aktivieren, Rückruf bei Besetzt und „Anonym“ (Rufnummer unterdrücken); die aktive
  Rufnummer abschalten unterdrückt sie, Anonym abschalten zeigt wieder die Durchwahl
- Direktwahl wie ein Kontakt; Tasten nur für Tischtelefone werden ausgeblendet
- Die Tasten bekamen vorher keine Zustände, weil die Präsenz auf einen Stream wartete, den die
  Anlage erst nach dem Abo öffnet

### Eigener Status und Menü am Profilbild
- Menü wie in der STARFACE-App: Bitte nicht stören, Chat-Status, primäres Telefon,
  signalisierte Rufnummer und Immer-Umleitungen
- Chat-Status Verfügbar, Abwesend, Bitte nicht stören und gespeicherte eigene Status mit Symbol
  und Text; was in einem anderen Client gesetzt wird, übernimmt StarCLX
- Rufnummer, Telefone, Bild und Rechte werden live nachgezogen, auch wenn sie anderswo geändert
  werden

### Oberfläche
- Schrift Inter wird mitgeliefert (vorher je nach Distribution z. B. DejaVu Sans), etwas
  kompakter

## 1.2.1 – 2026-10-07

### Flatpak
- Eigene Flatpak-Quelle: `flatpak install --user https://crazmoe.github.io/StarCLX/flatpak/starclx.flatpakref`,
  danach kommen Updates mit `flatpak update`
- Die .flatpak-Datei hängt jetzt am Release

## 1.2.0 – 2026-10-07

### Flatpak und Flathub
- StarCLX gibt es zusätzlich als Flatpak (`starclx-<Version>.flatpak` am Release); es verhält
  sich wie das .deb-Paket, nur die udev-Regel für Headsets muss man selbst anlegen
- Flathub-Variante `io.github.crazmoe.StarCLX`, aus dem Quellcode gebaut; dort lassen sich bei
  Anruf nur URLs öffnen, keine Programme starten, und Tastenkürzel trägt man selbst ein
- Im Flatpak läuft der Autostart über das Hintergrund-Portal der Desktop-Umgebung
- StarCLX steht unter der MIT-Lizenz

## 1.1.1 – 2026-10-06

### Chat
- Der Chat trennt sich an Cloud-Anlagen nicht mehr alle fünf Minuten: nach 60 Sekunden Stille
  fragt StarCLX per Ping nach, statt die Verbindung unbemerkt kappen zu lassen

### Anmeldung
- Ohne Schlüsselbund (kein gnome-keyring/KWallet) ist Anmelden und Abmelden jetzt möglich; die
  Anmeldung gilt dann bis zum Beenden
- Ohne Schlüsselbund steht der Hinweis darauf nur noch einmal im Protokoll statt bei jeder
  Erneuerung der Anmeldung

## 1.1.0 – 2026-10-05

### Anmeldung an Cloud-Anlagen
Anlagen an den STARFACE-Cloud-Diensten (Login über den zentralen STARFACE-Login, auch mit
Microsoft o. ä. dahinter) ließen sich nicht anmelden.

- Login-Konfiguration der Anlage (`/rpc/oauth/login-config`) wie in der STARFACE-App: Token mit
  `resource=edgenode://…` für genau diese Anlage, gRPC über das Cloud-Gateway
- Beim zentralen STARFACE-Login passende Scopes statt `pbx-login`
- Softphone an Cloud-Anlagen: SIP-Zertifikat der STARFACE-CA wird angenommen
- Lehnt die Anlage die Anmeldung ab, steht jetzt ihr Grund in der Meldung

### Softphone und Chat
- Benutzer ohne das Recht „Autoprovisionierung“ (`uci_autoprovisioning`) bekommen trotzdem ein
  Softphone: StarCLX nimmt dann das App-Telefon der Windows-App; fehlt auch das, sagt die Meldung,
  welches Recht der Administrator freischalten muss
- Chat und Softphone lösen den Namen der Anlage über das System auf wie die Anmeldung. Die
  eigenen DNS-Clients fanden manche Anlagen nicht („NXDomain“ im Chat, „destination address
  required“ beim Softphone)

### Verbindung nach Standby
Blieb StarCLX über Nacht offen und wurde der Rechner zugeklappt, fehlten danach Funktionstasten,
neue Anrufe, Rufliste und Voicemail, weil tote Verbindungen nicht bemerkt wurden.

- Verbindung zur Anlage mit Keepalive (HTTP/2 und TCP): abgebrochene Verbindungen fallen nach
  spätestens etwa 30 Sekunden auf und werden neu aufgebaut
- Aufwachen aus dem Standby wird erkannt: Anmeldung (Token) sofort erneuern, Softphone neu
  verbinden und registrieren, Funktionstasten, Voicemail und Umleitungen neu laden
- Funktionstasten versuchen es nach einem Ladefehler selbst erneut, statt leer zu bleiben

### Protokoll für Fehlerberichte
- Die App schreibt ein Protokoll in ihren Log-Ordner (`~/.local/share/ch.crazmoe.starface-linuxclient/logs`)
- Einstellungen → Protokoll: speichern (mit Version, Distribution, Kernel und Desktop) und uns
  schicken, Ordner öffnen, auf Wunsch ausführlich mit Anruf- und Verbindungsdetails

### Call Manager
- Anrufkarte wie in der STARFACE-App: Karte und Aktionen (Rückfrage, Konferenz, Extras) in einer
  gemeinsamen Schale statt einer verrutschten Leiste

### Pakete
- RPM-Paket für Fedora, openSUSE und andere RPM-Distributionen
- Signierte Paketquellen für apt (Debian/Ubuntu) und dnf (Fedora) auf GitHub Pages, Updates
  kommen mit dem normalen System-Update
- Pakete starten auch unter Debian 12 und Ubuntu 22.04 (gebaut mit älterer glibc)

## 1.0.0 – 2026-10-02

Erste vollständige Version von StarCLX, dem Linux-Client für STARFACE-Telefonanlagen.

### Telefonie
- Softphone (SIP/TLS, SRTP) mit Call Manager: annehmen, ablehnen, halten, stumm, Ziffernblock,
  Rückfrage, verbinden, Konferenz, Umleiten, Call2Go
- Signalisierte Rufnummer wählen, Softphone als primäres Telefon
- Erreichbarkeit: Umleitungen (immer, besetzt, keine Antwort), iFMC
- Voicemail abhören, als gehört markieren, löschen
- Funktionstasten anzeigen, auslösen und bearbeiten (BLF mit Heranholen, Parken, Kurzwahl, Gruppen …)

### Kontakte und Rufliste
- Suche beim Tippen über alle Adressbücher, Adressbuch-Reiter mit den Namen der Anlage
- Kontakte anlegen, bearbeiten und löschen; Felder gibt die Anlage vor
- Rufliste mit Filtern, Notizen, „zurückgerufen“ und Benachrichtigung bei verpassten Anrufen
- Unbekannte Nummern aus der Rufliste ins Adressbuch übernehmen; nachträglich eingetragene
  Kontakte erscheinen mit Namen
- Anruf mit Notiz per Chat oder E-Mail an Kollegen weitergeben; Rufnummern im Chat anklickbar

### Chat
- Chat mit Kollegen über XMPP: Präsenz, Verlauf, Dateien, automatische Abwesenheit

### Oberfläche und Desktop
- Arbeitsbereich als Reiter oder frei anordenbare, sperrbare Kacheln
- Sprachen: Deutsch, English, Français, Italiano
- Hell, dunkel oder wie das System; Symbol im Infobereich; Schnellwahl-Fenster
- Tastenkürzel über GNOME, `tel:`/`callto:`/`sip:`-Links, Autostart, URL oder Programm bei Anruf
- Audiogeräte, Klingeltöne, Kuando Busylight

### Anmeldung
- Browser-Login (OAuth2 mit PKCE), Sitzung im Schlüsselbund
- Selbstsignierte Zertifikate lokaler Anlagen einmalig bestätigen; SIP per IP-Adresse
