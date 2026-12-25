# Plan: Ludux, recordatorios con tableros para Debian 13

Borrador 2 · 23 de diciembre de 2026

## ¿Se puede?

**Sí, incluida la sincronización con el iPhone.** La condición es que se haría por una vía no oficial, que Apple puede romper cuando quiera.

| Lo que pides | ¿Se puede? | Nota |
| --- | --- | --- |
| Listas como en Recordatorios | Sí | Sin riesgo |
| Ver una lista como tablero | Sí | Las columnas son las secciones de la lista |
| Widget | Sí | Reutiliza lo que ya montamos en GNOME |
| Sincronizar con iPhone | Sí, con riesgo | Vía no oficial; la biblioteca se elige en el módulo 0 |
| Calendario de Google | Sí | API oficial |

Sobre el parecido: tendrá la misma organización y forma de trabajar que Recordatorios de iOS, con iconos y diseño propios. No copiaremos los recursos gráficos de Apple.

## Sincronización con iCloud

La vía estándar (CalDAV) ya no sirve: desde iOS 13 los recordatorios viven en CloudKit, el almacén privado de Apple. En Rust hay dos proyectos no oficiales que hablan con él: [icloud-rs](https://github.com/molnari811023/icloud-rs) (licencia GPL-3.0) e [icloud-cli](https://github.com/olegpustovit/icloud-cli). No los hemos probado. Como referencia de secciones desde Linux está [reminders-bridge](https://github.com/Ferhatk23/reminders-bridge).

**Requisito:** una lista creada en Ludux debe aparecer en el iPhone. Todavía no está demostrado que iCloud lo permita: [reminders-bridge](https://github.com/Ferhatk23/reminders-bridge) lo da por imposible y [Cloud Reminder Sync](https://github.com/Psavvas/Cloud-Reminder-Sync) dice que esas listas no llegan a los equipos Apple. Se prueba en el módulo 0b.

Riesgos:

- Si Apple cambia algo, la sincronización se detiene hasta que la biblioteca se actualice. Por eso la app guarda todo en local y funciona sin iCloud.
- La sesión caduca y habrá que volver a confirmar el acceso.
- Hace falta activar en el iPhone el acceso a datos de iCloud desde la web.
- Con la Protección Avanzada de Datos, el iPhone puede pedir aprobación [cada pocas horas](https://github.com/home-assistant/core/issues/185844).
- Borrar en iCloud es definitivo. Las pruebas se harán en una lista creada solo para eso.

Tu contraseña la escribes tú en tu equipo y no se guarda en texto plano. Cookies y tokens van en el llavero del sistema; sin llavero, la app lo avisa y no guarda la sesión. Los registros nunca incluyen credenciales. Habrá un botón para cerrar sesión y borrar esos datos.

## Funciones

- **Listas inteligentes:** Hoy, Programados, Todos, Marcados y Completados.
- **Listas propias:** nombre, color e icono.
- **Recordatorio:** título, notas, fecha y hora, repetición, prioridad, marca, etiquetas y subtareas.
- **Vistas:** cada lista se puede ver como lista o como tablero, y la app recuerda la elección.
- **Tablero:** arrastrar tarjetas entre secciones, como en Trello.
- **Avisos:** notificaciones del sistema.
- **Widget:** pendientes de hoy, con opción de completarlos. Funciona en GNOME y en Hyprland.

## Cómo se construye

| Pieza | Elección |
| --- | --- |
| Lenguaje | Rust 1.100 (ya instalado) |
| Interfaz | GTK 4 y libadwaita (gtk4-rs, libadwaita-rs) |
| Datos | SQLite en tu equipo |
| iCloud | Biblioteca Rust, según el módulo 0 |
| Widget | Dentro del Quickshell que ya corre |
| Segundo plano | Servicio de usuario de systemd |
| Instalación | Paquete .deb |

Son dos programas. `luduxd` es un servicio pequeño que sincroniza y avisa. `ludux` es la ventana, y al cerrarla se cierra del todo. Ambos comparten la base SQLite.

**Límites de recursos.** Son provisionales: tras la primera medición en tu equipo se fijan y pasan a ser criterio de aceptación.

| Medida | Límite provisional |
| --- | --- |
| Memoria del servicio en reposo | 20 MB |
| Memoria del servicio al sincronizar | 60 MB |
| Memoria de la ventana | 100 MB |
| CPU en reposo, promedio de 10 minutos | 0,5 % de un núcleo |
| Espera máxima entre reintentos sin red | 30 minutos |

## Google

Con Google Calendar se muestran tus actividades dentro de Hoy y Programados. Las tareas de Google son un servicio distinto (Google Tasks) y su API solo guarda la fecha, sin la hora.

Necesitarás crear una credencial propia en Google Cloud. Mientras esté en modo de prueba, Google pide iniciar sesión de nuevo cada 7 días.

## Módulos

### 0. Prueba de iCloud

- **Hace:** iniciar sesión con 2FA y leer. No escribe nada.
- **Casos:** secciones, subtareas, repeticiones, listas compartidas, cambios hechos en el iPhone con el PC apagado y sesión caducada.
- **Terminado cuando:** lo leído coincide con tu iPhone durante varios días.
- **Si falla un caso:** se anota qué sí funciona y decides si vale la pena seguir.
- **Si no lee nada:** probar la otra biblioteca y, después, pyicloud como proceso auxiliar en Python.

### 0b. Prueba de creación de listas

- **Hace:** solo en listas de prueba, crear desde el PC una lista y una sección, imitando las hechas en el iPhone.
- **Desde ambos dispositivos:** crear y editar recordatorios, moverlos entre secciones y borrar uno de prueba.
- **Terminado cuando:** cada operación se ve bien en el otro dispositivo, también la sección creada desde el PC, y todo sigue igual al día siguiente.
- **Se anota:** resultado de cada operación por separado. También, si iCloud y la biblioteca permiten fijar o recuperar un identificador que sobreviva al envío.
- **Si falla:** se detiene y decides el rumbo antes de seguir.

### Decisión si 0b falla

Pasar a un servidor CalDAV propio no es cambiar de biblioteca: cambia el producto y la arquitectura. Los datos vivirían en tu servidor y no en iCloud. Habría que alojarlo, darle HTTPS, hacerlo accesible al iPhone, respaldarlo y mover tus listas actuales. El iPhone no mostraría secciones. La otra opción es seguir en iCloud y crear listas en el iPhone. Si eliges CalDAV, se rehace el plan antes de programar.

### 1. Núcleo y datos (`ludux-core`)

- **Guarda:** listas, secciones, recordatorios, subtareas, etiquetas, repeticiones, cola de envío y conflictos.
- **Identificadores:** propio y estable, más el de iCloud.
- **Fechas:** con hora, instante en UTC y zona IANA elegida. De todo el día, solo la fecha local.
- **Escritura:** solo `luduxd` escribe en SQLite (modo WAL). La ventana le pide los cambios por D-Bus.
- **Recursos:** desde aquí se miden memoria y CPU en reposo, al sincronizar y sin red, con 1000 recordatorios de prueba. No se aprueba el módulo sin fijar los límites de la tabla de recursos.
- **Terminado cuando:** las pruebas de crear, editar, completar, mover y borrar pasan.

### 2. Vista de lista

- **Pantalla:** barra lateral con Hoy, Programados, Todos, Marcados, Completados y tus listas.
- **Acciones:** crear y editar listas y recordatorios, buscar, atajos de teclado. Borrar pide confirmación.
- **Terminado cuando:** se usa a diario sin iCloud.

### 3. Vista de tablero

- **Columnas:** las secciones de la lista, más «Sin sección».
- **Acciones:** arrastrar tarjetas y columnas; crear, renombrar y borrar secciones.
- **Al borrar una sección:** sus recordatorios pasan a «Sin sección».
- **Terminado cuando:** cambiar entre lista y tablero no pierde ni reordena nada.

### 4. Sincronización con iCloud

- **Cuándo:** al abrir y tras cada cambio local. Cada 5 minutos como respaldo, ajustable. Lo cambiado en el iPhone puede tardar ese tiempo.
- **Modos:** «Solo lectura» o «Lectura y escritura», siempre visible. La escritura se activa tras probar editar, mover y borrar en una lista de prueba.
- **Cola:** cada cambio tiene identificador y estado, y sobrevive a un cierre a mitad.
- **Errores de red:** esperas cada vez más largas y reintentos limitados. Después queda pendiente y visible.
- **Conflictos:** cambios en campos distintos se unen. En el mismo campo queda el del iPhone, y el recordatorio muestra una marca que lleva a «Conflictos».
- **Cada conflicto guarda:** campo, valor anterior, valor del iPhone, valor de Ludux y fechas. Varios en un recordatorio se agrupan y se resuelven campo por campo.
- **Editar con conflicto pendiente:** se edita el valor actual y se sincroniza. El conflicto sigue ahí; elegir el valor antiguo de Ludux lo envía como cambio nuevo.
- **Borrar contra editar:** no se borra nada solo; la app pregunta. Completar no es borrar.

**Volver atrás.** Un botón pasa a «Solo lectura»: no se envía nada y la cola queda visible. Antes de activar la escritura se hace una copia de la base. Para restaurarla, el servicio se detiene, guarda primero una copia del estado actual y carga la elegida en «Solo lectura». Restaurar no deshace lo que ya llegó a iCloud.

**Diferencias tras restaurar.** Antes de permitir escritura, Ludux lee iCloud completo y lo compara con la copia sin modificar ninguno. Muestra lo que solo está en iCloud, lo que solo está en la copia y los campos distintos. Por cada diferencia eliges conservar iCloud o enviar lo de la copia; por defecto se conserva iCloud. Nada se borra ni se vuelve a crear sin tu confirmación. La escritura sigue bloqueada mientras no termine esta revisión.

**Prueba obligatoria de reintento.** iCloud recibe el cambio, Ludux pierde la respuesta, se cierra y reinicia. Nunca reenvía a ciegas: primero lee el estado remoto. Con un identificador estable, comprobado en el módulo 0b, busca el registro por él. Sin identificador, compara lista, sección, campos y fecha. Si no puede saber si se aplicó, marca la operación como «incierta» y te pregunta. Pasa si al crear, editar, mover o borrar no hay duplicados ni pérdidas.

### 5. Servicio y avisos (`luduxd`)

- **Hace:** ejecutar la sincronización y avisar a su hora, con «Completar» y «Posponer».
- **Posponer:** 10 minutos, 1 hora o mañana a las 9:00.
- **Repeticiones:** se comportan como en tu iPhone; se comprueba en el módulo 0.
- **Terminado cuando:** avisa bien tras reiniciar, suspender o cambiar la hora. Varios vencidos se agrupan en un aviso.
- **Si algo falla:** la app muestra que el servicio está detenido o que las notificaciones están desactivadas.

### 6. Widget

- **Muestra:** vencidos y pendientes de hoy.
- **Acciones:** completar y abrir Ludux.
- **Terminado cuando:** funciona en GNOME y en Hyprland.

### 7. Google Calendar

- **Hace:** mostrar tus eventos en Hoy y Programados. Solo lectura.
- **Terminado cuando:** un cambio en Google aparece en Ludux.

### 8. Entrega

- **Incluye:** paquete .deb y README con instalación, riesgos de iCloud y la nota sobre Protección Avanzada de Datos.

## Fases

1. Terminar y aprobar este plan.
2. Reducir la memoria de tus widgets actuales.
3. Crear el proyecto en `~/ProyectosDev/ludux`.
4. Construir los módulos del 0 al 8, en ese orden.

## Decisiones

- **Nombre:** Ludux, por Linux y to-do.
- **Protección Avanzada de Datos:** el README debe explicarla.
- **Google:** solo ver el calendario.
- **Idioma de la app:** español.
