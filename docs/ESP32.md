# Fase 3 · Ejecutar FreeHands en el ESP32

**Estado al 29 de diciembre de 2026** · Diseño propuesto para la línea 0.2. El firmware está pendiente de implementación y validación.

## Objetivo y primera demostración

Instalar el servidor de FreeHands en una placa ESP32. La placa arrancará al recibir alimentación y atenderá las solicitudes de la aplicación móvil por Wi-Fi local. Se conservará la opción de ejecutar el servidor directamente en la PC. **Ambas instalaciones usarán la misma APK**, sin cambiar su código ni exigir hardware adicional a quienes usen el modo actual.

La primera demostración comenzará con el servidor de escritorio cerrado. Desde la APK, el usuario escaneará el QR del ESP32, vinculará el teléfono y abrirá una carpeta autorizada en la PC. Después cerrará el adaptador de la PC. La placa, con alimentación independiente, deberá seguir respondiendo a consultas de estado e impedir la ejecución de órdenes hasta que vuelva a conectarse el equipo.

## Dos formas de instalar FreeHands

| Función | Instalación actual | Instalación en ESP32 propuesta |
|---|---|---|
| Servidor HTTPS y API móvil | Agente Rust en la PC | Firmware Rust en el ESP32 |
| Vinculación, sesiones y propuestas | Agente en la PC | ESP32, con aprobación local del propietario |
| Cliente del usuario | APK de FreeHands | La misma APK y el mismo protocolo |
| Permisos y carpetas | Agente en la PC | El ESP32 aplica los permisos y el adaptador de la PC vuelve a comprobarlos. Las rutas permanecen en la PC. |
| Integración con el sistema | Agente en la PC | Adaptador ligero de Windows, macOS o Linux |
| IA local opcional | Ollama o LM Studio en la PC | El adaptador consulta al proveedor local de la PC para las frases que lo necesiten. |

El usuario elige el servidor mediante el QR. Cambiar de instalación requiere vincularse al nuevo servidor. No se copiarán credenciales entre equipos ni se presupone que la APK gestione dos sesiones simultáneas.

## Arquitectura del modo ESP32

```mermaid
flowchart TD
    A["APK actual"] <-->|"HTTPS"| B["FreeHands en ESP32"]
    B <-->|"Canal local autenticado"| C["Adaptador Rust en la PC"]
    C --> D["Explorador y audio"]
    C <-->|"Consulta opcional"| E["IA local en la PC"]
    F["Panel privado en la PC"] --> C
```

### Qué ejecutará la placa

- Servidor HTTPS, identidad del servidor, invitaciones, sesiones, revocación y estado de conexión.
- Catálogo de acciones autorizadas por teléfono, alias e identificadores de carpetas, interpretación de frases básicas y confirmaciones con vencimiento.
- Validación de solicitudes, control de duplicados y envío de acciones tipadas al adaptador. La placa será responsable de tomar estas decisiones incluso con el servidor de escritorio apagado.
- Conservación de la configuración y las identidades en almacenamiento protegido. Las propuestas, invitaciones y órdenes en curso se descartarán al reiniciar.

### Qué permanecerá en la PC

El adaptador se ejecutará en la sesión del usuario. Tendrá acceso al explorador, al audio y, opcionalmente, al modelo instalado. Mantendrá el panel de administración en la interfaz local y la relación entre identificadores y rutas reales. Se podrá ejecutar sin iniciar el servidor móvil de escritorio.

Antes de actuar, comprobará la identidad de la placa, el teléfono autorizado, los permisos locales, la sesión desbloqueada y el destino de la acción. Si los permisos de la PC y de la placa difieren, prevalecerá la restricción más estricta. El adaptador rechazará órdenes de terminal, rutas arbitrarias y acciones ajenas al catálogo.

La primera versión cubrirá una placa y una PC. El servidor podrá permanecer encendido con la PC apagada, pero abrir carpetas, cambiar el audio o consultar el modelo requiere que el equipo correspondiente esté disponible. Ejecutar un modelo generativo dentro del microcontrolador queda fuera de esta fase.

## Instalación y vinculación previstas

1. **Instalar el firmware.** Cargar por USB la imagen correspondiente a la placa y configurar la red local desde una utilidad de confianza. Crear una identidad propia de la placa sin incluir secretos en el binario.
2. **Asociar la PC.** Registrar por USB la confianza inicial entre la placa y el adaptador. Para el uso cotidiano, el adaptador iniciará una conexión local autenticada en ambos extremos con el ESP32. Evaluar TLS mutuo y medir su consumo junto al servidor móvil. Separar este canal de la API de teléfonos de la red privada.
3. **Vincular la APK.** El panel privado solicitará una invitación al ESP32 y mostrará su QR. La dirección y la huella corresponderán a la placa. El propietario comparará el código de seis dígitos y aprobará el vínculo desde la PC. Cada teléfono empezará sin permisos.
4. **Autorizar acciones.** Elegir las carpetas, el volumen y la reproducción por teléfono. El adaptador solo compartirá con la placa identificadores y alias permitidos. La PC comprobará de nuevo los permisos al ejecutar.
5. **Recuperar o revocar.** La pausa, la revocación o la pérdida de conexión invalidarán propuestas pendientes. Al reconectar, sincronizar permisos antes de aceptar órdenes nuevas. Si cambia la identidad o la dirección de la placa, volver a vincular mediante QR. Documentar el borrado de credenciales al restablecer el dispositivo.

## Contrato de la APK que se debe conservar

Usar como referencia [el cliente Android](../android/src/app/freehands/Main.java), [la interfaz móvil](../web/mobile.js) y [la API del agente](../src/main.rs) de la versión 0.2.0-alpha.1. La prueba de compatibilidad usará el mismo archivo APK contra las dos instalaciones.

| Comprobación | Criterio de aceptación |
|---|---|
| QR y certificado | Conservar `https://<IPv4-privada>:47371/#<huella>.<clave>`. La huella SHA-256 y la clave tienen 64 caracteres hexadecimales cada una. Presentar un único certificado vigente y válido para la IP de la placa. |
| Transporte | Conservar `POST /api`, JSON, `Authorization: Bearer` y `x-freehands-protocol: 1`. Mantener los estados HTTP y campos que interpreta el cliente. |
| Sesiones | Probar `pair`, `status` y `forget`. La invitación es de un uso y dura 60 segundos. La aprobación tiene su propia ventana de 60 segundos. |
| Acciones | Probar `open`, las nueve acciones de `media`, `ask`, `confirm` y `cancel`. Las propuestas de texto vencen a los 30 segundos. Los botones siguen funcionando sin modelo. |
| Límites del cliente | Verificar la conexión dentro de 3,5 segundos, lectura dentro de 25,5 segundos y respuestas de hasta 65 536 bytes. Acotar los catálogos y la memoria del firmware antes de habilitar más sesiones. |
| PC desconectada | El ESP32 responde a `status` con `paused: true` para deshabilitar controles en la APK actual. Rechazar acciones sin guardarlas. Si se pierde una respuesta, evitar reenvíos automáticos. |

## Implementación en Rust y hardware

Separar del [ejecutable actual](../Cargo.toml) los tipos del protocolo y las reglas de permisos que se puedan reutilizar. Proponer `crates/protocol/` y `crates/policy/` para la lógica compartida, `firmware/esp32/` para Rust con ESP-IDF y `crates/desktop-adapter/` para la integración de escritorio. El proyecto de escritorio deberá seguir compilando sin instalar las herramientas de Espressif.

Evaluar primero el ESP32 clásico y contrastarlo con un ESP32-S3 con PSRAM. El prototipo debe medir la memoria interna libre, el mayor bloque disponible, el espacio de flash, el tiempo de conexión y la estabilidad bajo carga con el teléfono y el adaptador conectados a la vez. Elegir los perfiles admitidos según los resultados. Si una placa no sostiene ambas conexiones, documentar el límite sin reducir las verificaciones de identidad. No se requieren pulsadores, pantalla ni periféricos de control.

## Entregas y criterios de cierre

| ID | Entrega | Depende de | Resultado verificable |
|---|---|---|---|
| FH-17 | Prueba de viabilidad en placa | — | Arrancar el servidor HTTPS en el ESP32, conectar la APK y simular el adaptador al mismo tiempo. Registrar memoria, latencia y reinicios por cada placa ensayada. |
| FH-18 | Protocolo y permisos compartidos | — | Ejecutar las mismas pruebas de contrato sobre el servidor actual y el prototipo. Conservar el funcionamiento directo de la APK sin placa. |
| FH-19 | Servidor FreeHands en firmware | FH-17, FH-18 | Generar invitaciones, vincular, consultar estado, autorizar, revocar y reiniciar con persistencia protegida. Rechazar certificados incorrectos y enlaces vencidos. |
| FH-20 | Adaptador de escritorio | FH-18 | Asociar una PC, comprobar la sesión y ejecutar acciones autorizadas sin el servidor móvil de escritorio. Verificar que el canal de teléfonos no administra la PC. |
| FH-21 | Integración de extremo a extremo | FH-19, FH-20 | Probar carpetas, multimedia y texto con y sin IA. Cortar la red, apagar la PC y reiniciar la placa sin repetir órdenes ni conservar confirmaciones pendientes. |
| FH-22 | Distribución y pruebas físicas | FH-21 | Publicar firmware por placa validada y adaptadores por sistema, con sumas SHA-256 y guía de instalación y recuperación. Verificar que se usó el mismo APK mediante su huella SHA-256. |

### Matriz de validación pendiente

| Instalación | Windows x64 | Linux x64 | macOS Intel | macOS Apple Silicon |
|---|---|---|---|---|
| PC directa sin placa | Regresión | Regresión | Regresión | Regresión |
| Servidor en ESP32 clásico | Pendiente | Pendiente | Pendiente | Pendiente |
| Servidor en ESP32-S3 con PSRAM | Pendiente | Pendiente | Pendiente | Pendiente |

Para cada combinación registrar versión de agente, adaptador y firmware, modelo y memoria de la placa, sistema operativo y resultado. Probar dos teléfonos con permisos diferentes, revocar uno y comprobar que el otro conserva su acceso. Repetir diez ciclos de desconexión y reconexión sin ejecución diferida. Validar también una hora de consultas periódicas de estado sin reinicios ni agotamiento progresivo de memoria.

El criterio final es que **la misma APK controle una PC en ambas modalidades** y que, al utilizar el ESP32, sea la placa la que siga atendiendo la API cuando se cierre el adaptador. La compatibilidad se anunciará únicamente para combinaciones comprobadas en hardware físico.

## Referencias técnicas

- [Rust para ESP y herramientas de compilación](https://docs.espressif.com/projects/rust/book/getting-started/toolchain.html)
- [Servidor HTTPS en ESP32](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/protocols/esp_https_server.html)
- [Servidor HTTPS en ESP32-S3](https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/api-reference/protocols/esp_https_server.html)
- [Almacenamiento NVS cifrado para ESP32](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/storage/nvs_encryption.html)
