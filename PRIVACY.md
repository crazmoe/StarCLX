# Datenschutzerklärung für StarCLX / Privacy Policy for StarCLX

[Deutsch](#deutsch) · [English](#english)

Stand / Last updated: 31.12.2026 (StarCLX 2.3.7)

---

## Deutsch

Diese Erklärung gilt für das Programm **StarCLX** (Windows und Linux, alle Pakete: winget/Setup,
.deb, .rpm, AppImage, Flatpak), einen freien Client für STARFACE-Telefonanlagen. Sie beschreibt,
welche Daten StarCLX verarbeitet, wo sie gespeichert werden, wohin sie übertragen werden und wie
man sie löscht.

### Kurz gesagt

- StarCLX ist ein Programm auf Ihrem Rechner, kein Online-Dienst. Der Herausgeber (crazmoe)
  betreibt keine Server für StarCLX und **erhält keine Daten** von StarCLX: keine Telemetrie, keine
  Nutzungsstatistik, keine Werbung, keine Absturzberichte an den Herausgeber.
- StarCLX verbindet sich nur mit Systemen, die Sie oder Ihre Firma eintragen: der STARFACE-Anlage,
  optional einer Nextcloud, optional Türkameras, optional URLs/Programmen bei Anruf und optional
  einer Sammelstelle für Fehlerberichte (StarDash) Ihrer Firma.
- Verantwortlich für die Daten auf der Telefonanlage, in der Nextcloud und in StarDash ist deren
  Betreiber (meist Ihr Arbeitgeber), nicht der Herausgeber von StarCLX.

### 1. Welche Daten StarCLX verarbeitet

Damit StarCLX als Telefon- und Chat-Client funktioniert, lädt und zeigt es Daten Ihres Kontos auf
der STARFACE-Anlage an, bzw. sendet Ihre Eingaben dorthin:

- Anmeldung: Adresse der Anlage, Benutzer-ID, Anzeigename, Zugriffs- und Refresh-Token
  (OAuth2). Ihr **Passwort** geben Sie auf der Anmeldeseite der Anlage ein; StarCLX speichert es
  nicht.
- Telefonie: Rufnummern, Namen und Status von Gesprächen, Konferenzteilnehmer, Umleitungen,
  Parallelruf, Warteschlangen, Funktionstasten, Präsenz/Status von Kollegen. Die SIP-Zugangsdaten
  des Softphones holt StarCLX bei jeder Anmeldung von der Anlage und hält sie nur im Arbeitsspeicher.
- Gesprächsinhalte: Sprache des Softphones wird verschlüsselt (SRTP) direkt mit der Anlage
  ausgetauscht und von StarCLX **nicht aufgezeichnet**. Gesprächsaufnahmen startet und speichert die
  Anlage; StarCLX spielt sie nur ab.
- Adressbuch und Rufliste (inkl. Notizen und Rückruf-Markierungen), Voicemail, Aufnahmen: liegen
  auf der Anlage; StarCLX zeigt sie an und ändert sie auf Ihren Wunsch dort.
- Chat: Nachrichten, Gruppenchats und Dateien (XMPP über die Anlage).
- Einstellungen, die Sie in StarCLX vornehmen (Geräte, Töne, Ansichten, Favoriten usw.).
- Ein Protokoll (Log) zur Fehlersuche, siehe Abschnitt 4.

### 2. Was lokal auf Ihrem Rechner gespeichert wird

| Daten | Ort |
|---|---|
| Refresh-Token der Anlage, App-Passwort der Nextcloud | Schlüsselbund des Systems: Windows-Anmeldeinformationsverwaltung, unter Linux Secret Service (GNOME Schlüsselbund, KWallet) |
| Einstellungen inkl. gespeicherter Konten (Anlage, Benutzer-ID, Anzeigename), bestätigter Zertifikate, Nextcloud-Konto (Adresse, Benutzername), eingetragener Türkameras (Name und URL, ggf. mit Zugangsdaten in der URL) sowie Regeln für URL/Programm bei Anruf | `settings.json` im Konfigurationsordner |
| Zwischenspeicher der Nextcloud-Kontakte (für Anrufernamen) | `nextcloud-contacts.json` im Konfigurationsordner |
| Chatverlauf (höchstens 1000 Nachrichten je Gespräch), Liste der Gruppenchats | `chat-<Konto>.json` im Datenordner, nur für den angemeldeten Benutzer lesbar |
| Daten des Anmeldefensters (Cookies der Anmeldeseite der Anlage) | Ordner `webview` im lokalen Datenordner |
| Protokoll | `starclx.log` und `starclx.1.log` im Log-Ordner |
| Empfangene Chat-Dateien, gespeicherte Voicemails/Aufnahmen | Ordner, den Sie wählen (Standard: Downloads) |
| Nur wenn StarDash von der Firma eingeschaltet ist: Warteschlange nicht zugestellter Berichte, Liste der letzten 20 gesendeten Berichte, zufällige Installationskennung | Unterordner `support` im Log-Ordner |

Ordner:

- **Windows:** Konfiguration und Daten `%APPDATA%\ch.crazmoe.starcmx`, lokale Daten und Protokoll
  `%LOCALAPPDATA%\ch.crazmoe.starcmx` (Protokoll in `logs`). Der Name stammt vom Vorgänger
  StarCMX und wurde beibehalten.
- **Linux:** Konfiguration `~/.config/ch.crazmoe.starface-linuxclient`, Daten und Protokoll
  `~/.local/share/ch.crazmoe.starface-linuxclient` (Protokoll in `logs`). Im Flatpak liegen diese
  Ordner unter `~/.var/app/<App-ID>/`.
- Mit mehreren Instanzen (mehrere Anlagen) hat jede ein eigenes Unterverzeichnis `profiles/<Nr>`.

Lokale Daten werden nicht verschlüsselt, ausser denen im Schlüsselbund. Sie sind durch die
Dateirechte Ihres Benutzerkontos geschützt.

### 3. Wohin Daten übertragen werden

StarCLX überträgt Daten nur an folgende Empfänger, alle über verschlüsselte Verbindungen (HTTPS,
gRPC über TLS, SIP über TLS mit SRTP, XMPP mit TLS), ausser Sie tragen selbst eine
unverschlüsselte Adresse ein (z. B. eine Türkamera im lokalen Netz):

1. **Ihre STARFACE-Anlage** (Adresse, die Sie oder Ihre Firma eintragen): Anmeldung, Telefonie,
   Chat, Adressbuch, Rufliste, Voicemail, Aufnahmen, Präsenz. Ist die Anlage an die
   Cloud-Dienste der STARFACE GmbH angebunden, leitet die Anlage Anmeldung und Programmschnittstelle
   an deren zentrale Dienste weiter; dafür gilt die Datenschutzerklärung von STARFACE bzw. die
   Vereinbarung Ihrer Firma mit STARFACE.
2. **Nextcloud** (nur wenn Sie in den Einstellungen ein Konto verbinden): Anmeldung über den
   Nextcloud Login Flow (App-Passwort), Lesen und Schreiben von Kontakten (CardDAV), Hochladen von
   Aufnahmen und Notizen und Anlegen von Freigabelinks, jeweils nur auf Ihre Aktion.
3. **Türkameras** (nur eingetragene Kameras oder die Kamera-URL, die die Anlage bei einem Anruf
   einer Türsprechstelle nennt): StarCLX ruft das Bild ab, sendet aber keine Daten dorthin.
4. **URL oder Programm bei Anruf** (nur wenn Sie eine solche Regel anlegen): StarCLX öffnet die
   eingetragene Adresse im Browser bzw. startet das Programm und übergibt dabei die Rufnummer des
   Anrufers. Was der Empfänger damit tut, bestimmt dessen Betreiber.
5. **StarDash, die Fehlerberichte-Sammelstelle Ihrer Firma** (nur wenn Ihre Firma dies in der
   Vorgabedatei `starclxrc`, Abschnitt `[Support]`, einschaltet; Benutzer können es nicht selbst
   einschalten). Dann sendet StarCLX:
   - Fehlerberichte, die Sie per Knopf senden, und automatische Berichte bei Absturz,
     Softphone-, Anmelde- oder Verbindungsfehlern (höchstens 10 pro Tag; die Firma kann sie
     einschränken oder abschalten).
     Ein Bericht enthält Rechnername, Programmversion, Betriebssystem, Adresse der Anlage, Ihren
     Kommentar und das Protokoll. Vor dem Versand werden Token, Passwörter und Zugangsdaten
     entfernt, externe Rufnummern gekürzt und unkenntlich gemacht, Namen, E-Mail-Adressen,
     Chat-Texte und Notizen ersetzt.
   - Statusmeldungen (standardmässig alle 15 Minuten): ob Anlage, Chat und Softphone verbunden
     sind, Laufzeit und Fehlerzähler, bewusst ohne Benutzer, Präsenz und Gespräche.
   - StarCLX zeigt beim ersten Start einen Hinweis darauf; unter Einstellungen sind Sammelstelle
     und gesendete Berichte einsehbar. StarDash betreibt Ihre Firma auf eigenen Servern.

Zusätzlich nutzt StarCLX Funktionen des Betriebssystems (Benachrichtigungen, Schlüsselbund,
Audiogeräte, Medientasten). Unter Windows zeigt StarCLX seine Oberfläche mit Microsoft Edge
WebView2; fehlt diese Laufzeit, lädt das Setup sie von Microsoft herunter. Für WebView2 gelten die
Datenschutzbestimmungen von Microsoft. Weitere Empfänger gibt es nicht. StarCLX prüft insbesondere nicht von
sich aus auf Updates; unter Windows erledigt das winget, unter Linux die Paketverwaltung.

### 4. Protokoll

StarCLX schreibt ein Protokoll zur Fehlersuche auf Ihren Rechner. Es kann Rufnummern, Namen von
Gesprächspartnern und technische Angaben zu Verbindungen enthalten (im ausführlichen Modus mehr).
Es ist auf zwei Dateien zu je höchstens 5 MB begrenzt; ältere Einträge werden überschrieben. Das
Protokoll verlässt den Rechner nur, wenn Sie es selbst speichern und weitergeben (Einstellungen →
Protokoll) oder wenn StarDash wie in Abschnitt 3 beschrieben eingeschaltet ist.

### 5. Aufbewahrung und Löschung

- Abmelden (Profilmenü → Abmelden) widerruft das Token bei der Anlage, soweit möglich, und löscht
  es aus dem Schlüsselbund. Nextcloud trennen löscht das App-Passwort aus dem Schlüsselbund.
- Chatverlauf: höchstens 1000 Nachrichten je Gespräch lokal; ältere werden verworfen.
- Protokoll: höchstens zwei Dateien zu 5 MB, laufend überschrieben.
- Fehlerberichte-Warteschlange: höchstens 20 Berichte bzw. 20 MB, gelöscht nach Zustellung.
- Alle übrigen lokalen Daten bleiben, bis Sie sie löschen. Um alles zu entfernen: abmelden,
  Programm deinstallieren (das Windows-Setup bietet beim Deinstallieren an, die App-Daten zu
  löschen) und die in Abschnitt 2 genannten Ordner löschen.
- Daten auf der Anlage, in der Nextcloud und in StarDash werden nach den Regeln des jeweiligen
  Betreibers aufbewahrt und gelöscht. Wenden Sie sich dafür an diesen (meist Ihre IT).

### 6. Ihre Einstellmöglichkeiten

- Nextcloud, Türkameras, URL/Programm bei Anruf, Autostart und ausführliches Protokoll sind aus,
  bis Sie sie einschalten, und lassen sich jederzeit ausschalten. Das Öffnen von `tel:`-Links ist
  eingeschaltet und lässt sich ausschalten.
- Das Protokoll können Sie einsehen und exportieren (Einstellungen → Protokoll).
- Ist StarDash eingeschaltet, sehen Sie unter Einstellungen, wohin Berichte gehen und welche
  gesendet wurden; Berichte per Knopf senden Sie nur, wenn Sie es wollen.
- Ihre Rechte nach Datenschutzrecht (Auskunft, Berichtigung, Löschung) bezüglich Daten auf der
  Anlage, der Nextcloud oder in StarDash richten Sie an deren Betreiber. Der Herausgeber von
  StarCLX hat auf diese Daten keinen Zugriff.

### 7. Kinder

StarCLX richtet sich an Benutzer von Firmen-Telefonanlagen und ist nicht für Kinder bestimmt.

### 8. Änderungen und Kontakt

Änderungen dieser Erklärung werden in dieser Datei im Repository veröffentlicht; der Verlauf ist
in Git nachvollziehbar. Fragen: <https://github.com/crazmoe/StarCLX/issues>.

StarCLX ist kein Angebot der STARFACE GmbH.

---

## English

This policy applies to the program **StarCLX** (Windows and Linux, all packages: winget/setup,
.deb, .rpm, AppImage, Flatpak), a free client for STARFACE phone systems. It describes which data
StarCLX processes, where it is stored, where it is transmitted and how to delete it.

### Summary

- StarCLX is a program on your computer, not an online service. The publisher (crazmoe) runs no
  servers for StarCLX and **receives no data** from StarCLX: no telemetry, no usage statistics, no
  advertising, no crash reports to the publisher.
- StarCLX only connects to systems that you or your company configure: the STARFACE phone system,
  optionally a Nextcloud, optionally door cameras, optionally URLs/programs on calls, and optionally
  your company's error report collector (StarDash).
- The operator of the phone system, the Nextcloud and StarDash (usually your employer) is
  responsible for the data held there, not the publisher of StarCLX.

### 1. Data StarCLX processes

To work as a phone and chat client, StarCLX loads and displays data of your account on the
STARFACE system and sends your input there:

- Sign-in: phone system address, user ID, display name, access and refresh tokens (OAuth2). You
  enter your **password** on the phone system's sign-in page; StarCLX does not store it.
- Telephony: phone numbers, names and state of calls, conference participants, redirects,
  parallel ringing, queues, function keys, presence/status of colleagues. StarCLX fetches the
  softphone's SIP credentials from the phone system at each sign-in and keeps them in memory only.
- Call content: softphone audio is exchanged encrypted (SRTP) directly with the phone system and
  is **not recorded** by StarCLX. Call recordings are started and stored by the phone system;
  StarCLX only plays them back.
- Address book and call history (including notes and call-back marks), voicemail, recordings: held
  on the phone system; StarCLX displays them and changes them there at your request.
- Chat: messages, group chats and files (XMPP via the phone system).
- Settings you make in StarCLX (devices, sounds, views, favorites etc.).
- A log for troubleshooting, see section 4.

### 2. What is stored locally on your computer

| Data | Location |
|---|---|
| Phone system refresh token, Nextcloud app password | System keyring: Windows Credential Manager; on Linux Secret Service (GNOME Keyring, KWallet) |
| Settings including saved accounts (phone system, user ID, display name), accepted certificates, Nextcloud account (address, user name), configured door cameras (name and URL, possibly with credentials in the URL) and rules for URL/program on calls | `settings.json` in the configuration folder |
| Cache of Nextcloud contacts (for caller names) | `nextcloud-contacts.json` in the configuration folder |
| Chat history (at most 1000 messages per conversation), list of group chats | `chat-<account>.json` in the data folder, readable only by the signed-in user |
| Sign-in window data (cookies of the phone system's sign-in page) | `webview` folder in the local data folder |
| Log | `starclx.log` and `starclx.1.log` in the log folder |
| Received chat files, saved voicemails/recordings | Folder you choose (default: Downloads) |
| Only if StarDash is enabled by your company: queue of undelivered reports, list of the last 20 sent reports, random installation ID | `support` subfolder of the log folder |

Folders:

- **Windows:** configuration and data `%APPDATA%\ch.crazmoe.starcmx`, local data and log
  `%LOCALAPPDATA%\ch.crazmoe.starcmx` (log in `logs`). The name comes from the predecessor
  StarCMX and was kept.
- **Linux:** configuration `~/.config/ch.crazmoe.starface-linuxclient`, data and log
  `~/.local/share/ch.crazmoe.starface-linuxclient` (log in `logs`). With Flatpak these folders are
  under `~/.var/app/<app ID>/`.
- With several instances (several phone systems) each has its own subfolder `profiles/<no>`.

Local data is not encrypted, except data in the keyring. It is protected by the file permissions
of your user account.

### 3. Where data is transmitted

StarCLX transmits data only to the following recipients, all over encrypted connections (HTTPS,
gRPC over TLS, SIP over TLS with SRTP, XMPP with TLS), unless you enter an unencrypted address
yourself (e.g. a door camera on the local network):

1. **Your STARFACE phone system** (address entered by you or your company): sign-in, telephony,
   chat, address book, call history, voicemail, recordings, presence. If the phone system is
   connected to the cloud services of STARFACE GmbH, it redirects sign-in and the program interface
   to those central services; STARFACE's privacy policy or your company's agreement with STARFACE
   applies to that.
2. **Nextcloud** (only if you connect an account in the settings): sign-in via Nextcloud Login
   Flow (app password), reading and writing contacts (CardDAV), uploading recordings and notes and
   creating share links, each only on your action.
3. **Door cameras** (only configured cameras, or the camera URL the phone system provides when a
   door intercom calls): StarCLX fetches the image but sends no data there.
4. **URL or program on call** (only if you create such a rule): StarCLX opens the configured
   address in the browser or starts the program and passes the caller's number. What the recipient
   does with it is determined by its operator.
5. **StarDash, your company's error report collector** (only if your company enables it in the
   policy file `starclxrc`, section `[Support]`; users cannot enable it themselves). StarCLX then
   sends:
   - Error reports you send with the button and automatic reports on crashes, softphone, sign-in
     or connection errors (at most 10 per day; the company can restrict or disable them). A report contains
     computer name, program version, operating system, phone system address, your comment and the
     log. Before sending, tokens, passwords and credentials are removed, external phone numbers are
     shortened and made unrecognizable, and names, email addresses, chat texts and notes are
     replaced.
   - Status messages (every 15 minutes by default): whether phone system, chat and softphone are
     connected, uptime and error counts, deliberately without user, presence or calls.
   - StarCLX shows a notice about this on first start; the collector and sent reports can be
     viewed in the settings. Your company runs StarDash on its own servers.

StarCLX also uses operating system features (notifications, keyring, audio devices, media keys).
On Windows, StarCLX renders its interface with Microsoft Edge WebView2; if that runtime is missing,
the setup downloads it from Microsoft. Microsoft's privacy terms apply to WebView2. There are no
other recipients. In particular, StarCLX does not check for updates on its own; on
Windows winget does that, on Linux the package manager.

### 4. Log

StarCLX writes a troubleshooting log on your computer. It may contain phone numbers, names of call
partners and technical connection details (more in verbose mode). It is limited to two files of at
most 5 MB each; older entries are overwritten. The log only leaves your computer if you save and
share it yourself (Settings → Log) or if StarDash is enabled as described in section 3.

### 5. Retention and deletion

- Signing out (profile menu → Sign out) revokes the token at the phone system where possible and
  deletes it from the keyring. Disconnecting Nextcloud deletes the app password from the keyring.
- Chat history: at most 1000 messages per conversation locally; older ones are discarded.
- Log: at most two files of 5 MB, continuously overwritten.
- Error report queue: at most 20 reports or 20 MB, deleted after delivery.
- All other local data remains until you delete it. To remove everything: sign out, uninstall the
  program (the Windows setup offers to delete the app data when uninstalling) and delete the
  folders listed in section 2.
- Data on the phone system, in Nextcloud and in StarDash is retained and deleted according to the
  rules of the respective operator. Contact them (usually your IT department).

### 6. Your controls

- Nextcloud, door cameras, URL/program on call, autostart and the verbose log are off until you
  turn them on and can be turned off at any time. Handling of `tel:` links is on and can be turned
  off.
- You can view and export the log (Settings → Log).
- If StarDash is enabled, the settings show where reports go and which were sent; you send
  reports with the button only if you want to.
- Exercise your data protection rights (access, rectification, erasure) regarding data on the
  phone system, Nextcloud or StarDash with their operator. The publisher of StarCLX has no access
  to this data.

### 7. Children

StarCLX is intended for users of business phone systems and is not directed at children.

### 8. Changes and contact

Changes to this policy are published in this file in the repository; the history is visible in
Git. Questions: <https://github.com/crazmoe/StarCLX/issues>.

StarCLX is not a product of STARFACE GmbH.
