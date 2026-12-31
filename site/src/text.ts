export type Lang = 'en' | 'es';
const en = {
  title: 'Xiaomi G Pro 27i Controller: local dimming from your PC or Mac',
  desc: 'Free app for the Xiaomi G Pro 27i: local dimming, brightness, contrast, HDR and input from Windows, macOS and GNOME.',
  skip: 'Skip to content',
  nav: { app: 'The app', firmware: 'Firmware', download: 'Download', other: 'Español', menu: 'Menu', otherLabel: 'Ver esta página en español' },
  hero: {
    h1: ['Local dimming,', 'without reaching', 'behind the monitor.'],
    p: 'A small free app for the Xiaomi G Pro 27i. It puts local dimming, brightness, contrast, HDR and input next to your clock.',
    get: { win: 'Download for Windows', mac: 'Download for Mac', linux: 'Download for GNOME', any: 'Download' },
    all: 'All downloads', ring: 'Drawing of the back of the monitor, with its ring of light on', pick: 'Choose a system',
  },
  app: {
    h2: 'It looks like it came with your system',
    p: 'Three separate interfaces over the same engine, each one made with the materials and controls of its system.',
    win: {
      name: 'Windows', tag: 'Windows 11', h3: 'In the tray, next to the volume',
      p: 'Click the icon and the panel slides out from behind the taskbar. Mica, acrylic, your accent colour and your light or dark theme come from Windows.',
      li: ['Two panel layouts: every control, or one brightness slider per monitor', 'Keyboard shortcuts that work over any program', 'Or let one click on the icon switch local dimming'],
      alt: ['The app window on Windows', 'The quick panel on Windows'],
    },
    mac: {
      name: 'macOS', tag: 'Apple Silicon, macOS 26 or later', h3: 'In the menu bar, in Liquid Glass',
      p: 'A SwiftUI app with a panel laid out like the Wi‑Fi menu and a window that follows System Settings.',
      li: ['Thumbnails that show what each dimming level does', 'With several monitors, one panel drives them all, or each on its own', 'Starts with your session if you want it to'],
      alt: ['The settings window on the Mac', 'The panel that opens from the menu bar'],
    },
    gnome: {
      name: 'Linux', tag: 'GNOME, experimental', h3: 'Inside Quick Settings',
      p: 'A GTK 4 and libadwaita window, plus an extension that adds brightness, contrast and dimming to the menu you already open for the volume.',
      li: ['Ubuntu 26.04 package; the extension covers GNOME 48 to 50', 'A command line version for any other distribution', 'So far tried only with a simulated monitor'],
      alt: ['The GNOME app window', 'The dimming levels in Quick Settings'],
    },
  },
  dim: {
    h2: 'What each level does',
    p: 'Behind the picture there are 1152 zones of light. With local dimming, the ones behind the dark parts go down, so black stays black next to something bright.',
    s: [['Off', 'Every light stays on. Black looks grey.'], ['Low', 'A gentle change, with a wide halo.'], ['Medium', 'Darker blacks and a smaller halo.'], ['High', 'The deepest black, best for HDR.']], cap: 'Illustration of the effect, not a measurement.',
  },
  keep: {
    h2: 'The monitor forgets. The app remembers.',
    p: 'A level set from the computer is lost when the monitor sleeps, turns off or changes to HDR. Turn on “Keep my level” and the app puts it back, with one level for SDR and another for HDR.',
    s: [['You choose High', 'Black stays black around the light.'], ['The monitor wakes up', 'Dimming is off again and the blacks turn grey.'], ['The app restores it', 'High is back, and you did nothing.']],
  },
  more: {
    h2: 'Everything else within reach',
    li: [
      ['Brightness and contrast', 'Sliders instead of a joystick and nested menus.'],
      ['HDR', 'Turns it on or off for this monitor only, on Windows and Mac.'],
      ['Input', 'Jump between DisplayPort 1 and 2 and HDMI 1 and 2.'],
      ['Several monitors', 'Move two or more G Pro 27i together, or pick one.'],
      ['English and Spanish', 'Follows your system, or choose the language yourself.'],
      ['Private', 'It never connects on its own. It asks GitHub for updates only when you press the button.'],
    ],
  },
  cli: {
    h2: 'It also takes orders',
    p: 'Every control has a command, in English or Spanish. Add --json and exit codes to use it in your scripts.',
    code: [['control-xiaomi status', 'brightness 100 | contrast 80 | local dimming off | input dp2 | SDR'], ['control-xiaomi local high', ''], ['control-xiaomi brightness 60', ''], ['control-xiaomi input hdmi1', '']],
    label: 'Example commands',
  },
  fw: {
    h2: 'It started by reading the firmware',
    p: 'Before writing the app we read the monitor’s flash memory and worked out how it runs inside. The findings are public, with every screen of its menu redrawn from the code.',
    li: [
      ['Three speeds, one table', 'Fast, Faster and Fastest share the same overdrive table. Only the strength changes.'],
      ['Standard is not sRGB', 'The default picture mode ships in DCI‑P3, so colours on the desktop look more saturated.'],
    ],
    link: 'Read the analysis', screens: 'See the 81 screens', cap: 'Screens rebuilt from the firmware.',
    car: { role: 'carousel', prev: 'Previous screen', next: 'Next screen', pause: 'Pause', play: 'Play' },
    alt: ['Picture mode', 'Local dimming', 'Game mode', 'Response time', 'Color space', 'Back light effects', 'Input', 'Menu rotation'],
  },
  compat: {
    label: 'What has been tested',
    head: ['', 'Tested', 'Experimental'],
    rows: [['Monitor', 'Xiaomi G Pro 27i', 'Redmi G Pro 27'], ['System', 'Windows 11, macOS 27', 'Windows 10, macOS 26, Linux'], ['Graphics', 'NVIDIA, Apple M5', 'AMD, Intel, other Apple Silicon'], ['Several monitors', 'Windows and macOS, reported by users', 'Linux']],
  },
  dl: {
    h2: 'Download', ver: 'Version', free: 'Free and open source, GPL 3.0',
    items: { setup: ['Windows', 'Installer, no administrator rights needed'], portable: ['Windows, portable', 'Unzip and run'], mac: ['macOS', 'Apple Silicon, macOS 26 or later'], deb: ['Linux', 'GNOME app, package for Ubuntu 26.04 or later, experimental'], cli: ['Linux, command line', 'Any x86‑64 distribution, experimental'] },
    rec: 'For your system',
    warn: 'The first time you open it',
    w: [['Windows', 'The program is not signed, so SmartScreen may stop it. Choose “More info”, then “Run anyway”.'], ['macOS', 'Open it once. Then go to System Settings, Privacy & Security, and choose “Open Anyway”.']],
    sums: 'Check your download with SHA‑256', notes: 'Release notes',
  },
  foot: { by: 'Made by', code: 'Source code', issue: 'Report a problem', legal: 'Unofficial project, not affiliated with Xiaomi. There is no warranty: use it at your own risk. Trademarks and wallpapers belong to Microsoft, Apple, Canonical and Xiaomi.' },
};
const es: typeof en = {
  title: 'Xiaomi G Pro 27i Controller: local dimming desde tu PC o Mac',
  desc: 'App gratuita para el Xiaomi G Pro 27i: local dimming, brillo, contraste, HDR y entrada desde Windows, macOS y GNOME.',
  skip: 'Saltar al contenido',
  nav: { app: 'La app', firmware: 'Firmware', download: 'Descargar', other: 'English', menu: 'Menú', otherLabel: 'View this page in English' },
  hero: {
    h1: ['Local dimming,', 'sin buscar el botón', 'detrás del monitor.'],
    p: 'Una app pequeña y gratuita para el Xiaomi G Pro 27i. Pone el local dimming, el brillo, el contraste, el HDR y la entrada junto a tu reloj.',
    get: { win: 'Descargar para Windows', mac: 'Descargar para Mac', linux: 'Descargar para GNOME', any: 'Descargar' },
    all: 'Todas las descargas', ring: 'Dibujo de la parte trasera del monitor, con su anillo de luz encendido', pick: 'Elige un sistema',
  },
  app: {
    h2: 'Parece que venía con tu sistema',
    p: 'Tres interfaces distintas sobre el mismo motor, cada una hecha con los materiales y controles de su sistema.',
    win: {
      name: 'Windows', tag: 'Windows 11', h3: 'En la bandeja, junto al volumen',
      p: 'Haz clic en el icono y el panel sale desde detrás de la barra de tareas. Mica, acrílico, tu color de acento y tu tema claro u oscuro vienen de Windows.',
      li: ['Dos diseños de panel: todos los controles, o un brillo por monitor', 'Atajos de teclado que funcionan sobre cualquier programa', 'O deja que un clic en el icono cambie el local dimming'],
      alt: ['La ventana de la app en Windows', 'El panel rápido en Windows'],
    },
    mac: {
      name: 'macOS', tag: 'Apple Silicon, macOS 26 o posterior', h3: 'En la barra de menús, con Liquid Glass',
      p: 'Una app en SwiftUI, con un panel ordenado como el menú de Wi‑Fi y una ventana que sigue a Ajustes del Sistema.',
      li: ['Miniaturas que muestran qué hace cada nivel', 'Con varios monitores, un panel para todos o para cada uno', 'Se abre al iniciar sesión, si quieres'],
      alt: ['La ventana de ajustes en el Mac', 'El panel que se abre desde la barra de menús'],
    },
    gnome: {
      name: 'Linux', tag: 'GNOME, experimental', h3: 'Dentro de los ajustes rápidos',
      p: 'Una ventana en GTK 4 y libadwaita, más una extensión que agrega brillo, contraste y local dimming al menú que ya abres para el volumen.',
      li: ['Paquete para Ubuntu 26.04; la extensión cubre GNOME 48 a 50', 'Una versión de consola para las demás distribuciones', 'Por ahora, probada solo con un monitor simulado'],
      alt: ['La ventana de la app en GNOME', 'Los niveles de local dimming en los ajustes rápidos'],
    },
  },
  dim: {
    h2: 'Qué hace cada nivel',
    p: 'Detrás de la imagen hay 1152 zonas de luz. Con el local dimming, las que están detrás de las partes oscuras se atenúan, y el negro sigue negro junto a algo brillante.',
    s: [['Off', 'Todas las luces quedan encendidas. El negro se ve gris.'], ['Bajo', 'Un cambio suave, con un halo amplio.'], ['Medio', 'Negros más oscuros y un halo menor.'], ['Alto', 'El negro más profundo, ideal para HDR.']], cap: 'Ilustración del efecto, no una medición.',
  },
  keep: {
    h2: 'El monitor olvida. La app se acuerda.',
    p: 'El nivel que pones desde el computador se pierde cuando el monitor entra en reposo, se apaga o cambia a HDR. Activa «Mantener mi nivel» y la app lo repone, con un nivel para SDR y otro para HDR.',
    s: [['Eliges Alto', 'El negro sigue negro alrededor de la luz.'], ['El monitor despierta', 'El local dimming volvió a Off y los negros se ven grises.'], ['La app lo repone', 'Alto otra vez, sin que hagas nada.']],
  },
  more: {
    h2: 'Todo lo demás, a mano',
    li: [
      ['Brillo y contraste', 'Deslizadores, en vez de un joystick y varios submenús.'],
      ['HDR', 'Lo activa o desactiva solo en este monitor, en Windows y Mac.'],
      ['Entrada', 'Salta entre DisplayPort 1 y 2, y HDMI 1 y 2.'],
      ['Varios monitores', 'Mueve dos o más G Pro 27i juntos, o elige uno.'],
      ['Español e inglés', 'Sigue a tu sistema, o eliges tú el idioma.'],
      ['Privada', 'Nunca se conecta por su cuenta. Consulta a GitHub si hay actualizaciones solo cuando pulsas el botón.'],
    ],
  },
  cli: {
    h2: 'También recibe órdenes',
    p: 'Cada control tiene su comando, en español o en inglés. Con --json y los códigos de salida puedes usarlo en tus scripts.',
    code: [['control-xiaomi estado', 'brillo 100 | contraste 80 | local dimming off | entrada dp2 | SDR'], ['control-xiaomi local alto', ''], ['control-xiaomi brillo 60', ''], ['control-xiaomi entrada hdmi1', '']],
    label: 'Comandos de ejemplo',
  },
  fw: {
    h2: 'Todo empezó leyendo el firmware',
    p: 'Antes de escribir la app leímos la memoria del monitor y desciframos cómo funciona por dentro. Los hallazgos son públicos, con cada pantalla de su menú redibujada desde el código. El análisis está en inglés.',
    li: [
      ['Tres velocidades, una tabla', 'Fast, Faster y Fastest usan la misma tabla de overdrive. Solo cambia la intensidad.'],
      ['Estándar no es sRGB', 'El modo de imagen inicial viene en DCI‑P3, así que el escritorio se ve más saturado.'],
    ],
    link: 'Leer el análisis', screens: 'Ver las 81 pantallas', cap: 'Pantallas reconstruidas desde el firmware.',
    car: { role: 'carrusel', prev: 'Pantalla anterior', next: 'Pantalla siguiente', pause: 'Pausar', play: 'Reanudar' },
    alt: ['Modo de imagen', 'Local dimming', 'Modo juego', 'Tiempo de respuesta', 'Espacio de color', 'Efectos de la luz trasera', 'Entrada', 'Rotación del menú'],
  },
  compat: {
    label: 'Qué está probado',
    head: ['', 'Probado', 'Experimental'],
    rows: [['Monitor', 'Xiaomi G Pro 27i', 'Redmi G Pro 27'], ['Sistema', 'Windows 11, macOS 27', 'Windows 10, macOS 26, Linux'], ['Gráfica', 'NVIDIA, Apple M5', 'AMD, Intel, otros Apple Silicon'], ['Varios monitores', 'Windows y macOS, según usuarios', 'Linux']],
  },
  dl: {
    h2: 'Descargar', ver: 'Versión', free: 'Gratuita y de código abierto, GPL 3.0',
    items: { setup: ['Windows', 'Instalador, sin permisos de administrador'], portable: ['Windows, portátil', 'Descomprime y ejecuta'], mac: ['macOS', 'Apple Silicon, macOS 26 o posterior'], deb: ['Linux', 'App para GNOME, paquete para Ubuntu 26.04 o posterior, experimental'], cli: ['Linux, consola', 'Cualquier distribución x86‑64, experimental'] },
    rec: 'Para tu sistema',
    warn: 'La primera vez que la abras',
    w: [['Windows', 'El programa no está firmado, así que SmartScreen puede detenerlo. Elige «Más información» y luego «Ejecutar de todas formas».'], ['macOS', 'Ábrela una vez. Después ve a Ajustes del Sistema, Privacidad y seguridad, y elige «Abrir igualmente».']],
    sums: 'Verifica tu descarga con SHA‑256', notes: 'Notas de la versión',
  },
  foot: { by: 'Hecho por', code: 'Código fuente', issue: 'Informar un problema', legal: 'Proyecto no oficial, sin relación con Xiaomi. No tiene garantía: úsalo bajo tu responsabilidad. Las marcas y los fondos de pantalla pertenecen a Microsoft, Apple, Canonical y Xiaomi.' },
};
export const text = { en, es };
