# Módulo 0: prueba de iCloud (24 de diciembre de 2026)

Biblioteca: icloud-cli, commit b8a6762 (MIT), con `icloud-cli.patch`.

## Funciona
- Inicio de sesión con código por SMS.
- Secretos de sesión en el llavero de GNOME.
- Lectura de listas y recordatorios.

## Arreglos que hicieron falta
1. Apple responde 409 aunque el código sea válido (parche).
2. El llavero no estaba activado al compilar (parche).
3. Hay que crear `~/.local/share/icloud-cli` antes de sincronizar.

## Pendiente
- Confirmar que lo leído coincide con el iPhone.
- Secciones: la biblioteca no las lee.
- Subtareas, repeticiones, listas compartidas, cambios sin conexión, sesión caducada y varios días de uso.

## Secciones (sonda propia: `secciones/`, solo lectura)

Se leen. Dónde vive cada dato en CloudKit (contenedor `com.apple.reminders`, zona `Reminders`):

| Dato | Origen |
| --- | --- |
| Nombre de la sección | registro `ListSection`, campo `DisplayName` |
| Sección borrada | campo `Deleted` = 1 |
| Orden de columnas | archivo JSON de `List.SectionIDsOrderingAsData` |
| Recordatorio en cada sección | archivo JSON de `List.MembershipsOfRemindersInSectionsAsData` |

- Una sección borrada (`Deleted` = 1) puede seguir en el archivo de orden: no se muestra. Confirmado contra el iPhone.
- El conteo por sección sale del archivo de pertenencias; puede incluir completados o borrados.

Ejecutar (desde `pruebas/modulo0`):

    cargo build --release --manifest-path secciones/Cargo.toml --target-dir ../terceros/icloud-cli/target
    ../terceros/icloud-cli/target/release/secciones

## Lista de prueba creada en el iPhone (25 de diciembre de 2026)

- Subtareas: se leen (`Reminder.ParentReminder`).
- Repetición: registro `RecurrenceRule` (`Frequency` = 1 en una tarea semanal, `Interval` = 1), enlazado por `Reminder.RecurrenceRuleIDs`. icloud-cli no lo lee; hay que programarlo.
- La tarea con fecha trae además un registro `Alarm`.
- Una lista nueva puede no traer `SectionIDsOrderingAsData`: las secciones se buscan por `ListSection.List`. Su orden queda sin confirmar.
- `secciones/src/bin/detalle.rs` vuelca los registros de una lista de prueba.

## Módulo 0b: primera escritura (25 de diciembre de 2026)

- Lista creada desde el PC (`icloud reminders lists "Prueba Ludux PC" --create`): **aparece en el iPhone**.
- Pendiente: recordatorios en ambos sentidos, sección creada desde el PC, mover, borrar y revisar al día siguiente.

### Operaciones desde el PC (comprobadas contra el servidor)

- Crear, editar, completar y borrar recordatorios: correcto.
- Crear secciones y colocar recordatorios en ellas (`secciones/src/bin/escribir.rs`): correcto en el servidor.
- El identificador de lista, sección y recordatorio lo genera el PC y se conserva: sirve para no duplicar al reintentar.
- **Confirmado en el iPhone (25 de diciembre):** las secciones creadas desde el PC y la colocación se ven bien.
- Pendiente: revisar al día siguiente; el orden de columnas (`SectionIDsOrderingAsData`) no se escribe todavía.

## Revisión días después (28 de diciembre)

Las listas de prueba y sus secciones siguen igual.
