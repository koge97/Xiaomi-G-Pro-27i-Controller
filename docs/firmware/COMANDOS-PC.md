# Xiaomi G Pro 27i (XMI27B2, firmware 1.0.07): comandos desde el PC
Obtenido leyendo el firmware descompilado. "Leído" = además confirmado en el monitor. De las escrituras solo se probaron brillo (`10`), contraste (`12`) y los registros de local dimming con `CC A7`; el resto **no se probó**.

> Varios comandos de esta lista pueden dejar el monitor inservible. No envíes los marcados como RIESGO, EVITAR, PELIGRO o NO USAR.

## 1. VCP estándar (DDC/CI 0x37; leer `01 xx`, escribir `03 xx HH LL`)
| VCP | Función | Leer | Escribir |
|---|---|---|---|
| 02 / 52 | Aviso de cambios / control activo | sí | 02: 1 = descartar aviso |
| 04 | Restablecer de fábrica | - | !=0 ejecuta. RIESGO: borra ajustes |
| 05 | Restablecer brillo y contraste | - | !=0: brillo 32, contraste 75 |
| 06 | Aceptado, sin efecto | - | - |
| 08 | Restablecer color | - | !=0 ejecuta |
| 0B | Incremento de temperatura | sí | no |
| 0C | Temperatura de color | sí | EVITAR: valores >=3 guardan 0x0B en "espacio de color", que solo tiene 0-3 |
| 0E 20 30 3E | Geometría/reloj analógico | valor fijo | aceptado, sin efecto |
| 10 | Brillo 0-100 | leído | sí; ignorado con DCR activo |
| 12 | Contraste 0-100 | leído | sí |
| 14 | Temp. de color | sí | 05 estándar, 0B cálido, 08 frío, 0C personalizado |
| 16 18 1A | Ganancia R / G / B 0-100 | sí | sí; pasa a "personalizado" |
| 1E | Autoajuste | sí | sin utilidad en entradas digitales |
| 53 | Patrón de prueba 0-5 | - | EVITAR (servicio) |
| 60 | Entrada | sí | 11 HDMI1, 12 HDMI2, 0F DP1, 10 DP2 |
| 62 | Volumen | sí | sí, sin tope propio: usar 0-100 |
| 68 | Idioma 0-17 | sí | sí |
| 6C 6E 70 | Nivel de negro R / G / B | sí | sí |
| 77 | Modo BurnIn 1/0 | - | EVITAR (fábrica) |
| AA AC AE | Orientación, frec. H, frec. V | sí | no |
| B2 B4 B6 A8 | Tipo de panel y similares | valor fijo | no |
| C0 | Horas de uso | leído | no |
| C6 C8 C9 DF FD | Clave, controlador, firmware, MCCS, propio | leído | no |
| CA | Bloqueo del OSD (1 bloquea, 2 libera) | sí | sí (efecto deducido del estándar) |
| CC | Idioma, tabla estándar | sí | sí |
| D6 | Energía | sí | 1 encender, 2-4 reposo, 5 apagar |
| DC | Modo | sí | solo 0: pone espacio de color "Nativo" |
| E3 ED | Estado interno | sí | no |
| F4 | Guardar en EEPROM | - | !=0 |
No hay ningún VCP de local dimming, HDR, overdrive, gamma, nitidez, DCR ni RGB trasero.
Faltan en la lista que declara el monitor (capabilities), pero existen: 0B 0C 0E 1E 20 30 3E 53 62 68 6C 6E 70 77 7B CA CC DC F4.

## 2. Otros comandos MCCS
07 informe de sincronía; 0C guardar ajustes; F3 pedir capabilities; C6/C8 leer/escribir VCP de dos bytes.

## 3. VCP 7B (subcomandos, no declarado)
Leer: 04 horas; 23/24 estado y lectura de tabla de 0x414 bytes; 25 datos de 5 bytes; 34 color; 36 brillo+contraste.
Escribir: 01 y 02 estados internos; 03 RIESGO, horas a cero + fábrica; 20/21/22 RIESGO, graba tabla de 0x414 bytes en EEPROM;
31 EVITAR, escribe preset fuera de rango; 32 guardar; 33 RGB; 35 brillo y contraste juntos (FF = no cambiar, FE = por defecto).

## 4. Fabricante, `CC` + subcomando
Lectura sin efectos: 36 ID de panel (leído); 3A versión "1.1.7"; 3F cadena; 8D 8E 8F búfer/checksum; A8 <dir 32 bits> leer registro (leído); A9 AC F0 F1 F3 F5 F8 F9 FD FE FF estado.
Escritura volátil: A7 <dir> <valor> escribir registro (así se maneja el local dimming); 3E brillo directo.
EVITAR (calibración/prueba): 29 2E 30 31 34 35 37 38 3B 3C 43 89 90 D0 D1 D2.
PELIGRO, actualización de firmware: F2 F4 F6 F7 FA. FB marca un estado en EEPROM y reinicia.
OJO, grupo de calibración: 32 33 39 40-42 44 46-49 50-54 56-5F 61 62 71 80 84 86 98 99 9A-9C 9F...
Antes de ejecutar cualquiera de ellos, incluso los que solo leen, el firmware pone local dimming en Medio y brillo al 100 %.
A0-A6 AA AB AD B0 B1: no hacen nada.

## 5. Fábrica: NO USAR
FB (leer `01 FB xx`, escribir `03 FB xx`): 10 12 14 16 18 1A 62 CC ajustes; 04 y E0 restablecer; E1 abre menú de fábrica; E2 sale; E4 BurnIn; E5 guardar; E6 modo fábrica con valores base; F0 F1 protección de EDID; F8 F9 leen/ESCRIBEN bloques de EEPROM (EDID, claves, tablas).
C0: 09 lee EEPROM; 02 la escribe (solo en modo fábrica); 11 03 / 11 00 activa / quita modo fábrica.

## 6. Local dimming
Ajuste en pref+0x10a: 0 Alto, 1 Medio, 2 Bajo, 3 Desactivado. Menú: página 0x34 -> 0x2860d4 -> 0x285f97.
| Nivel | 78 (nibble alto) | 3E (nibble bajo) | 4A | 8C bit 6 | 87 y 49 |
|---|---|---|---|---|---|
| Alto | F | 8 | FF | 1 | 00 |
| Medio | B | 6 | FF | 1 | 00 |
| Bajo | 8 | 1 | FF | 1 | F5 |
| Off | 0 | 0 | 00 | 0 | F5 |
Registros 0x2E8000xx vía CC A7. Además, 0x042C bit 2: 1 = local dimming, 0 = retroiluminación global.
Los valores coinciden con los del proyecto xiaomi-gpro27i-local-dimming. Los registros son volátiles y no actualizan pref+0x10a: el OSD puede mostrar otro valor.
EDID por DP: HDR10 (PQ), pico ~1037 nits, promedio ~872, mínimo ~0,04. No declara zonas ni local dimming.
