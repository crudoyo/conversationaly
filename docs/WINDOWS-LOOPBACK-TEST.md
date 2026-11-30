# Conversationaly 1.4.2-wasapi.1

Windows-x64-Testversion auf Basis von 1.4.1. Die Freigabe für den Alltag hängt von der Geräteprüfung ab.

## Changelog

- Windows-Loopback öffnet den ausgewählten Wiedergabe-Endpunkt zuerst mit seinem WASAPI-Mixformat. Wenn das Öffnen oder Starten fehlschlägt, prüft die App weitere Formate am selben Endpunkt.
- Bei einem Startfehler der Systemquelle wird die Aufnahme abgebrochen. Die Oberfläche bietet einen neuen Start nur mit Mikrofon an, sofern ein Mikrofon ausgewählt ist.
- Zwei Pegel und Statusanzeigen unterscheiden Signal, Stille, Pause, deaktivierte Quellen und gemeldete Streamfehler.
- In der Geräteauswahl kann jede Quelle einzeln ausgeschaltet werden. Eine Standardauswahl bleibt aktiv, wenn für die andere Quelle ein konkretes Gerät gewählt wird.
- Debug-Logs zeigen Endpunkt-ID, Abtastrate, Kanäle, Sample-Format und das Ergebnis des Fallbacks.

## Ursache und Umsetzung

Conversationaly 1.4.1 wählte beim namentlich aufgelösten Windows-Ausgang den ersten Stereo-F32-Eintrag aus `supported_output_configs()`. Auf den betroffenen Ausgängen waren das 8 kHz. CPAL 0.18.1 listet dort auch Wiedergabeformate, die Shared Mode mit `AUTOCONVERTPCM` umwandeln kann. Bei Loopback öffnet CPAL auf dem Render-Endpunkt einen Shared-Mode-Eingabestream mit `LOOPBACK`. Dieser Pfad prüft `IsFormatSupported` und akzeptiert nur ein nativ unterstütztes Format. Der abgelehnte Stream lieferte weder der Transkription noch der MP4-Datei Samples. Der Recorder meldete trotzdem eine laufende Sitzung mit der einzigen geöffneten Quelle.

Die App priorisiert jetzt `default_output_config()`, das bei CPAL aus `GetMixFormat` stammt. Ersatzformate werden nach Kanalzahl, Nähe zur nativen Abtastrate und Sample-Format geordnet und ohne doppelte Versuche geprüft. Erst nach erfolgreichem Öffnen baut die App den Audioprozessor für die bestätigte Konfiguration auf. Der vorhandene Downmix und Resampler liefern weiter 48-kHz-Mono an den Mixer. Dessen Signal geht an den MP4-Saver und in 16 kHz an die lokale Transkription. Ein fehlender ausgewählter Ausgang wird gemeldet, weil auf einem anderen Endpunkt unter Umständen eine andere Anwendung zu hören wäre.

Auch die Tauri-Aufrufparameter wurden korrigiert. Tauri erwartet standardmäßig camelCase. Die bisherigen optionalen snake_case-Argumente konnten dazu führen, dass die gewählten Quellen und der Meeting-Titel im Startaufruf fehlten.

## Vergleich und Quellen

- TypeWhisper für Windows löst konkrete Endpunkte über ihre Windows-ID auf. Für den Standardausgang fragt es `Render/Multimedia` ab und übergibt den aktiven Endpunkt an NAudio `WasapiLoopbackCapture`. Über einen eigenen Eintrag kann es vorhandenes Stereo Mix als Capture-Endpunkt verwenden. Das ist eine zusätzliche Auswahlmöglichkeit. [TypeWhisper-Quellcode](https://github.com/TypeWhisper/typewhisper-win/blob/3976c9c5d8508e14201a9269d20519b5f1c2bf89/src/TypeWhisper.WinUI/Platform/SystemAudioCaptureService.cs)
- NAudio startet die Loopback-Aufnahme im Shared Mode mit dem Mixformat des Endpunkts. TypeWhisper dekodiert anhand des tatsächlichen Wave-Formats, mischt Kanäle nach Mono, resampelt nach 16 kHz und ergänzt Stille bei Paketlücken auf einer gemeinsamen Aufnahmezeitachse. Der Recorder startet Mikrofon und Systemsound als getrennte Quellen und mischt sie anschließend. Bei einem Fehler im Loopback-Start meldet TypeWhisper den Fehler. Der WaveIn-Fallback gehört zur Mikrofonaufnahme. [NAudio](https://github.com/naudio/NAudio) · [TypeWhisper-Recorder](https://github.com/TypeWhisper/typewhisper-win/blob/3976c9c5d8508e14201a9269d20519b5f1c2bf89/src/TypeWhisper.WinUI/RecorderCaptureAdapter.cs)
- Die Umsetzung folgt der dokumentierten WASAPI-Formatauswahl. Conversationaly steht unter MIT und TypeWhisper für Windows unter GPLv3. Es wurde kein TypeWhisper-Code übernommen. Ein nativer Ersatz für CPAL bleibt eine Option, falls ein Endpunkt sein Mixformat nur in einer von CPAL nicht abbildbaren WAVEFORMATEXTENSIBLE-Variante annimmt. [Microsoft WASAPI](https://learn.microsoft.com/windows/win32/coreaudio/device-formats) · [CPAL 0.18.1](https://docs.rs/crate/cpal/0.18.1/source/src/host/wasapi/device.rs)
- Meetily dokumentiert einen Windows-Aufnahmefehler in #135 und einen Fix für zurückgesetzte Windows-Ausgangsgeräte in 0.2.1. Die CPAL-Änderung #1306 dokumentiert Fehler bei Formatabfragen. Diese Referenzen behandeln verwandte Fälle. Die Auswahl des 8-kHz-Wiedergabeformats in Conversationaly 1.4.1 ist durch Quellcode und Anwendungslog belegt. [Meetily #135](https://github.com/Zackriya-Solutions/meetily/issues/135) · [Meetily 0.2.1](https://github.com/Zackriya-Solutions/meetily/discussions/352) · [CPAL #1306](https://github.com/RustAudio/cpal/pull/1306) · [Tauri-Aufrufparameter](https://v2.tauri.app/develop/calling-rust/#passing-arguments)

## Installation und Rückkehr zu 1.4.1

1. Conversationaly vollständig beenden, auch im Infobereich. Bei laufender Aufnahme zuerst stoppen und speichern.
2. `%APPDATA%\com.conversationaly.ai` und den Aufnahmeordner sichern. Der Windows-Standard ist `Music\conversationaly-recordings` im Benutzerprofil. Einen abweichenden Aufnahmeordner ebenfalls sichern.
3. Den x64-NSIS-Installer aus diesem Pre-Release laden und seinen SHA-256-Wert mit `SHA256SUMS.txt` vergleichen. Der Fork-Installer ist unsigniert. SmartScreen oder eine Organisationsrichtlinie kann die Installation blockieren.
4. Das Setup über der vorhandenen NSIS-Installation ausführen. Produktname, Paketkennung und Datenbankschema entsprechen 1.4.1. Bei einer vorhandenen MSI- oder Scoop-Installation kann die Paketverwaltung kollidieren. Vor einem Wechsel der Installationsart erst die Datensicherung prüfen.
5. Beim ersten Start prüfen, ob vorhandene Meetings, Einstellungen und Modelle sichtbar sind. Zur Rückkehr den offiziellen 1.4.1-Installer verwenden. Falls das Setup kein Downgrade anbietet, erst die Test-App mit gesicherten Daten deinstallieren und 1.4.1 neu installieren. Die Testversion übernimmt die vorhandene Updater-Konfiguration und veröffentlicht keinen eigenen Updater-Feed.

## Geräteprüfung

1. Im Windows-Lautstärkemixer das gewünschte Ausgabegerät prüfen. In Conversationaly dasselbe Gerät unter **System Audio** auswählen. **Auto-save audio** aktivieren.
2. Mit Jabra Evolve2 40 SE eine Aufnahme starten. Nach einigen stillen Sekunden eine Sprachdatei abspielen und in einer Pause selbst einen anderen Satz sprechen. Prüfen, ob beide Pegel separat reagieren und beide Sätze im Live-Transkript und in `audio.mp4` vorkommen.
3. Mit **Microphone → Off** nur die Sprachdatei aufnehmen, anschließend mit **System Audio → Off** nur selbst sprechen. Prüfen, ob Pegel, Transkript und MP4 jeweils zur ausgewählten Quelle passen.
4. Die Versuche mit internen Lautsprechern und einem Bluetooth-Headset wiederholen. Bei Bluetooth auch den Fall mit dem Headset als Mikrofon prüfen, weil Windows dann gegebenenfalls das Audio-Profil wechselt.
5. Das USB-Headset während einer Aufnahme abziehen. Prüfen, ob der ausgefallene Pegel als nicht verfügbar angezeigt wird und die andere Quelle weiter aufnimmt. Nach dem Wiederanstecken oder einem Wechsel des Windows-Ausgangs für eine weitere Aufnahme erneut das tatsächlich verwendete Gerät auswählen.
6. Einen Start versuchen, während ein vorher ausgewählter Ausgang getrennt ist. Die Aufnahme muss warten, bis die reine Mikrofonaufnahme bestätigt wird. Bei Ablehnung darf keine Aufnahme laufen. Eine korrekt geöffnete, stille Systemquelle muss als **Quiet** erscheinen.

Der GitHub-Actions-Build prüft Formatauswahl, Fallbacks, fehlende Endpunkte und den synthetischen Signalweg vom Mixer in Transkription und MP4. USB, Bluetooth, Gerätewechsel während einer Sitzung, die tatsächliche Erkennung gesprochener Sätze sowie das Upgrade einer vorhandenen Installation sind Teil der Geräteprüfung.
