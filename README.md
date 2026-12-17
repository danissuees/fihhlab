# fihhlab

DAW ligero desarrollado en Rust para Windows y Linux, enfocado en baja latencia, buen rendimiento y flujo directo para grabar y producir.

## Funciones

- **Tracks (4 / 8 / 12 pistas):** audio, MIDI, batería, automatizaciones (track, parámetros de VST y volumen/efectos del tape master), multi-selección con `Alt + arrastrar`, loops ilimitados, recortes no destructivos, zoom libre y seguimiento de cursor (`FOLLOW`).
- **Piano Roll:** acordes con `Ctrl + click`, arpegios con `Shift + click`, arpegiador basado en otro clip, progresiones y reconocimiento automático de acordes.
- **Amps y Pedales:** amplificadores, gabinetes, cadena de pedales arrastrables, afinador integrado y presets editables.
- **Synths y Drums:** motores de sintetizador (incluyendo **Bass Lab** con 16 bajos dedicados y **modo Orchid** con acordes, voicings, strum, slop, arpegiador, arpa y patrones), caja de ritmos con kits acústicos y electrónicos, y soporte para controladores y pads MIDI.
- **Rack y Plugins:** mixer por canal, efectos integrados, tape master interactivo y soporte para plugins **VST3, VST2, CLAP y LADSPA**.
- **Audio:** **ASIO** (ASIO4ALL y drivers nativos) y **WASAPI** en Windows; **PipeWire / JACK** en Linux.
- **Importar y Exportar:** importación de múltiples formatos de audio (WAV, MP3, FLAC, OGG, M4A, etc.), guardado completo en archivos `.fihh` con recuperación ante cierres inesperados, y exportación a WAV, MP3 o stems.
- **Remote:** control remoto desde el teléfono mediante código QR en la misma red Wi-Fi (mixer, rack, pedales, synths y modo Orchid táctil).
- **Actualizaciones:** actualización directa desde la aplicación mediante GitHub Releases.

## Instalación

Descarga la última versión desde [Releases](https://github.com/danissuees/fihhlab/releases/latest):

### Windows
- Descarga y ejecuta **`fihhlab-setup.exe`** (no requiere permisos de administrador, incluye desinstalador, accesos directos y asociación de archivos `.fihh`).
- Si prefieres versión portable, descarga únicamente **`fihhlab-windows-x86_64.exe`**.

### Linux (CachyOS / Arch / otras distros)
```bash
curl -fsSL https://github.com/danissuees/fihhlab/releases/latest/download/install_linux.sh | bash
```
También puedes descargar directamente **`fihhlab-linux-x86_64`**, darle permisos de ejecución (`chmod +x`) y abrirlo. Para desinstalar después de usar el script, ejecuta `fihhlab-uninstall`.

## Compilar desde código

```bash
cargo run --release
```

En Linux se requieren `alsa`, `jack` (o `pipewire-jack`) y `pkg-config`.
