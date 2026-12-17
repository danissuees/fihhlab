### Novedades en fihhlab v0.7.0

- **Modo Orchid en Synths:** nuevo motor de acordes para todos los instrumentos de piano, modulares y bajos (manteniendo Omnichord y OP-1 intactos). Incluye matriz de acordes (`DIM`, `MIN`, `MAJ`, `SUS` + extensiones combinables `6`, `m7`, `M7`, `9`), dial de 9 voicings (`CLOSE` a `WIDE`), capa automática de bajo (`BASS`), `HOLD`, piano de 13 teclas (`C` a `C`) y 6 modos de ejecución (`CHORD`, `STRUM`, `SLOP`, `ARP`, `HARP` y `PAT`).
- **Nuevo instrumento `BASS LAB`:** teclado dedicado con 16 bajos distintos basados en 8 motores DSP propios (808 sub, 808 saturado, drill glide, P-Bass, Jazz Bass, Picked, Slap & Pop, contrabajo acústico, DX7 Lately Bass, House Donk FM, Reese, Moog Sub y Dubstep Wobble), con botón `MONO / POLY`.
- **Loops ilimitados:** se eliminaron los límites cortos de repeticiones en clips de batería, MIDI y audio para poder extender loops a lo largo de toda la canción.
- **Nuevas automatizaciones:**
  - Automatización de **volumen del Tape Master (`VOL`)**, aplicada tanto en reproducción como al exportar.
  - Automatización de **parámetros de plugins VST** directamente desde cada pista, con selector de slot y parámetro.
- **Mejoras en Remote (teléfono / tablet):** rediseño visual completo, soporte táctil del modo **Orchid** con envío en lote de baja latencia, soporte para `BASS LAB` / `MONO-POLY`, y corrección de audio y sincronización al tocar synths desde el teléfono.
- **Correcciones:**
  - El paneo manual y automatizado ahora se aplica después de la cadena de VSTs (post-insert), evitando que los plugins regresen la pista al centro.
  - Guardado `.fihh` más completo: ahora también persiste la ganancia del tape master, presets por banco de batería, configuración de metrónomo/count-in, presets de efectos y las nuevas curvas de automatización (`VOL` master y `VST`), manteniendo compatibilidad con proyectos anteriores.

### Instalación
- **Windows:** descarga y ejecuta `fihhlab-setup.exe` (o usa el ejecutable portable `fihhlab-windows-x86_64.exe`). Si ya tienes `0.6.7` o `0.6.8`, puedes actualizar directo desde la app.
- **Linux:** descarga `fihhlab-linux-x86_64` o ejecuta el script `install_linux.sh`.
