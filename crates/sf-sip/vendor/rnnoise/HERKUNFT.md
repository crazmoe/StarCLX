# RNNoise 0.2

Dateien aus dem Release-Archiv
https://github.com/xiph/rnnoise/releases/download/v0.2/rnnoise-0.2.tar.gz
(enthält das trainierte Modell `src/rnnoise_data.c`, das im Git-Repository
fehlt). Nur die Quellen für die Bibliothek; ohne Trainings- und
x86-Laufzeitumschaltung (nur deren Header). Lizenz: BSD-3-Clause (`COPYING`).
SHA-256 des Archivs: 90fce4b00b9ff24c08dbfe31b82ffd43bae383d85c5535676d28b0a2b11c0d37

Einzige Änderung: in `src/parse_lpcnet_weights.c` drei Grössenberechnungen
mit `(size_t)` (CodeQL: Multiplikation könnte in `int` überlaufen). Die
Werte stammen aus dem eingebauten Modell; am Verhalten ändert das nichts.
