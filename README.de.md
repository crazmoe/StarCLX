# StarCLX

[English](README.md) · **Deutsch**

StarCLX ist ein freier Desktop-Client für STARFACE-Telefonanlagen für Linux (Hauptplattform) und
Windows.
Er spricht dieselben Schnittstellen wie die STARFACE App für Windows (OneHub-gRPC, SIP/TLS mit SRTP,
XMPP-Chat) und läuft mit STARFACE ab Version 10.

Nicht mit der STARFACE GmbH verbunden. „STARFACE“ wird nur beschreibend verwendet.

## Funktionen

- **Anmelden** im Browser (OAuth2 mit PKCE), Sitzung bleibt im Schlüsselbund; selbstsignierte
  Zertifikate lokaler Anlagen lassen sich einmalig bestätigen
- **Softphone** (SIP/TLS, SRTP) mit Call Manager: annehmen, halten, stumm, Ziffernblock, Rückfrage,
  verbinden, Konferenz, Umleiten, Call2Go
- **Tischtelefon steuern** (CTI): gewählt wird über das primäre Telefon, z. B. das
  Tischtelefon; Anrufe dort erscheinen im Call Manager, auch ohne Softphone
- **Suche und Adressbuch**: Suche beim Tippen über alle Adressbücher, Kontakte anlegen, bearbeiten
  und löschen, unbekannte Nummern aus der Rufliste übernehmen
- **Rufliste** mit Filtern, Notizen, „zurückgerufen“, Benachrichtigung bei verpassten Anrufen;
  Anruf mit Notiz per Chat oder E-Mail an Kollegen weitergeben
- **Chat** mit Kollegen (Präsenz, Verlauf, Dateien, Abwesenheit bei Inaktivität), Gruppenchats
  der Anlagen-Gruppen und spontane Gruppenchats wie in der STARFACE-App
- **Voicemail** abhören und verwalten
- **Aufzeichnungen**: auf der Anlage gespeicherte Gesprächsaufnahmen anhören, speichern, löschen
- **Nextcloud**: Kontakte aus Nextcloud-Adressbüchern (lesen und schreiben, Anrufernamen), Aufzeichnungen und Anrufnotizen per Link teilen
- **Geplante Konferenzen** anlegen, ändern, löschen und starten (Termin, Wiederholung, Teilnehmer)
- **Türsprechstellen**: Kamerabild im Call Manager, sobald die Tür anruft, mit „Tür öffnen“;
  weitere Kameras als Kachel (RTSP, Motion JPEG, Einzelbild)
- **Funktionstasten** (BLF, Kurzwahl, Heranholen, Parken, Gruppen, Ruhe …) anzeigen, nutzen und bearbeiten
- **Erreichbarkeit**: Umleitungen, iFMC, signalisierte Rufnummer
- **Arbeitsbereich** als Reiter oder frei angeordnete Kacheln
- **Headset-Tasten** von Jabra, Poly und EPOS (USB-HID-Telefonie): annehmen, auflegen,
  stummschalten; das Headset klingelt und zeigt Gespräch und Stummschaltung an.
  Bluetooth-Kopfhörer und -Headsets: Die Play/Pause-Taste nimmt an und legt auf.
  Ist ein Headset mit Telefonietasten angeschlossen (auch ein virtuelles, z. B. über
  bt-headset-hid), zählt Play/Pause standardmässig nicht, damit ein Druck nicht doppelt
  wirkt; einstellbar
- **Einstellungen**: Audiogeräte, Klingeltöne, Busylight (Kuando), Erscheinungsbild,
  Sprache (Deutsch, English, Français, Italiano)
- **Desktop-Integration**: Symbol im Infobereich, Autostart, Schnellwahl-Fenster,
  Tastenkürzel (markierte Nummer wählen, annehmen, auflegen; GNOME, KDE Plasma und andere
  Desktops mit GlobalShortcuts-Portal), `tel:`/`callto:`/`sip:`-Links,
  URL oder Programm bei Anruf

Was sich seit der letzten Version geändert hat, steht in [CHANGELOG.md](CHANGELOG.md).

## Installieren

### Paketquelle (empfohlen, mit automatischen Updates)

Debian, Ubuntu und Abkömmlinge:

```sh
curl -fsSL https://crazmoe.github.io/StarCLX/starclx.gpg | sudo tee /usr/share/keyrings/starclx.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/starclx.gpg] https://crazmoe.github.io/StarCLX/deb stable main" \
  | sudo tee /etc/apt/sources.list.d/starclx.list
sudo apt update && sudo apt install starclx
```

Fedora (und andere RPM-Distributionen mit dnf):

```sh
sudo curl -fsSL -o /etc/yum.repos.d/starclx.repo https://crazmoe.github.io/StarCLX/starclx.repo
sudo dnf install starclx
```

Flatpak (holt die GNOME-Laufzeit von Flathub dazu):

```sh
flatpak install --user https://crazmoe.github.io/StarCLX/flatpak/starclx.flatpakref
```

Die Quellen sind signiert; neue Versionen kommen mit dem normalen System-Update bzw.
`flatpak update`.

### Einzelne Pakete

Fertige Pakete gibt es auch unter [Releases](../../releases): `.deb`, `.rpm`, AppImage, Flatpak
und das Windows-Setup.

```sh
sudo apt install ./starclx_<version>_amd64.deb
sudo dnf install ./starclx-<version>-1.x86_64.rpm
```

oder ohne Installation das AppImage ausführbar machen und starten. Das Paket ersetzt ältere Builds
unter dem Namen `starface-linuxclient` und registriert die Link-Handler `starface-app://`
(Rückkehr vom Browser-Login) sowie `tel:`, `callto:` und `sip:`.

Zwischenstände: Jeder Build auf `main` legt unter **Actions** das Artefakt
`starclx-<version>-linux-x86_64` ab (Version `1.0.0+<Laufnummer>`).

### Windows

Unter [Releases](../../releases) liegt `StarCLX_<version>_x64-setup.exe`: Installation pro
Benutzer, ohne Administratorrechte. Das Setup ist nicht signiert; SmartScreen fragt deshalb einmal
nach („Weitere Informationen“ › „Trotzdem ausführen“). WebView2 gehört zu Windows 10/11; fehlt es,
lädt das Setup es nach. Unter Windows meldet sich StarCLX als Windows-App an der Anlage an
(Telefon-Typ der STARFACE App für Windows), Audio läuft über WASAPI.

Bis Version 2.0 hiess die Windows-Version **StarCMX** und hatte ein eigenes Repo
([crazmoe/StarCMX](https://github.com/crazmoe/StarCMX), archiviert). Das StarCLX-Setup entfernt
ein installiertes StarCMX und übernimmt Einstellungen, Konten und die gespeicherte Anmeldung.
Verteilung im Firmennetz per GPO, Vorgabedatei `C:\ProgramData\StarCLX\starclxrc` und der Umstieg
von StarCMX: [`packaging/windows`](packaging/windows/README.md).

### Flatpak

Am einfachsten über die Paketquelle (siehe oben), dann kommen Updates mit `flatpak update`.
Jeder Build legt zusätzlich das Artefakt `starclx-<version>-flatpak` ab, Releases enthalten
`starclx_<version>_x86_64.flatpak`. Einzeln installieren (holt die GNOME-Laufzeit von Flathub dazu):

```sh
flatpak install --user ./starclx_<version>_x86_64.flatpak
flatpak run ch.crazmoe.StarCLX
```

Selbst bauen aus einem `.deb` (ohne Argument das neueste Release):
`packaging/flatpak/build.sh [starclx_<version>_amd64.deb]`.

Das Flatpak hat dieselben Funktionen wie das `.deb` und teilt mit ihm Einstellungen und
bestätigte Zertifikate. Es darf dafür Programme auf dem System starten (Programm bei Anruf,
GNOME-Tastenkürzel, `tel:`-Links als Standard), die Sandbox schützt also kaum mehr als beim `.deb`.
Unterschiede:

- **Autostart** läuft über die Desktop-Umgebung; GNOME fragt beim Einschalten einmal nach.
- **`tel:`-Links abschalten** geht nicht in StarCLX, ein anderes Programm wählt man in den
  Systemeinstellungen unter Standardanwendungen.
- **Busylight** und **Headset-Tasten** brauchen die udev-Regeln auf dem System, einmalig:
  `flatpak run --command=cat ch.crazmoe.StarCLX /app/share/starclx/60-starclx-busylight.rules | sudo tee /etc/udev/rules.d/60-starclx-busylight.rules`
  bzw. dasselbe mit `60-starclx-headset.rules`
- **Türkameras mit RTSP** nutzen das `ffmpeg` des Systems (siehe unten), es muss also dort
  installiert sein.
- Eine eigene Firmen-CA, die nur im System hinterlegt ist, kann im Flatpak fehlen;
  selbstsignierte Zertifikate lokaler Anlagen bestätigt man wie gewohnt in StarCLX.
- Als einzelne Datei installiert kommen Updates nicht automatisch, sondern mit dem nächsten
  `.flatpak`; über die Paketquelle mit `flatpak update`.

### Flathub

`packaging/flathub` ist die Variante für Flathub (App-ID `io.github.crazmoe.StarCLX`). Sie wird
ohne Netz aus dem Quellcode gebaut und hat weniger Rechte als das eigene Flatpak: Programme bei
Anruf starten und GNOME-Tastenkürzel direkt eintragen geht dort nicht (URLs bei Anruf,
Autostart und `tel:`-Links schon; Tastenkürzel über das Portal unter KDE Plasma und GNOME ab 48). Die CI baut sie nicht mit; bauen lässt sie sich mit
`packaging/flathub/prepare.sh` und `flatpak-builder` (siehe Manifest).

Zurzeit nicht eingereicht: Flathub nimmt keine Manifeste an, die mit KI erstellt wurden, und
verlangt eine längere Projektgeschichte ([Anforderungen](https://docs.flathub.org/docs/for-app-authors/requirements)).

Einreichen (einmalig):

1. Release-Tag anlegen und `packaging/flathub/prepare.sh --submission v<version>` ausführen.
2. `github.com/flathub/flathub` forken, Branch vom Branch `new-pr` anlegen, den Inhalt von
   `submission/` hineinlegen und `git submodule add https://github.com/flathub/shared-modules.git`.
3. Pull Request gegen `new-pr` öffnen; die Prüfer von Flathub melden sich dort.

Danach liegt die App in einem eigenen Repo `github.com/flathub/io.github.crazmoe.StarCLX`; neue
Versionen: dort Tag, Commit und die neu erzeugten `*-sources.json` per Pull Request eintragen.

### Vorgaben für alle Benutzer (Rollout)

Admins legen Einstellungen systemweit in `/etc/xdg/starclxrc` fest, im Format der
KDE-Konfigdateien. Eine kommentierte Vorlage mit allen Einstellungen liegt unter
[`packaging/vorlagen/etc/xdg/starclxrc`](packaging/vorlagen/etc/xdg/starclxrc), installiert
unter `/usr/share/doc/starclx/vorlagen`.

```ini
[General]
# Startwert: gilt, bis der Benutzer es selbst ändert
server=https://pbx.firma.ch
default_country_code=49
# gesperrt (KDE-Kiosk): gilt immer, in StarCLX ausgegraut
autostart[$i]=true
verbose_log[$i]=false
```

- `schluessel=wert` ist ein Startwert für neue Benutzer, `schluessel[$i]=wert` sperrt die
  Einstellung. `[General][$i]` sperrt alle Einträge der Gruppe.
- Mit gesperrtem `server` lässt sich keine andere Anlage anmelden.
- Es gelten alle Ordner aus `$XDG_CONFIG_DIRS` (ohne Angabe `/etc/xdg`), der erste hat Vorrang.
- Unter KDE geht auch `kwriteconfig6 --file /etc/xdg/starclxrc --group General --key server https://pbx.firma.ch`.
- Das Flatpak sieht `/etc` des Systems nur mit
  `sudo flatpak override --system --filesystem=host-etc:ro ch.crazmoe.StarCLX`.

Weitere Vorlagen in `packaging/vorlagen/etc/xdg`: `autostart/starclx.desktop` startet StarCLX
für alle beim Anmelden, `mimeapps.list` öffnet `tel:`-Links für alle mit StarCLX (GNOME und KDE).

Fehlerberichte an [StarDash](https://github.com/crazmoe/StarDash) (optional): am Ende von
`/etc/xdg/starclxrc` eine Gruppe `[Support]` anfügen. Benutzer können das weder ein- noch
ausschalten; ohne `url=` sendet StarCLX nie etwas. Alle Werte stehen in der Vorlage.

```ini
[Support]
url=https://stardash.firma.ch
# Firmen-Schlüssel aus: sudo stardash firma-anlegen "Firma AG"
token=...
```

### Türkameras mit RTSP

Türkameras mit RTSP-Strom (URL beginnt mit `rtsp://`, Video in H.264) entpackt StarCLX mit
`ffmpeg`. Die Pakete empfehlen es, apt und dnf installieren es also mit, wenn es verfügbar ist.
Unter Fedora kommt ffmpeg aus RPM Fusion; sonst einmalig installieren:

```sh
sudo apt install ffmpeg      # Debian, Ubuntu
sudo dnf install ffmpeg      # Fedora, aus RPM Fusion (ffmpeg-free kann kein H.264)
```

Ohne ffmpeg zeigt die Kamera „Für RTSP-Kameras wird ffmpeg benötigt“. Kameras mit Motion JPEG
oder Einzelbild brauchen es nicht. In der Flathub-Variante geht RTSP nicht, weil sie kein
Programm des Systems starten darf. Eine Kamera lässt sich ohne App prüfen:
`cargo run -p sf-doorcam --example probe -- <URL>`.

### Tischtelefon steuern

StarCLX wählt wie die STARFACE-App über das **primäre Telefon**, das sich im Profilmenü
auswählen lässt. Die Anlage ruft beim Wählen zuerst dieses Telefon an:

- **Softphone als primäres Telefon:** wie bisher, das Softphone nimmt den Rückruf der Anlage
  selbst an.
- **Tischtelefon (oder ein anderes eigenes Telefon) als primäres Telefon:** Die Anlage lässt es
  zuerst klingeln; wer abhebt, wird mit der gewählten Nummer verbunden. Das gilt für alles, was
  wählt: Suche, Rufliste, Kontakte, Chat, Voicemail-Rückruf, Funktionstasten, Tastenkürzel und
  `tel:`-Links. Heranholen, Parken, Voicemail über Telefon und Ansage aufnehmen laufen ebenfalls
  über dieses Telefon.

Der Call Manager zeigt alle eigenen Anrufe der Anlage, auch die am Tischtelefon und auch wenn das
Softphone ausgeschaltet oder nicht angemeldet ist. Auflegen, Ablehnen, Halten, Rückfrage,
Verbinden, Konferenz, Umleiten, Voicemail, Aufnahme, DTMF und Call2Go gehen dann ebenfalls.

Ist das Softphone das primäre Telefon, gibt StarCLX diese Rolle beim Beenden, Abmelden oder
Ausschalten des Softphones an das Telefon zurück, das vorher primär war (gibt es das nicht mehr,
an das erste andere eigene Telefon). Die Anlage stellt das nicht selbst um. Bricht StarCLX ab
oder wird der Rechner hart ausgeschaltet, bleibt das Softphone primär.

Grenzen: Annehmen geht nur am Softphone, weil die Anlage kein Abheben aus der Ferne anbietet; am
Tischtelefon wird abgehoben. Stummschalten gibt es ebenfalls nur am Softphone. Ohne Softphone
spielt StarCLX keinen Klingelton, das Tischtelefon klingelt selbst.

### Voraussetzungen auf der Anlage

- STARFACE 10 mit erreichbarem OneHub-Port 9092 und SIP/TLS
- Telefon-Typ des Benutzers: „UCC Client for Linux“ (wird bei der ersten Anmeldung angelegt)
- Für Call2Go eine hinterlegte iFMC-Nummer

## Neue Version veröffentlichen

Version in `Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` und `apps/desktop/package.json`
anheben, Abschnitt in `CHANGELOG.md` ergänzen und mergen. Der erste Build auf `main` mit der neuen
Version legt das GitHub-Release `v<Version>` mit Paketen und dem CHANGELOG-Abschnitt an. Ein
Tag `v<Version>` von Hand bewirkt dasselbe.

## Aufbau

| Pfad | Inhalt |
|---|---|
| `proto/` | Schnittstellenbeschreibungen der OneHub-Dienste, die StarCLX nutzt, zur Interoperabilität aus der STARFACE App für Windows rekonstruiert (Version in `proto/VERSION`) |
| `crates/sf-proto` | Daraus generierte gRPC-Client-Stubs |
| `crates/sf-auth` | OAuth2-Login (Authorization Code + PKCE, Refresh), Schlüsselbund |
| `crates/sf-onehub` | Verbindung zur OneHub-API (Port 9092) mit Bearer-Token |
| `crates/sf-tls` | TLS-Konfiguration inkl. bestätigter Zertifikate |
| `crates/sf-nextcloud` | Nextcloud: Login Flow v2, WebDAV-Upload und Freigabelinks, CardDAV, vCard |
| `crates/sf-core` | Sitzung, Adressbuch, Rufliste, Funktionstasten, Erreichbarkeit, Voicemail, Aufzeichnungen |
| `crates/sf-sip` | Softphone auf Basis von libbaresip |
| `crates/sf-audio` | Audiogeräte, Klingeltöne, Testton (PulseAudio/PipeWire, unter Windows WASAPI) |
| `crates/sf-chat` | XMPP-Chat |
| `crates/sf-busylight` | Kuando Busylight über hidraw bzw. hidapi (Windows) |
| `crates/sf-headset` | Headset-Tasten (USB-HID-Telefonie) über hidraw bzw. die HID-Schnittstelle von Windows |
| `crates/sf-doorcam` | Türkameras: RTSP (über ffmpeg), Motion JPEG, Einzelbild |
| `apps/desktop` | Desktop-App: Tauri 2, Oberfläche in Svelte 5 / TypeScript |
| `apps/sfctl` | Kommandozeile für Skripte, siehe [README](apps/sfctl/README.md) |

## Entwickeln

Voraussetzungen: Rust (stable), Node 22, unter Debian/Ubuntu
`libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libdbus-1-dev`
(vollständige Liste im Schritt „Systempakete“ von `.github/workflows/ci.yml`).

```sh
cargo test --workspace
cd apps/desktop && npm install && npm run tauri dev
```

Unter Windows (MSVC) braucht es zusätzlich CMake, die Visual Studio Build Tools und OpenSSL aus
vcpkg:

```powershell
git clone --recurse-submodules https://github.com/crazmoe/StarCLX
vcpkg install openssl:x64-windows-static-md
$env:OPENSSL_DIR = "$env:VCPKG_INSTALLATION_ROOT\installed\x64-windows-static-md"
cd apps\desktop; npm ci; npx tauri build --bundles nsis
```

Plattformteile liegen neben dem gemeinsamen Code mit derselben Schnittstelle
(`shortcuts_win.rs`, `instances_pipe.rs`, `plugins/headset/media_win.rs`, `sf-audio/src/wasapi.rs`,
`sf-headset/src/hid.rs`); was nur unter einem System gilt, steht hinter `#[cfg(windows)]` bzw.
`#[cfg(target_os = "linux")]`. Die CI prüft und baut jede Änderung auf beiden Systemen.

Texte der Oberfläche laufen über `t()` (deutscher Text als Schlüssel); Übersetzungen stehen in
`apps/desktop/src/lib/i18n/`. `npm run i18n:check` meldet fehlende Einträge.

`sfctl` (Kommandozeile für Skripte: Chat, Status, Anruf mit Ansage) ist in
[apps/sfctl/README.md](apps/sfctl/README.md) beschrieben.

## Lizenz

MIT, siehe [LICENSE](LICENSE).

Datenschutz: [PRIVACY.md](PRIVACY.md) (welche Daten StarCLX speichert und wohin es sie sendet).
