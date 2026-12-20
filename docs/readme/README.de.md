# MMO Mouse Control

[日本語](../../README.md) · [English](README.en.md) · [简体中文](README.zh-Hans.md) · [繁體中文](README.zh-Hant.md) · [한국어](README.ko.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch** · [Português](README.pt.md)

Ein Tool für Windows 10/11 (x64) zur Konfiguration von Mäusen mit mehreren Tasten. Passe Tastenbelegung, DPI, Beleuchtung und auf der Maus gespeicherte Profile an. Einstellungen lassen sich sichern und wiederherstellen.

Auf der Maus gespeicherte Tastenbelegungen funktionieren auch nach dem Schließen der App. Die App muss nicht im Hintergrund laufen.

## Installation

Lade **MMOMouseControl-Setup-0.12.14-x64.exe** über [GitHub Releases](https://github.com/nekomimiyks/mmo-mouse-control/releases/latest) herunter und führe die Datei aus. Falls du die portable Version genutzt hast, wähle ihren Ordner im Setup. Wähle am Ende **Ja** zum Starten oder **Nein** zum Beenden.

Beim Aktualisieren beendet das Setup die laufende installierte App vor dem Austausch. Wenn die App auf eine Bestätigung wartet, bestätige sie und starte das Setup erneut.

## Neu in 0.12.14

- Falls nach dem PC-Start oder dem erneuten Anschließen per USB einige Maustasten nicht reagieren, führt ein neuer Link zur dynamischen Beleuchtung in den Windows-Einstellungen.
- Wählen Sie dort die betroffene Maus aus und deaktivieren Sie die dynamische Beleuchtung für diese Maus manuell. Die App ändert diese Einstellung nicht.

Die Installation erstellt eine Desktopverknüpfung. In der GitHub-Ausgabe kannst du unter **Update-Einstellungen** die Prüfung beim Start aktivieren. Sie ist standardmäßig aus. Microsoft Store verwaltet die Updates der Store-Ausgabe. Wähle bei einer neuen Version **Aktualisieren**, um das geprüfte Installationsprogramm herunterzuladen und zu starten.

## Einstellungen sichern und wiederherstellen

Wähle unter **Sicherung** den Punkt **Speicherort wählen**, um eine `.mmo-backup`-Datei zu speichern. Öffne sie mit **Einstellungen laden**. Mit **Ja** werden die Profile auf die Maus geschrieben, mit **Nein** bleiben sie in der Vorschau. Die App-Einstellungen werden beim nächsten Start übernommen.

## Kompatibilität

- An der Hardware getestet: kabelgebundene Redragon M908 Impact und Logitech G600r (in Japan Logicool G600r).
- Voraussichtlich kompatibel laut veröffentlichten USB-IDs: kabelgebundene [Monster Pusat V8 MMO](https://github.com/dokutan/mouse_m908/blob/965d71f957023ebdfe9bc3ea8d2affbfb21c10ff/README.md#supported-mice) und [Logitech G600](https://github.com/libratbag/piper/blob/master/data/svgs/svg-lookup.ini). Diese Modelle wurden mit dieser App noch nicht getestet.

## Anzeigesprachen

Japanisch, Englisch, vereinfachtes Chinesisch, traditionelles Chinesisch, Koreanisch, Spanisch, Französisch, Deutsch und Portugiesisch.

Öffne **G600 / G600r → Einstellungen → Sprache**. **Automatisch / Windows** verwendet die Windows-Anzeigesprache und wechselt zu Englisch, wenn diese Sprache nicht verfügbar ist. Die Einstellung gilt für die G600 / G600r-Ansicht. Die M908 / Pusat V8-Ansicht ist auf Japanisch.

## Screenshots

Die Screenshots zeigen Beispieleinstellungen.

### Wiederherstellung bestätigen

![Wiederherstellung bestätigen](../../screenshots/localized/de/backup.png)

### G600r-Einstellungen

![G600r-Einstellungen](../../screenshots/localized/de/settings.png)

### G600r-Tastenbelegung

![G600r-Tastenbelegung](../../screenshots/localized/de/buttons.png)

![Über die App 0.12.14](../../screenshots/localized/de/about.png)

## Aus dem Quellcode bauen

Installiere unter Windows die Rust-GNU-Toolchain, den MinGW-Ressourcencompiler und die Cargo-Abhängigkeiten. Führe **./build.ps1** in PowerShell aus.

[Lizenz](../../LICENSE) · [Drittanbieterhinweise](../../THIRD_PARTY.md) · [Datenschutzerklärung](../../PRIVACY.md)
