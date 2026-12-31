# Firmware del Xiaomi G Pro 27i (P27QBA-RGPGL / XMI27B2), V1.0.07

Análisis estático del volcado de 4 MB, sin enviar nada al monitor. Las direcciones son las del programa principal en memoria (base `0x203800`).

**Cómo leerlo**
- **[C]** Confirmado: se lee directamente en el código o en los datos.
- **[D]** Deducido: es la interpretación más probable, sin prueba directa.
- **[?]** No determinado.

"Confirmado" significa que el código lo hace, no que se haya probado en el monitor. `pref` es la estructura de ajustes (puntero en `0x3af3f8`).

Otros documentos: [COMANDOS-PC.md](COMANDOS-PC.md) (control por DDC) y [MENU-OSD.md](MENU-OSD.md) (menú).

## Resumen

1. **Overdrive:** los tres niveles usan la misma tabla; solo cambia la ganancia, según el nivel y los Hz.
2. **HDR:** es un modo de imagen aparte (el n.º 7), con ajustes propios y brillo inicial 100.
3. **Luz trasera:** "Combinación de colores" pone la luz del color promedio de la pantalla. No hay comando DDC para manejarla.
4. **EDID:** DisplayPort llega a 180 Hz y HDMI a 144 Hz. Poner HDR en "Desactivado" quita HDR del EDID.
5. **Actualización:** por la vía DDC no encontré verificación de firma, solo tamaño y un XOR.
6. **Protecciones:** no encontré control de temperatura en el programa principal.

## 1. Contenido de la flash

Solo el primer MB tiene datos; el resto está vacío (`FF`). [C]

| Bloque (posición en flash) | Contenido |
|---|---|
| `003e66` | Arranque: "SPI BOOT", prueba de memoria, volcado de excepciones. Compilado el 30-06-2022. Incluye código 8051 [D] |
| `01a7e0` | Casi todo `FF` |
| `033880` | Programa principal, 2,1 MB descomprimido, CPU AEON R2 |
| `0f97f0`, `0fa180` | Dos fuentes de 18×18 (228 y 303 glifos) |
| `0fb358` | 20 imágenes de un menú genérico de MStar |
| `0fc888` | Textos en inglés y chino de ese mismo menú |

El menú genérico menciona VGA, DVI, PIP y pantalla cuádruple. Es material de referencia del fabricante del chip, no funciones de este monitor. [D]

## 2. Arranque y tareas

Función principal: `0x282a7f`. [C]

1. Inicia el hardware y abre la consola serie.
2. Detecta la flash (`0x2615a8`).
3. Carga y valida los ajustes de la EEPROM (`0x2848c1`).
4. Si está el modo fábrica, enciende la luz trasera (`0x286383`).
5. Escribe los EDID si hace falta (`0x25a5c1`).
6. Comprueba la tecla de fábrica (`0x284dec`).
7. Entra en un bucle sin fin: señal, energía, teclas y menú, estado de ventanas (`0x282337`), temporizadores (`0x2824d8`) y local dimming (`0x2522be`).

Encendido del panel: `0x261b05`. Apagado: `0x261a35`. Ambos respetan esperas guardadas en `0x3adf1e`–`0x3adf26`.

## 3. Local dimming

48 × 24 = 1152 zonas. Bucle por cuadro: `0x2ca89e`. [C]

| Paso | Función | Qué hace |
|---|---|---|
| 1 | `0x2c6df6` | Lee las estadísticas de brillo de cada zona |
| 2 | `0x2c8381` | Calcula el valor de cada zona |
| 3 | `0x2c5f5d` | Aplica una tabla de ganancia |
| 4 | `0x2c7659` / `0x2c7082` | Filtro espacial: reparte luz a zonas vecinas |
| 5 | `0x2c7f47` | Filtro temporal: suaviza los cambios entre cuadros |
| 6 | `0x2c8b33` | Aplica la intensidad y el mínimo por zona |
| 7 | `0x2c5edb` | Curva de salida |
| 8 | `0x2c8bb9` | Compensación por zona y patrones de prueba |
| 9 | `0x2c62c7` / `0x2c82fb` | Envía los valores a los controladores LED por SPI |

**Paso 6, fórmula exacta** (`g` = intensidad 0–255, `m` = mínimo) [C]:

    si g > 128: g = g + 1
    zona = (g * zona + (256 - g) * 65280 + 128) / 256
    zona = máximo(zona, m * 256)

Con `g = 0` todas las zonas quedan al máximo, sin atenuación. Con `g = 255` se aplica el efecto completo.

**Niveles** (`0x285f97`, ajuste en `pref+0x10a`) [C]:

| Nivel | Valor | `78` | `3E` | `4A` | `87` y `49` |
|---|---|---|---|---|---|
| Alto | 0 | F | 8 | FF | 00 |
| Medio | 1 | B | 6 | FF | 00 |
| Bajo | 2 | 8 | 1 | FF | F5 |
| Off | 3 | 0 | 0 | 00 | F5 |

- **Curva de brillo:** el código usa una tabla con local dimming (`0x3acd06`: 16, 31, 46, 72, 96, 122, 148, 174, 200, 226, 255) y otra sin él (`0x3accf0`: 4351 a 65535, casi lineal). Cada valor equivale a 10 puntos de brillo e interpola entre ellos.
- **Patrones de prueba:** `0x2c8bb9` incluye media pantalla de demostración, una sola zona encendida y 9 ventanas.
- El significado de los registros `78`, `3E`, `87` y `49` procede del proyecto xiaomi-gpro27i-local-dimming (MIT); no lo deduje de forma independiente.

## 4. HDR

| `pref+0xf9` | Opción | Efecto |
|---|---|---|
| 0 | Automático | Entra en HDR según los metadatos de la señal (`0x209167`) |
| 1 | Activado | Fuerza el modo HDR |
| 2 | Desactivado | Quita el bloque HDR del EDID, así que Windows deja de ofrecerlo |

- En HDR se usa siempre el **perfil 7** (`0x2850d2`). Por eso muchos ajustes de SDR no influyen. [C]
- Cambiar desde o hacia "Desactivado" reescribe el EDID y reconecta la entrada: la pantalla parpadea. [C]
- El firmware convierte los brillos con una curva de codo (`0x29ccfe`) según el máximo de la señal y el del panel, con un tope de 10 000 nits. También admite HLG (`0x29dce9`). [C]
- Hay textos de metadatos incorrectos o ausentes: en esos casos aplica valores por defecto. [C]
- La curva final y la gestión de color ocurren en el chip. [?]

## 5. Tiempo de respuesta

Función `0x287c00`. Los tres niveles activos cargan tablas idénticas byte a byte (`0x3acd4c`, `0x3ad16c`, `0x3ad58c`). La diferencia es la ganancia [C]:

| Frecuencia | Fastest | Faster | Fast | Standard |
|---|---|---|---|---|
| Hasta 100 Hz | 17 | 7 | 3 | overdrive apagado |
| 101–144 Hz | 37 | 22 | 17 | overdrive apagado |
| 145 Hz o más | 52 | 33 | 22 | overdrive apagado |

(valores en decimal; en el firmware: `11 07 03`, `25 16 11`, `34 21 16`)

- La ganancia se calcula al aplicar un modo de imagen o cambiar la opción. No encontré que se recalcule cuadro a cuadro.
- Por eso, con VRR y FPS bajos podría usarse una ganancia pensada para más Hz. Si ves halos solo a FPS bajos, prueba un nivel menor. [D]

## 6. Modos de imagen

Valores de fábrica (tabla `0x3e5e3d`, copiados por `0x283c1e`) [C]:

| N.º | Modo | Brillo | Gamma | Respuesta | DCR | Espacio de color |
|---|---|---|---|---|---|---|
| 0 | Estándar | 32 | 2.2 | Fast | Off | DCI-P3 |
| 1 | Ahorro de energía | 20 | 2.2 | Standard | Off | DCI-P3 |
| 2 | Película | 50 | 2.4 | Standard | Off | DCI-P3 |
| 3 | Luz baja en azul | 40 | 2.2 | Standard | Off | Nativo |
| 4 | FPS | 50 | 2.0 | Fast | Off | DCI-P3 |
| 5 | RPG | 50 | 2.4 | Fast | Off | DCI-P3 |
| 6 | MOBA | 50 | 2.4 | Fast | Off | DCI-P3 |
| 7 | HDR | 100 | 2.2 | Standard | Off | Nativo |

- Comunes a todos: contraste 75, tono 50, saturación 50, realce de escenas oscuras 50.
- Nitidez (0–10): 5, salvo MOBA, que usa 6.
- Temperatura: normal en todos, salvo "Luz baja en azul" (tono LBL) y FPS (7200K).
- El realce de escenas oscuras va de 40 a 60, en pasos de 2.
- En "Ahorro de energía", subir el brillo por encima de 60 abre un aviso.
- **De fábrica, el modo Estándar viene en DCI-P3, no en sRGB.** Para colores fieles en web y escritorio hay que elegir sRGB.

**Espacios de color:** 0 sRGB, 1 DCI-P3, 2 Adobe RGB, 3 Nativo. Los tres primeros cargan una conversión (`0x206efb`); Nativo la apaga y permite elegir temperatura.

**Temperaturas de fábrica** (ganancia R/G/B, máximo 255; posible calibración propia en la EEPROM) [C]:

| Tono | R | G | B | Opción del menú |
|---|---|---|---|---|
| 5800K | 255 | 240 | 225 | Cálido |
| 6950K | 255 | 252 | 252 | Estándar |
| 7200K | 254 | 250 | 255 | (modo FPS) |
| 9300K | 226 | 231 | 255 | Frío |
| LBL | 255 | 255 | 179 | (luz baja en azul) |

## 7. Mapa de ajustes en la EEPROM

La EEPROM guarda la estructura `pref` tal cual, en tres bloques: `0x00`–`0x97` (fábrica), `0x98`–`0x13b` (usuario) y `0x13c`–`0x353` (8 perfiles de `0x43` bytes). [C]

| Posición | Contenido |
|---|---|
| `0x00`, `0x01` | Marcas de validez: `58`, `51`. Si faltan, se restauran valores de fábrica |
| `0x1d`, `0x25`, `0x2d`, `0x35`, `0x45` | Calibración 5800K, 6950K, 7200K, 9300K y LBL (R, G, B de 16 bits) |
| `0x4f`, `0x50` | SSC del panel: frecuencia y amplitud |
| `0x51`–`0x54` | Contador de uso; se guarda cada 1200 incrementos |
| `0x7b`–`0x7e` | Segundo contador, solo activo en un estado especial [D: BurnIn] |
| `0x98`–`0x99` | Banderas: bit 0 encendido, bit 1 modo fábrica, bit 2 BurnIn, bit 14 logo |
| `0xa1`–`0xa2` | Banderas: bit 12 protección de EDID |
| `0xa7` | Cambio automático de entrada |
| `0xa8` | Relación de aspecto |
| `0xac` | Multiventana: el código solo escribe 0 |
| `0xae` | Entrada activa |
| `0xcc` | Idioma |
| `0xe5`–`0xec` | Brillo de cada uno de los 8 perfiles |
| `0xf0` / `0x101` | Modo de imagen actual / modo de juego |
| `0xf8` | AdaptiveSync (0 de fábrica: apagado) |
| `0xf9` | HDR |
| `0xfa` | Mostrar frecuencia |
| `0xfd` | Modo juego |
| `0x109` | Luz indicadora de encendido |
| `0x10a` | Local dimming |
| `0x10c`–`0x10f` | Luz trasera: encendida, efecto, color, combinación de colores |
| `0x13b` | Estado de actualización: `BB` normal, `AA` recién actualizado |

**Cada perfil** empieza en `0x13c + n × 0x43`: `+0` contraste, `+3` gamma, `+4` respuesta, `+5` realce oscuro, `+6` temperatura, `+7` saturación, `+8` tono, `+9` DCR, `+A` espacio de color, `+B` nitidez, `+C`/`+E`/`+10` ganancia R/G/B del usuario.

El número de serie se lee aparte, desde `0x46bc`.

## 8. Menú de fábrica

Página `0x81`, tabla `0x3e496c`, 45 elementos. Los modos fábrica y BurnIn se activan al arrancar con una tecla concreta (`0x284dec`). [C]

| Opción | Qué modifica | Riesgo |
|---|---|---|
| R/G/B 6950K, 9300K, 5800K, 7200K, LBL | Calibración de color | **Alto**: se pierde la calibración |
| Patrón | Muestra colores fijos | Bajo |
| BurnIn | Modo de envejecimiento | Medio: queda guardado |
| EDIDWP | Protección contra escritura del EDID | **Alto** |
| LOGO | Logo de arranque | Bajo |
| Panel SSC Freq / Perm | Reloj del panel | **Alto**: puede dejarte sin imagen |
| Reset LightTime | Pone a cero las horas | Medio: irreversible |
| Exit | Sale | - |

También muestra versión `V1.0.07`, fecha `20240528`, chip `MTK-MT9800UWPT/HF`, panel `ME270QHB-NM1`, número de serie y suma de verificación.

El programa contiene además los textos "ADC", "Tcon", "EEPROM INIT", "FactoryReset" y "DDR SSC", que no asocié a ningún elemento de la página.

## 9. EDID por entrada

| | HDMI 1 y 2 | DisplayPort 1 y 2 |
|---|---|---|
| Rango VRR declarado | 48–144 Hz | 48–180 Hz |
| Modos 1440p | 60, 100, 120, 144 Hz | 60, 100, 120, 144, **165, 180 Hz** |
| FreeSync | Sí | Sí |
| HDMI VRR | Solo con AdaptiveSync activado | - |
| HDR | PQ; pico ~1037, promedio ~835 nits | PQ; pico ~1037, promedio ~872 nits |
| Reloj máximo declarado | 600 MHz | 730 MHz |

- **165 y 180 Hz** están solo en la extensión DisplayID, que un adaptador o sistema antiguo puede no leer. [D]
- El firmware elige entre cuatro juegos de EDID según HDR (activado o no) y AdaptiveSync (`0x21414b`).
- En los EDID de DisplayPort, AdaptiveSync no cambia los datos.

## 10. Luz trasera RGB

La controla un chip aparte por I²C, dirección `AA`. Cada orden se envía dos veces, con 10 ms de separación (`0x252a3b`). [C]

| Efecto | Mensaje |
|---|---|
| Apagada | `0A 00` |
| Color fijo | `0A 14 R G B suma` |
| Respiración | `0A 12 R G B p suma` (`p` = `0A`) |
| Efecto 3 | `0A 17 30 06` |
| Efecto 4 | `0A 15 0A 05` |

Los 12 colores están en `0x3277d8`: `0000FF`, `151575`, `30B0B0`, `50FF05`, `BAFF05`, `ED7000`, `FF2500`, `FF0707`, `900090`, `4B00B4`, `4D49BE`, `2002A0`. De fábrica, luz encendida con el último.

**Combinación de colores** (`0x2869d5`): mide el promedio R/G/B de la pantalla, suaviza el cambio y lo envía como color fijo. Es un "ambilight" de **un solo color** para toda la luz.

**¿Se puede manejar desde el PC?** No encontré ningún comando DDC que lea o cambie estos ajustes. Alternativa sin tocar el firmware: con "Combinación de colores" activada, la luz sigue lo que muestres en pantalla. [D]

## 11. Protecciones y apagado

- **Sin señal:** cuenta atrás y reposo, desde `0x2824d8`. [C]
- **Ajustes dañados:** al arrancar corrige valores fuera de rango (`0x282fb0`) o restaura los de fábrica.
- **Local dimming:** detecta más LED de los admitidos ("LED total numbers over SPEC") y fallos al iniciar el SPI. Solo vi mensajes de error, no un apagado.
- **HDCP:** gestiona HDCP 1.x y 2.x, con muchos mensajes de fallo.
- **Temperatura:** no encontré textos ni lógica. Podría estar en los controladores LED, la fuente o el código 8051. [?]

## 12. Mensajes de depuración

- El firmware tiene consola serie y unos 1000 textos de diagnóstico. [C]
- Las funciones `0x25a5de` y `0x25a5e0` están vacías: sus mensajes no salen en esta versión.
- Los que usan `0x2cba70` y `0x2cbb03` sí pueden salir por la consola.
- No identifiqué los pines ni la velocidad del puerto. [?]

## 13. Actualización de firmware

Descripción a partir del código. **No envíes estos comandos:** pueden dejar el monitor inservible.

| Comando `CC` | Función |
|---|---|
| `F0` / `F1` | Dirección del búfer / prueba fija `EF CD AB 89` |
| `F2` | Prepara la recepción y detiene el funcionamiento normal |
| `F3` / `F5` | Leen tamaño, posición y suma acumulada |
| `F4` | Recibe datos en la memoria RAM |
| `F6` | Cambia la posición de recepción |
| `F7` | **Borra y escribe la flash desde la dirección 0** |
| `F8` | Estado de la escritura |
| `FA` | Recepción alternativa: comprueba el tamaño y calcula un XOR |
| `FB` | Marca "recién actualizado" y reinicia |

- En esta vía **no encontré verificación de firma criptográfica**. `F7` escribe lo que haya en el búfer. [C para este código]
- Consecuencia práctica: un archivo equivocado no sería rechazado y la única recuperación segura sería un programador SPI con tu volcado original.
- No determiné si existe una actualización por USB ni el formato del archivo oficial. [?]

## 14. Restos de otros modelos

| Nombre en EDID | Fabricante (código) | Datos |
|---|---|---|
| P27FBA-RA | XMI (Xiaomi) | 1080p, 48–165 Hz |
| AS27UC-PRO | LHC | 4K, 48–68 Hz, 2019 |
| F27G3Q | SKY | 1440p, 48–120 Hz, 2020 |
| FREESYNC70-40, MStar Demo | - | Ejemplos de MStar |

Son datos sin uso para este monitor: los juegos activos apuntan a los EDID "Mi Monitor". También quedan MPRT, FreeSync Premium, USB-C, PIP y pantalla dividida, sin opción que los active. Indica una base de código compartida entre varios monitores. [D]

## 15. Lo que queda sin determinar

- Qué hace el chip con los registros de color, HDR y overdrive.
- El código 8051 del bloque de arranque.
- El control térmico, si existe.
- El puerto serie físico.
- El formato de actualización oficial.
