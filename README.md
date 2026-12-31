<div align="center">
<img src="icono/app.png" width="96" alt="">

# Xiaomi G Pro 27i Controller

Controla el monitor **Xiaomi G Pro 27i Mini LED** desde Windows 11: brillo, contraste, **local dimming**, HDR y entrada.

[**Descargar**](https://github.com/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest) · [Análisis del firmware](docs/firmware/README.md)

<img src="docs/img/ventana.png" width="560" alt="Ventana principal"> <img src="docs/img/panel.png" width="290" alt="Panel rápido">
</div>

> **English:** unofficial Windows 11 tray app for the Xiaomi G Pro 27i Mini LED monitor (NVIDIA GPU required). It controls brightness, contrast, local dimming, HDR and input over DDC/CI. The interface and docs are in Spanish.

## Qué hace

- **Local dimming desde el PC:** Off, Bajo, Medio y Alto. Windows no ofrece ninguna forma de hacerlo.
- **Local dimming automático:** pone Alto al activar HDR y recupera el nivel anterior al volver a SDR.
- **HDR** de Windows, solo en este monitor.
- **Brillo, contraste y entrada** (DisplayPort 1/2, HDMI 1/2).
- **Panel rápido en la bandeja**, al estilo de Windows 11, con dos diseños.
- **Atajos de teclado globales** a tu elección.
- **Varios monitores** del mismo modelo, juntos o por separado.
- **Línea de comandos**, para scripts.

## Requisitos

- Xiaomi G Pro 27i (`P27QBA-RGPGL`, aparece como `XMI27B2`).
- Tarjeta **NVIDIA**, con el monitor conectado a ella.
- Windows 11 de 64 bits.

El local dimming solo se habilita si el programa reconoce el panel y el firmware (**1.0.0.7**). Con otra versión, lo demás sigue funcionando.

## Instalación

En [Releases](https://github.com/koge97/Xiaomi-G-Pro-27i-Controller/releases/latest) hay dos opciones:

- `control-xiaomi-x.y.z-setup.exe`: instalador. No pide permisos de administrador.
- `control-xiaomi-x.y.z-portatil.zip`: descomprimir y abrir.

El programa no está firmado, así que Windows puede mostrar un aviso de SmartScreen. Puedes comprobar la descarga con `SHA256SUMS.txt`, o compilarlo tú.

## Uso

Clic izquierdo en el icono de la bandeja: panel rápido. Clic derecho: abrir la ventana, iniciar con Windows o salir. Cerrar la ventana deja el programa en la bandeja.

```
control-xiaomi estado
control-xiaomi brillo 60
control-xiaomi contraste 75
control-xiaomi local off|bajo|medio|alto
control-xiaomi hdr on|off
control-xiaomi entrada dp1|dp2|hdmi1|hdmi2
control-xiaomi monitor 2 brillo 60     (con varios; 1 = el de más a la izquierda)
control-xiaomi --bandeja               (solo el icono)
```

**Ten en cuenta**

- El cambio de local dimming es temporal: se pierde al desenchufar el monitor, y su menú puede mostrar otro nivel.
- Si algo se ve raro, elige Off o desenchufa el monitor unos segundos.

## Seguridad

- Solo puede enviar una **lista cerrada de comandos** ([`src/ddc.rs`](src/ddc.rs)). Los de fábrica, EEPROM y actualización de firmware no están en ella.
- Comprueba cada cambio leyéndolo de vuelta y, si uno falla a medias, intenta restaurar el estado anterior.
- No se conecta a internet.

Está probado en una sola unidad. El uso con varios monitores solo se probó simulando el segundo. Se ofrece sin garantía: úsalo bajo tu responsabilidad.

## Análisis del firmware

Este programa nació de curiosear el firmware del monitor. Lo que encontramos está en [`docs/firmware`](docs/firmware/README.md): cómo funciona el local dimming por dentro, las tablas de overdrive, los modos de imagen, el mapa de la EEPROM y la lista de comandos.

## Compilar

1. Instala [Rust](https://rustup.rs) con el destino `x86_64-pc-windows-gnu`.
2. Descomprime [w64devkit](https://github.com/skeeto/w64devkit/releases) en `C:\Tools\w64devkit`. No lo añadas al PATH.
3. Ejecuta:

```
cargo test
cargo build --release
```

`publicar.sh` (Git Bash) genera además el instalador con [Inno Setup 6](https://jrsoftware.org/isinfo.php); necesita Python.

| Archivo | Contenido |
|---|---|
| `src/ddc.rs` | Tramas y lista de comandos permitidos |
| `src/engine.rs` | Cambios verificados, vuelta atrás y pruebas con un monitor simulado |
| `src/win.rs` | NVAPI, pantallas y HDR |
| `src/flyout.rs`, `src/shell.rs`, `src/hotkeys.rs` | Panel, integración con Windows y atajos |
| `ui/app.slint` | Interfaz |

## Licencia

Creado por [Koge](https://github.com/koge97). [GPL 3.0 o posterior](LICENSE).

Incluye código de terceros con sus propias licencias, en [`licencias`](licencias). Parte de la comunicación con el monitor está portada de [xiaomi-gpro27i-local-dimming](https://github.com/abdull935/xiaomi-gpro27i-local-dimming) (MIT).

Proyecto no oficial, sin relación con Xiaomi. Las marcas pertenecen a sus dueños.
