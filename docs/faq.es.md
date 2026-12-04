# RealmKeeper: preguntas frecuentes y solución de problemas

[English version](faq.md) · [Version française](faq.fr.md) · [Deutsche Version](faq.de.md)

Cada mensaje de error del launcher tiene un enlace **Ayuda** a la sección
correspondiente de abajo. Si nada de esto te ayuda, usa **Informar de un
problema** en la parte inferior del launcher. Haz clic antes en **Copiar el
diagnóstico** y pégalo en el informe: tus carpetas personales aparecen
ocultas.

- [Antes de empezar](#start)
- [La carpeta del juego](#client)
- [Ubicación de la instalación y espacio en disco](#location)
- [Antivirus y archivos del servidor que faltan](#antivirus)
- [Puertos y otros servidores](#ports)
- [Descargas e Internet](#network)
- [Un cambio interrumpido o fallido](#operations)
- [Servidores que no arrancan](#servers)
- [Copias de seguridad y restauraciones](#backups)
- [Varios reinos, cambiar de ordenador](#realms)
- [Jugar en otro ordenador](#handoff)
- [Jugar en una red local](#lan)
- [Steam Deck y modo Juego](#steam-deck)
- [Panel de maestro de juego y cuentas](#gm)
- [Avanzado: la base de datos del reino](#database)
- [Otra cosa](#other)

<a id="start"></a>
## Antes de empezar

- **¿Qué necesito?** Windows 10 u 11 (64 bits), unos 10 GB libres por
  reino y tu propio cliente de World of Warcraft para la versión que
  quieras jugar (3.3.5a, build 12340, para Wrath of the Lich King). El
  launcher nunca descarga ni comparte el cliente del juego.
- **¿Necesito permisos de administrador?** No. Todo se instala en tu
  carpeta de usuario o en la carpeta que elijas. Solo la regla opcional del
  cortafuegos para jugar en red local pide elevación.
- **¿Se modifica el juego?** El launcher escribe la dirección del reino y
  solo añade los archivos de las opciones de módulo que actives (por
  ejemplo, un parche del cliente o el accesorio MultiBot). Esos archivos se
  quitan cuando desactivas la opción. Tus propios archivos se apartan y se
  vuelven a poner.

<a id="client"></a>
## La carpeta del juego

- **«No se ha encontrado ningún juego en esta carpeta»**: elige la carpeta
  que contiene `Wow.exe`, no su carpeta `Data` ni un acceso directo. El
  launcher también busca el juego por sí mismo en este ordenador y propone
  lo que encuentra (**Usar este cliente**).
- **«Este juego es la build …»**: cada reino necesita una versión exacta
  del cliente (la 3.3.5a es la build 12340). Las demás builds no pueden
  conectarse.
- **«El launcher no puede escribir en esta carpeta del juego»**: los juegos
  instalados en `C:\Program Files` están protegidos por Windows. Mueve la
  carpeta del juego a otro sitio (por ejemplo `C:\Juegos`) y vuelve a
  elegirla.
- **«Se sustituiría un archivo de tu carpeta del juego»**: los detalles dan
  su nombre. Sácalo de la carpeta del juego (guárdalo si es tuyo) y vuelve
  a intentarlo.
- **«Un archivo del juego está en uso»**: cierra el juego y vuelve a
  intentarlo.

<a id="location"></a>
## Ubicación de la instalación y espacio en disco

- **¿Qué carpeta elijo?** Una carpeta vacía en una unidad interna con
  formato NTFS (el formato habitual de Windows), por ejemplo
  `D:\RealmKeeper`.
- **«… está sincronizada por OneDrive / Dropbox / Google Drive»**: una base
  de datos dentro de una carpeta sincronizada acaba dañada, porque los
  archivos se suben mientras el servidor los escribe. Windows suele poner
  «Documentos» y «Escritorio» en OneDrive: elige una carpeta fuera de
  ellos.
- **«… no puede contener los archivos del servidor»**: las memorias USB en
  FAT32/exFAT y la mayoría de las unidades de red no admiten los enlaces de
  carpeta que necesitan los servidores. Elige una unidad interna NTFS.
- **«No hay espacio suficiente en el disco»**: el mensaje indica el espacio
  necesario y el libre. Libera espacio o elige otra ubicación antes de la
  primera instalación. El launcher lo comprueba antes de descargar nada.
- **He renombrado o movido la carpeta.** En el siguiente inicio, el
  launcher te pide que la localices. Un reino que se ha movido muestra
  **Actualizar las rutas** en su pestaña Inicio.

<a id="antivirus"></a>
## Antivirus y archivos del servidor que faltan

El launcher y los programas del servidor no son aplicaciones conocidas ni
llevan firma de editor, así que a veces un antivirus los pone en
cuarentena (`RealmKeeper.exe`, `worldserver.exe`, `authserver.exe`,
`legacy.dll`, …), a menudo justo después de una actualización o de un
reino nuevo, cuando los archivos son nuevos para él.

1. Abre tu antivirus y restaura los archivos que quitó (Seguridad de
   Windows › Protección antivirus y contra amenazas › Historial de
   protección; Avast o AVG: Menú › Protección › Baúl de virus). También
   puedes saltarte este paso.
2. Añade una **exclusión** para **las dos** carpetas de RealmKeeper:
   - el launcher: `%LOCALAPPDATA%\RealmKeeper`;
   - sus reinos y descargas: `%LOCALAPPDATA%\RealmKeeperData`, o la
     carpeta que elegiste antes de tu primera instalación.

   Seguridad de Windows › Protección antivirus y contra amenazas ›
   Administrar la configuración › Exclusiones; Avast o AVG: Menú ›
   Configuración › General › Excepciones.
3. En el launcher, haz clic en **Reparar** (Inicio › Mantenimiento).
   Descarga y comprueba de nuevo los archivos del servidor. Tus personajes
   y cuentas se conservan.

**Jugar con mando:** con Opciones › Juego › Jugar con mando, el launcher
también descarga WoWpadX (`WoWpadX.exe`, el programa que convierte el
mando en teclas) en la carpeta `assets` de la carpeta de datos. Envía
pulsaciones de teclas al juego, algo que a algunos antivirus no les gusta
de un programa desconocido. La exclusión de la carpeta de datos de arriba
lo cubre; si lo han quitado, restáuralo y desactiva y vuelve a activar
jugar con mando.

**Avast y AVG:** su CyberCapture envía a su laboratorio cada programa que
aún no conoce antes de dejarlo funcionar, y cada actualización del
launcher es un programa nuevo para él. Cuando retenga RealmKeeper, espera
su veredicto o notifícalo en el
[formulario de falsos positivos de Avast](https://www.avast.com/report-false-positive): una vez
aprobada una versión, ya no se detiene en otros ordenadores.

El launcher solo descarga archivos cuya firma o suma de comprobación ha
verificado, y nunca ejecuta scripts en segundo plano: la única petición de
administrador es la regla de cortafuegos LAN, opcional, y nombra a
RealmKeeper.

<a id="ports"></a>
## Puertos y otros servidores

Un reino escucha en los puertos 3724 (inicio de sesión), 8085 (mundo) y
7878 (SOAP), más un puerto privado de base de datos a partir del 3307.

- **«El puerto … lo usa …»**: otro programa ocupa el puerto. Suele ser
  otro servidor de WoW, o un segundo reino de este launcher que sigue en
  marcha. Ciérralo y vuelve a intentarlo. Solo funciona un reino a la vez.
- **«No se ha encontrado ningún puerto de red libre»**: cierra otros
  servidores de bases de datos y vuelve a intentarlo.

<a id="network"></a>
## Descargas e Internet

- **«Ha fallado una descarga»**: comprueba tu conexión y vuelve a lanzar la
  misma acción. Las descargas continúan donde se pararon y se verifican al
  terminar.
- **«No se pudo verificar la lista de versiones del servidor»**: la lista
  firmada de versiones del servidor no se pudo obtener o su firma no es
  válida. Vuelve a intentarlo más tarde. Si un proxy o un cortafuegos
  filtra GitHub, permite `github.com` y `objects.githubusercontent.com`.
- **¿El juego necesita Internet?** No. Una vez instalado, un reino funciona
  sin conexión. Instalar, actualizar e importar necesitan Internet.

<a id="operations"></a>
## Un cambio interrumpido o fallido

Las instalaciones, actualizaciones, cambios de módulos, restauraciones e
importaciones se hacen paso a paso. Cada paso queda registrado, así que no
se pierde nada cuando uno se detiene.

- **«Cancelado» / «Ha fallado un paso» / un launcher cerrado / un corte de
  luz**: vuelve a lanzar la misma acción o haz clic en **Reanudar** en la
  pestaña Inicio. Continúa con el mismo plan.
- **«El cambio falló y se deshizo»**: todo está como antes. Vuelve a
  intentarlo. Si falla otra vez, informa del problema con los detalles
  técnicos.
- **«… no se pudo deshacer por completo»**: no lo vuelvas a intentar.
  Informa del problema con los detalles técnicos y el diagnóstico. Las
  copias hechas antes del cambio están en la pestaña Copias.
- **¿Puede suspenderse el ordenador durante una instalación?** El launcher
  lo mantiene despierto mientras trabaja.

<a id="servers"></a>
## Servidores que no arrancan

- **«…: el inicio ha fallado. Su consola muestra el motivo.»**: abre
  **Terminales** en la parte inferior del launcher y lee las últimas líneas
  de ese servidor.
  - Un error de base de datos significa que otro programa usa su puerto o
    que el disco está lleno.
  - Archivos que faltan: consulta [antivirus](#antivirus).
- **El servidor del mundo tarda mucho.** Con 500 bots tarda de 1 a 4
  minutos. La barra bajo «Servidores» muestra cuánto ha avanzado.
- **«La carpeta de este reino se ha renombrado o movido»**: haz clic en
  **Actualizar las rutas** en la pestaña Inicio.
- **Apagar Windows con los servidores en marcha**: el launcher los detiene
  antes limpiamente, para que el mundo se guarde. Windows muestra el motivo
  de la espera durante un minuto como mucho.

<a id="backups"></a>
## Copias de seguridad y restauraciones

- **¿Qué se guarda?** Cuentas, personajes y bots: los datos de los
  jugadores. El mundo del juego se reconstruye a partir de la versión del
  servidor.
- **¿Cuándo?** Se hace una copia diaria cuando los servidores se detienen
  (si está activada), y una completa antes de cada actualización,
  reparación y restauración. También puedes hacer clic en **Hacer una
  copia ahora**, incluso con los servidores en marcha: primero se guardan
  los jugadores y luego se copian sus datos sin detener el reino.
- **Restaurar** devuelve los datos de los jugadores tal como los contiene
  la copia (los servidores deben estar detenidos). Antes se hace una copia
  del estado actual, así que una restauración se puede deshacer.
- **«Este archivo no contiene datos de jugadores de este reino»**: el
  archivo viene de otro emulador, o no es una copia de seguridad.

<a id="realms"></a>
## Varios reinos, cambiar de ordenador

- **Duplicar** (Inicio, encima del reino) copia un reino detenido con sus
  módulos, ajustes, cuentas y personajes. Úsalo para probar otros módulos
  sin riesgo. La copia ocupa en el disco lo que su base de datos (1-2 GB).
  Solo funciona un reino a la vez.
- **Exportar** guarda un reino detenido en un único archivo `.rkrealm`:
  módulos, ajustes, cuentas y personajes, sin el mundo del juego, que se
  reconstruye.
- **Importar un reino** en el otro ordenador instala un reino nuevo a
  partir de ese archivo y luego devuelve sus cuentas y personajes. Necesita
  Internet, como una primera instalación.
- **«Este reino usa …, que este launcher no ofrece»**: actualiza antes el
  launcher en este ordenador.
- **«Este archivo no es un reino exportado por RealmKeeper»**: el archivo
  está dañado o es de otro tipo. Vuelve a exportarlo.
- Una exportación contiene los nombres de cuenta y sus comprobaciones de
  contraseña (no las contraseñas en sí). Compártela solo como una partida
  guardada.

<a id="handoff"></a>
## Jugar en otro ordenador

- **Otro PC** (Inicio, encima del reino) comparte un reino con tus otros
  ordenadores mediante una carpeta que tu programa de sincronización ya
  copia entre ellos: Google Drive para ordenadores (`G:\Mi unidad`),
  OneDrive, Dropbox… Elige la misma carpeta en cada ordenador. Solo viajan
  los datos de los jugadores (unas decenas de MB); el servidor y sus bases
  de datos se quedan en cada ordenador.
- **Compartir con mis otros ordenadores** envía el reino al momento. En el
  otro ordenador, abre **Otro PC** y haz clic en **Instalar aquí** a su
  lado.
- Después de cada parada limpia de los servidores, la partida se envía. En
  el otro ordenador, Jugar pasa a ser **Recuperar la partida**: se
  devuelven los datos de los jugadores (antes se hace una copia de los
  actuales), lo que tarda unos minutos.
- **«Aún no ha llegado del todo»**: tu programa de sincronización no ha
  terminado de copiar el archivo. Deja encendido el ordenador en el que se
  jugó hasta que se envíe, o espera.
- **Dos partidas distintas**: los dos ordenadores han jugado desde la
  última vez que intercambiaron el reino. RealmKeeper nunca las fusiona:
  elige con cuál sigues. La otra queda en las copias del reino o en la
  carpeta.
- Usa una carpeta personal, nunca una de tu empresa («OneDrive - Empresa»):
  los archivos contienen tus nombres de cuenta y comprobaciones de
  contraseña (no las contraseñas en sí) y tus personajes.

<a id="lan"></a>
## Jugar en una red local

- El anfitrión instala el reino eligiendo **Red local**. Los amigos hacen
  clic en **Unirse a una partida en la red local** e introducen la
  dirección del anfitrión (aparece en su pestaña Inicio, por ejemplo
  `192.168.1.20`).
- Si los amigos no pueden conectarse, el cortafuegos de Windows del
  anfitrión probablemente bloquea los puertos 3724 y 8085. En la pestaña
  Inicio del anfitrión, **Permitir en el cortafuegos** añade una regla solo
  para los servidores de este reino (Windows pide permisos de
  administrador una vez); **Quitar la regla** la elimina.
- La regla se aplica a las redes **privadas**. Si el launcher dice que
  Windows trata tu red como pública, abre Configuración de Windows › Red e
  Internet › tu conexión y elige **Red privada**.
- Las opciones de módulo que añaden archivos al cliente (parches,
  accesorios) también deben instalarse en las carpetas del juego de los
  amigos.

<a id="steam-deck"></a>
## Steam Deck y modo Juego

- En Linux, **Opciones** (engranaje, arriba a la derecha) > **Steam** >
  **Añadir a Steam** pone el propio RealmKeeper en tu biblioteca de Steam.
  Cierra Steam antes: sobrescribiría el cambio. Vuelve a abrir Steam para
  verlo.
- Ábrelo desde el modo Juego y muévete con el mando: cruceta o stick
  izquierdo para moverte, **A** para aceptar, **B** para volver o cerrar una
  ventana, **LB**/**RB** para las pestañas, **LT**/**RT** para la versión del
  juego. Mientras usas el mando, la línea inferior del launcher muestra
  estos botones.
- En un campo de texto (nombre de cuenta, contraseña), **A** abre el teclado
  de Steam. Si no, pulsa **Steam** + **X**.
- **Inicio** > **Añadir a Steam** añade en cambio un solo reino: lanzado
  desde la biblioteca, inicia los servidores y el juego de una vez, y todo
  se detiene cuando sales del juego.
- Para salir, cierra el launcher con su botón **×** y deja que termine:
  los servidores guardan a los jugadores y se detienen primero de forma
  limpia, lo que puede tardar un minuto con muchos bots. **Salir del
  juego** en Steam pide lo mismo, pero cerrar tú el launcher es más seguro.

<a id="gm"></a>
## Panel de maestro de juego y cuentas

- Crea tu cuenta en la pestaña **Cuenta**. Un nivel de maestro de juego por
  encima de 0 da acceso a los comandos de MJ en el juego. El nuevo nivel se
  aplica en tu siguiente inicio de sesión.
- La pestaña **Cuenta**, parte **Maestro de juego**, envía comandos
  preparados (teletransportar, nivel, resucitar, enviar un objeto u oro,
  anuncio) mientras los servidores funcionan. Los valores se comprueban
  antes.

<a id="database"></a>
## Avanzado: la base de datos del reino

- Cada reino tiene su propio servidor MySQL, que funciona con los
  servidores del reino. Para abrir las bases de datos sin el juego, usa el
  botón **Iniciar** (▶) en la línea de la base de datos de **Servidores**
  (pestaña Inicio): solo arranca MySQL. Detenlo de la misma forma; los
  cambios del reino esperan a que esté detenido.
- El botón **Conexión** (enchufe) de la misma línea da el host, el puerto,
  el usuario y la contraseña para una herramienta como HeidiSQL o MySQL
  Workbench. MySQL solo escucha en este ordenador.
- No cambies nada mientras los servidores del juego funcionan: inicia solo
  la base de datos. Haz clic antes en **Hacer una copia ahora** y cambia
  solo lo que entiendas. Antes de cada inicio, el launcher reescribe él
  mismo algunas cosas: la lista de reinos, los PNJ de los módulos y los
  ajustes de módulos guardados en tablas.

<a id="other"></a>
## Otra cosa

Usa **Informar de un problema** en la parte inferior del launcher. Haz clic
antes en **Copiar el diagnóstico** y pégalo en el informe: da las
versiones, los reinos y las últimas líneas de los registros, con tus
carpetas personales ocultas.
