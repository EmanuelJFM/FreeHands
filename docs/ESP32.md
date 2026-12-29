# Fase 3 · Compatibilidad con ESP32

**Estado al 29 de diciembre de 2026** · Plan de desarrollo para la línea 0.2. El firmware y las pruebas físicas están pendientes.

## Primera demostración

Con el celular ya vinculado y la IA apagada, pulsa **Pausa** en un mando ESP32. La PC pausa el reproductor y registra la orden con el nombre del mando. Retira el permiso de reproducción desde la PC. El siguiente intento debe rechazarse y el celular debe conservar sus permisos.

La placa funcionará como un segundo cliente de FreeHands. El celular seguirá conectado directamente al agente Rust. La PC conservará el modelo local y decidirá qué acciones autorizar. El mando se podrá usar sin tener el celular conectado.

## Alcance y equipo

| Elemento | Decisión propuesta |
|---|---|
| Placa inicial | ESP32 clásico, con ESP32-DevKitC V4 como referencia. Registrar módulo, revisión y memoria de la unidad ensayada. |
| Prototipo | Cable USB de datos, cuatro pulsadores, un LED con resistencia, protoboard y cables. Documentar los GPIO tras revisar el esquema de la placa. |
| Controles | Dos botones de volumen, uno para reproducir y otro para pausar. Evitar un botón de alternancia que dependa de conocer el estado del reproductor. |
| Red | Wi-Fi local de 2,4 GHz, con la PC accesible en la misma red privada. USB se utilizará para cargar y configurar la placa. |
| Firmware | Rust con ESP-IDF en un proyecto Cargo independiente, propuesto en `firmware/esp32/`. La compilación habitual del agente seguirá funcionando sin herramientas de Espressif. |
| Sistemas de escritorio | Windows x64, Linux x64 y macOS. Registrar por separado Intel y Apple Silicon. |
| Ampliación | Evaluar ESP32-C3 y ESP32-S3 tras validar la placa inicial. Cada variante necesita su propio perfil de pines, compilación y prueba física. |

Las primeras cuatro acciones reutilizan [los controles de la fase 2](MULTIMEDIA.md). Quedan para otra iteración los botones de pistas y silencio, Bluetooth, la actualización inalámbrica y el uso del celular para controlar periféricos conectados a la placa. El reconocimiento de voz se aplaza a una fase posterior.

## Cómo se vinculará el mando

1. **Configurar por USB.** Conectar la placa a una PC de confianza y abrir el asistente local previsto. Introducir la red Wi-Fi sin exponer la contraseña en argumentos, archivos de ejemplo o registros. Conectar a la red antes de generar la invitación.
2. **Invitar desde la PC.** El panel ofrecerá «Vincular mando ESP32». El asistente transferirá por USB la dirección privada del agente, el certificado público, su huella y la clave de invitación de un solo uso. La clave de administración y la clave privada del certificado quedarán en la PC.
3. **Verificar y aprobar.** La placa comprobará la identidad TLS antes de enviar credenciales. Generará su propio token y solicitará el vínculo. El asistente mostrará por USB los seis dígitos recibidos de la placa. El usuario los comparará con el panel y aprobará allí. La invitación y la aprobación tienen ventanas independientes de 60 segundos.
4. **Asignar permisos.** La PC registrará el tipo de dispositivo según la invitación que emitió. El mando empezará sin permisos. El usuario podrá habilitar volumen, reproducción o ambos. Un teléfono ya registrado conservará su configuración.
5. **Usar y retirar.** El LED indicará si el mando está listo, desconectado o bloqueado mediante patrones documentados. El panel permitirá revocar solo ese mando. El restablecimiento físico borrará el vínculo y la red guardada. Si se pierde la placa, habrá que revocarla desde la PC.

## Contrato con el agente

La referencia es [el agente de 0.2.0-alpha.1](https://github.com/EmanuelJFM/FreeHands/blob/4fa5a20ace8eae46480c44788cff8fdee1b80f43/src/main.rs). Reutilizar `POST https://<IPv4-privada>:47371/api`, con la misma IP y puerto en `Host`, JSON y `Authorization: Bearer <token>`. El panel de administración seguirá limitado a la propia PC. La placa no abrirá un servidor ni accederá al proveedor de IA.

| Operación | Regla del mando |
|---|---|
| `pair` | Usar la invitación una sola vez y un token aleatorio propio de 64 caracteres hexadecimales. Hasta la aprobación, mantener los botones inactivos. |
| `status` | Proponer una respuesta reducida con pausa y permisos multimedia, sin alias, rutas ni modelo. Comprobar la cabecera `x-freehands-protocol` y exigir que el agente confirme el perfil de mando antes de activar los botones. |
| `media` | Permitir exclusivamente `volume_down`, `volume_up`, `play` y `pause` según los permisos vigentes. Validar la lista en el agente, incluso si el cliente envía otra acción válida para teléfonos. |
| `forget` | Desvincular si hay conexión. El borrado local debe poder completarse sin conexión. |

El perfil de mando y la respuesta reducida son cambios pendientes del agente. La invitación se asociará al perfil en la PC y el cliente no podrá cambiarlo. Para detectar agentes antiguos, añadir a `pair` un campo opcional `profile` con el valor `esp32` que debe coincidir con la invitación. La versión actual rechaza campos desconocidos. Los teléfonos podrán seguir omitiéndolo. Conservar el contrato de los teléfonos existentes. Denegar al mando las operaciones de carpetas, texto y confirmación, aunque se soliciten directamente por la API. Evitar que un agente antiguo se acepte silenciosamente como compatible.

Este ejemplo representa una pulsación de pausa. El identificador es ilustrativo.

```json
{
  "op": "media",
  "command": { "action": "pause" },
  "request": "1f43a46dd5b74c948c0fb78bac48e24d"
}
```

- Generar un identificador nuevo de 32 caracteres hexadecimales por pulsación. Filtrar el rebote y esperar a que se suelte el botón. Mantener una sola solicitud en curso y respetar el intervalo actual de 180 ms entre acciones multimedia.
- Ante un corte, un tiempo de espera agotado o una respuesta perdida, descartar la pulsación y volver a consultar el estado. Nunca reproducir órdenes almacenadas al reconectar. La deduplicación del agente es limitada y se pierde al reiniciar.
- Mostrar por separado una orden simulada (`simulated`) y una enviada al sistema (`dispatched`). El segundo resultado no garantiza que el reproductor haya cambiado de estado.
- Ante una denegación (403), revisar el vínculo y permisos. Ante pausa (423), esperar la reactivación. Ante ocupación (429) o reproductor no disponible (503), indicar el fallo y esperar otra pulsación.
- Si cambia la IP o la identidad del servidor, detener el envío y volver a vincular por USB. No desactivar la validación TLS. En el prototipo usar credenciales en memoria y desactivar la persistencia automática del Wi-Fi. Para conservarlas entre reinicios, validar primero el almacenamiento cifrado y su borrado en la placa elegida.

## Trabajo por entregas

| ID | Entrega | Depende de | Criterio para cerrar |
|---|---|---|---|
| FH-17 | Prototipo en Rust y esquema de conexiones | — | Compilar y cargar en una placa identificada. Comprobar los cuatro botones, el LED y una conexión HTTPS verificada. Registrar memoria libre durante la conexión y tamaño del firmware. |
| FH-18 | Perfil de mando en el agente y el panel | — | Crear invitaciones diferenciadas, migrar registros anteriores y probar permisos y revocación por separado con un cliente simulado. |
| FH-19 | Asistente USB y vínculo | FH-17, FH-18 | Completar la vinculación sin pantalla en la placa. Rechazar invitaciones vencidas, certificados distintos y aprobación cancelada. Probar el borrado de credenciales. |
| FH-20 | Control multimedia y reconexión | FH-19 | Superar la prueba de pulsaciones y desconexión con el modelo apagado. Verificar que la pausa local y el bloqueo de sesión impiden las acciones. |
| FH-21 | Compilación y distribución | FH-17, FH-18 | Fijar versiones de Rust para ESP, ESP-IDF y dependencias. Automatizar pruebas del protocolo y compilación separada. Preparar binario por placa, SHA-256 y guía de carga y recuperación sin secretos. |
| FH-22 | Pruebas físicas y documentación de compatibilidad | FH-20, FH-21 | Ejecutar la matriz, adjuntar resultados y publicar únicamente los perfiles verificados. Repetir las pruebas de Android, iOS y web. |

## Pruebas de aceptación

Primero usar un cliente simulado. Para ensayar con una placa real en modo de demostración, iniciar el agente con `freehands --demo --ip <IPv4-privada-de-la-PC>` en una red de prueba. Con `--demo` solo, el agente escucha en la dirección local de la PC. Repetir después fuera de la simulación con el volumen bajo y un reproductor abierto.

| Prueba | Resultado requerido |
|---|---|
| Pulsaciones | 25 pulsaciones por botón, separadas al menos un segundo. Verificar una sola orden por pulsación en condiciones normales y registrar los fallos de entrega. Alternar subir con bajar y reproducir con pausar. |
| Corte de red | En diez ciclos de desconexión y reconexión, ninguna pulsación anterior se ejecuta al volver. Registrar tiempo de recuperación. |
| Aislamiento | Sin permisos, ninguna acción. Con un único permiso, solo su grupo. Revocar el mando mientras se usa el celular y comprobar que el teléfono sigue funcionando. |
| Privacidad | Sin tokens, claves Wi-Fi ni invitaciones en consola de depuración, historial, artefactos o repositorio. Verificar el borrado tras restablecer la placa. |
| Uso real | En cada escritorio, probar los cuatro botones, pausa del agente, bloqueo de sesión, reproductor cerrado y reinicio. Medir mediana y percentil 95 desde la pulsación hasta la respuesta del agente. |

| Placa de referencia | Windows x64 | Linux x64 | macOS Intel | macOS Apple Silicon |
|---|---|---|---|---|
| ESP32-DevKitC V4 | Pendiente | Pendiente | Pendiente | Pendiente |

Registrar por celda la revisión de placa, versión del sistema, reproductor, versiones del agente y firmware, resultado y evidencia. Una compilación de GitHub Actions verifica el código. La compatibilidad se declarará tras comprobar las acciones en el equipo físico correspondiente.

## Referencias

- [Guía de la ESP32-DevKitC V4](https://docs.espressif.com/projects/esp-dev-kits/en/latest/esp32/esp32-devkitc/user_guide.html)
- [Rust para ESP y herramientas de compilación](https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html)
- [Cliente HTTPS de ESP-IDF para ESP32](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/protocols/esp_http_client.html)
- [Cifrado de NVS para ESP32](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/storage/nvs_encryption.html)
