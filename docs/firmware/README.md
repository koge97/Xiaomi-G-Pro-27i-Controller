# Análisis del firmware

Qué hay dentro del Xiaomi G Pro 27i (`P27QBA-RGPGL`, EDID `XMI27B2`, firmware 1.0.07) y cómo funciona.

| Documento | Contenido |
|---|---|
| [FIRMWARE.md](FIRMWARE.md) | Estructura, arranque, local dimming, HDR, overdrive, modos de imagen, EEPROM, EDID, luz trasera y actualización |
| [COMANDOS-PC.md](COMANDOS-PC.md) | Comandos que el monitor acepta desde el PC, y cuáles no se deben usar |
| [MENU-OSD.md](MENU-OSD.md) | Menú reconstruido y textos de funciones que no aparecen en él |

## Descubrimientos principales

- **Windows no ve el local dimming.** No hay ningún código DDC/CI estándar para manejarlo; solo comandos del fabricante que escriben registros del chip.
- **El cambio es temporal.** Esos registros no actualizan el ajuste guardado, así que el menú del monitor puede mostrar otro nivel.
- **Con el local dimming apagado en el menú, el monitor entra en HDR sin él.** Si se enciende por software, al volver a SDR se apaga (medido en el monitor).
- **Fast, Faster y Fastest usan la misma tabla de overdrive.** Solo cambia la ganancia, que también sube con los Hz. Standard lo apaga.
- **El modo Estándar viene en DCI-P3**, no en sRGB.
- **180 Hz solo por DisplayPort.** HDMI llega a 144 Hz.
- **"Combinación de colores"** pone la luz trasera del color promedio de la pantalla.
- **Quedan restos de otras funciones y modelos:** Picture-in-Picture, pantalla dividida, MPRT y USB-C, sin nada que los active.

## Cómo se hizo

1. Volcado de la memoria flash del propio monitor, solo en modo lectura.
2. Descompresión del programa principal (CPU AEON R2) y análisis en Ghidra.
3. Contraste de las tablas principales con el binario.
4. Lecturas por DDC/CI en el monitor para confirmar lo que se pudo.

El volcado, el código descompilado y los gráficos **no se publican**: son propiedad de sus fabricantes y un volcado puede contener datos únicos de cada unidad. No los pidas en las incidencias.
