# Fase 3 · FreeHands para ESP32 y objetos físicos

**0.2.0-alpha.2 · Implementación experimental.** [Instalación, cableado, compilación y recuperación](../firmware/esp32/README.md). El núcleo Rust y la interfaz del APK pasaron pruebas simuladas. La imagen de ESP32 clásico y el APK se compilaron. No se han validado en hardware físico.

## Avance de las entregas

- **FH-17 y FH-19.** Firmware compilado con Rust para Xtensa y ESP-IDF 5.4.2. Incluye control de GPIO25, lectura de GPIO26 y configuración local desde GPIO27. Falta medir memoria en ejecución y validar red, certificados y pines en placa.
- **FH-18 y FH-20.** [Simulador](../firmware/esp32/src/bin/simulator.rs), [pruebas de permisos](../firmware/esp32/tests/objects.rs) y [prueba de los recursos del APK](../tests/objects_ui.py) con dos placas y una PC simulada. El selector y la migración de credenciales son de Android. La web e iOS conservan el modo de escritorio. Falta probar la migración en un Android real firmado con la misma clave.
- **FH-21 y FH-22.** Pasaron las pruebas de aislamiento, revocación, reinicio lógico, deduplicación y diez desconexiones simuladas. Se prepararon paquetes de ensayo. Quedan pendientes las pruebas físicas, la prueba de una hora y la distribución estable.

## Qué podrá hacer el usuario

Instalar FreeHands en un ESP32, conectarlo a un objeto y manejar ese objeto directamente desde el celular. Por ejemplo, al elegir **Taller** en la aplicación, el usuario verá **Luz de la mesa** y podrá encenderla, apagarla o consultar el estado de la salida. Si elige **Laptop**, verá las carpetas y los controles multimedia de esa computadora.

**La PC y el ESP32 son dispositivos independientes.** Cada uno recibe las órdenes que le corresponden y las ejecuta en su propio entorno. La placa funcionará con alimentación propia y red local, incluso en una vivienda donde nunca se haya instalado FreeHands en una computadora.

```mermaid
flowchart TD
    A["FreeHands en el celular"] <-->|"Conexión directa"| B["FreeHands para PC"]
    A <-->|"Conexión directa"| C["FreeHands para ESP32"]
    B --> D["Carpetas y audio del equipo"]
    C --> E["Luz u otra salida compatible"]
    F["Sensor compatible"] --> C
```

| Aspecto | FreeHands para PC | FreeHands para ESP32 |
|---|---|---|
| Dónde se instala | Windows, macOS o Linux | Firmware en la placa |
| Qué controla | Funciones de esa computadora | Objetos conectados a esa placa |
| Ejemplo | Abrir Descargas o pausar música | Encender una luz de prueba o leer una entrada |
| Qué necesita | Agente activo y sesión habilitada | Alimentación, conexión local y periférico compatible |
| Quién autoriza | Propietario de la PC desde su panel | Propietario de la placa desde la aplicación vinculada |
| Dependencia del otro dispositivo | Ninguna | Ninguna |

El ESP32 no enviará acciones a una computadora ni necesitará un adaptador de escritorio. Tampoco requerirá un modelo de IA, una cuenta en la nube o acceso a Internet. La integración actual de IA local seguirá disponible para las funciones de PC.

## Primera versión del firmware

El prototipo utilizará un ESP32 clásico con un perfil de placa documentado. El primer caso de uso será una luz LED de prueba de baja tensión. Se añadirá una entrada digital para comprobar la lectura de estado. Registrar la placa exacta, revisión, periféricos y esquema de conexión antes de publicar una imagen compatible.

| Objeto | Control en el celular | Comportamiento esperado |
|---|---|---|
| Luz de prueba | Encender y apagar | Fijar el estado solicitado. Repetir «encender» deja la luz encendida. |
| Entrada digital de prueba | Consultar estado | Mostrar el último valor leído y cuándo se recibió. Rechazar órdenes de escritura. |

El firmware expondrá objetos con identificadores estables, nombres editables y una lista explícita de acciones permitidas. El perfil de hardware determinará los pines, la polaridad y el estado inicial. La aplicación no permitirá escribir en pines arbitrarios. El usuario podrá renombrar un objeto sin cambiar su identidad ni sus permisos.

El estado de una salida indica lo que la placa aplicó. La aplicación solo afirmará que el objeto físico respondió si existe una lectura independiente que lo confirme.

**Ampliaciones posteriores.** Evaluar regulación de brillo, sensores de temperatura y otros actuadores con controladores específicos. Cada tipo requerirá límites, comportamiento ante fallos y pruebas propias. El primer prototipo excluye instalaciones de tensión de red, cerraduras, calefacción y cargas con riesgo mecánico.

## Una sola aplicación para distintos dispositivos

La [APK de Android](../android/src/app/freehands/Main.java) conserva vínculos individuales en un almacén cifrado. La [interfaz compartida](../web/mobile.js) habilita el selector y los objetos cuando detecta la integración Android. La versión 0.2.0-alpha.1 se limitaba a una sola sesión.

1. **Mis dispositivos.** Mostrar cada PC y cada placa por nombre, tipo y disponibilidad. Guardar los vínculos y las credenciales por separado. Permitir añadir un ESP32 aunque la lista esté vacía.
2. **Pantalla de PC.** Mantener carpetas, multimedia e IA local. Conservar el flujo actual de vinculación por QR.
3. **Pantalla de ESP32.** Mostrar solo los objetos y controles que esa placa autoriza al teléfono. Al elegir una luz se verá su nombre, el dispositivo de destino y las acciones disponibles.
4. **Cambio de destino.** Descartar propuestas pendientes de la vista anterior. Una respuesta tardía solo podrá actualizar el dispositivo que la originó. Nunca transferir una orden a otro equipo si el elegido está desconectado.
5. **Compatibilidad.** Migrar el vínculo de escritorio existente sin perderlo. Probar una APK actualizada con el agente de PC 0.2.0-alpha.1. La APK anterior seguirá sirviendo para la PC. El control de objetos requerirá la actualización.

## Puesta en marcha sin una PC operativa

1. **Preparar la placa.** Distribuir una imagen de firmware por perfil y una guía de carga inicial. La carga de una placa vacía podrá requerir herramientas de programación. Con el firmware instalado, el alta y el uso cotidiano se harán desde el celular.
2. **Dar de alta el ESP32.** Activar una ventana de configuración mediante una acción física local. Probar un punto de acceso Wi-Fi temporal con el aprovisionamiento seguro de ESP-IDF y una credencial única por unidad. Documentar cómo obtenerla durante la carga inicial. No incluir una contraseña común en las imágenes.
3. **Vincular al propietario.** La aplicación comprobará la identidad de la placa, configurará la red privada y registrará el primer teléfono autorizado. Cerrar el canal de configuración tras el alta o al vencer el plazo. Las conexiones posteriores verificarán la identidad guardada.
4. **Configurar los objetos.** Asignar nombres y permisos de lectura o control por objeto. Cada teléfono adicional requerirá autorización del propietario. La placa validará cada solicitud y permitirá revocar un teléfono sin afectar a los demás.
5. **Recuperar el dispositivo.** Prever un restablecimiento físico que deje las salidas en su estado inicial y borre vínculos y datos de red. Una placa restablecida requerirá una nueva vinculación.

## Contrato de la versión experimental

- **Rust y ESP-IDF.** El proyecto de firmware se encuentra en `firmware/esp32/`. Mantener la compilación de escritorio independiente del entorno de Espressif. Compartir únicamente los tipos de protocolo y las validaciones que sean comunes.
- **Identidad.** Separar el identificador del dispositivo de su nombre y dirección IP. La respuesta de estado del nuevo firmware indicará `device_type: "esp32"`, versión de protocolo y capacidades autorizadas. Un vínculo antiguo de PC se conservará como tal. Rechazar tipos desconocidos o cambios inesperados de identidad.
- **Conexión local.** El teléfono contactará directamente con cada destino mediante HTTPS autenticado. Las claves y los permisos serán independientes. Conservar el contrato actual de escritorio y validar el almacenamiento protegido en la placa.
- **Acciones.** Se admiten `list_objects`, `get_state` y `set_state`. Para cada solicitud comprobar dispositivo de destino, objeto, operación, valor, permiso y vigencia. Rechazar operaciones de escritorio en el ESP32 y operaciones de objetos en la PC.
- **Pérdida de conexión.** Mostrar el estado como desconocido o desactualizado hasta volver a leerlo. No conservar órdenes para ejecutarlas al reconectar. Para la luz de prueba, arrancar apagada, apagar tras 30 segundos de desconexión en el prototipo y comprobar que un reinicio no genere activaciones inesperadas.

El móvil envía `POST /api` por HTTPS al puerto 47371 con el token del vínculo en la cabecera Bearer. El propietario puede usar `invite`, `grant`, `revoke`, `rename` y `wifi`. La respuesta a `status` devuelve las capacidades y, para quienes tienen permiso de control, un valor de un solo uso que vence a los 15 segundos. Sustituye los valores de ejemplo por el identificador de placa y el nonce vigentes. Genera un identificador de solicitud hexadecimal nuevo por acción.

```json
{
  "op": "set_state",
  "device_id": "7bd19343a9aeb729",
  "object_id": "light",
  "value": true,
  "nonce": "ca16772c55ae2df342985311a78ca780",
  "request": "1f43a46dd5b74c948c0fb78bac48e24d"
}
```

## Entregas y criterios de cierre

| ID | Entrega | Depende de | Resultado verificable |
|---|---|---|---|
| FH-17 | Perfil de placa y prototipo Rust | — | Encender y apagar el LED, leer la entrada y comprobar el arranque con salida apagada. Registrar memoria y flash utilizadas. |
| FH-18 | Contrato de dispositivos y simulador | — | Simular una PC y dos placas con objetos del mismo nombre. Las solicitudes llegan solo al destino elegido. |
| FH-19 | Firmware autónomo | FH-17, FH-18 | Completar el alta desde el celular, servir la API local, aplicar permisos y controlar la salida con la PC apagada. |
| FH-20 | Aplicación móvil unificada | FH-18 | Migrar la sesión anterior y alternar entre PC y placas sin perder credenciales ni mezclar controles. |
| FH-21 | Validación física y aislamiento | FH-19, FH-20 | Superar las pruebas de la tabla siguiente, incluidas desconexiones, reinicios y revocación. |
| FH-22 | Distribución | FH-21 | Publicar firmware por placa validada, una APK compatible con ambos tipos, sumas SHA-256, esquema del prototipo y guía de recuperación. |

## Pruebas de aceptación

| Escenario | Resultado requerido |
|---|---|
| Solo celular y ESP32, sin PC ni Internet | Vincular una placa con firmware ya instalado, encender y apagar la luz y consultar la entrada usando únicamente la red local. |
| Solo celular y PC | Abrir una carpeta y controlar el audio como en la fase 2, sin ESP32. |
| Una PC y dos placas | Seleccionar una de dos luces con el mismo nombre y verificar físicamente que solo cambia la elegida. Apagar una placa y seguir usando la otra y la PC. |
| Dos teléfonos | Dar acceso de lectura a uno y control al otro. Verificar el rechazo de escritura del primero y la revocación individual. |
| Red interrumpida y reinicios | Repetir diez ciclos. Ninguna orden antigua se ejecuta al reconectar. El estado mostrado vuelve a coincidir con la lectura de la placa. |
| Cambio de pantalla durante una orden | Una respuesta de la placa anterior no modifica la pantalla del dispositivo seleccionado ni dispara una segunda orden. |

**Criterio decisivo.** La demostración de control del objeto debe completarse con todas las computadoras apagadas. La versión de escritorio también debe seguir funcionando sin una placa presente.

## Referencias de implementación

- [Rust para ESP](https://docs.espressif.com/projects/rust/book/)
- [GPIO del ESP32](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/peripherals/gpio.html)
- [Configuración inicial de Wi-Fi con ESP-IDF](https://docs.espressif.com/projects/esp-idf/en/v5.4.2/esp32/api-reference/provisioning/wifi_provisioning.html)
- [Servidor HTTPS del ESP32](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/protocols/esp_https_server.html)
- [Almacenamiento cifrado en NVS](https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/storage/nvs_encryption.html)
