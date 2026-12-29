# FreeHands

**Una aplicación móvil para controlar tu computadora y los objetos conectados a tus placas ESP32.**

Plan técnico y de producto · Actualizado el 29 de diciembre de 2026

## Dos tipos de dispositivo independientes

- **FreeHands para PC.** El celular se conecta al agente de Windows, macOS o Linux para abrir carpetas y controlar el audio. La IA local de la computadora es opcional.
- **[FreeHands para ESP32](ESP32.md) · Fase 3 experimental.** El celular se conecta a la placa para controlar objetos físicos y consultar sensores. La placa ejecuta las acciones por sí misma, incluso con la PC apagada.

La aplicación móvil permitirá elegir el dispositivo de destino y mostrará sus controles y permisos. Las secciones 1 a 5 describen el plan inicial de escritorio. La fase 3 tiene su propia arquitectura, entregas y pruebas de aceptación.

> **Primera demostración de escritorio.** Desde un iPhone o un Android, escribe «Abre la carpeta de descargas en mi laptop». La app muestra **Abrir Descargas en Laptop**. Al confirmar, se abre el explorador de archivos de esa computadora. Si el modelo está apagado, el botón **Descargas** sigue funcionando.

El proyecto estará escrito en Rust, será de código abierto y permitirá que cada persona conecte su propio modelo local. El primer lanzamiento se centrará en equipos personales con sesión gráfica iniciada y desbloqueada, dentro de la misma red local. El equipo debe estar encendido y accesible. La app distinguirá entre una PC sin conexión y una PC cuyo modelo no responde.

## 1. Experiencia de uso

1. **Preparar la PC una sola vez.** Instalar FreeHands, elegir un proveedor y un modelo local, probarlo y autorizar carpetas mediante el selector del sistema. Asignar un nombre al equipo y un alias a cada carpeta. La lista empieza vacía.
2. **Vincular el celular.** Desde la PC, generar un QR de un solo uso. Escanearlo con la app, cotejar la identidad mostrada en ambos equipos y aprobar el celular en la PC. La app recuerda el vínculo.
3. **Dar una orden desde el celular.** Elegir la PC, tocar un acceso directo o escribir en el chat. La app muestra el equipo de destino en todo momento. Si dos carpetas tienen nombres parecidos, pide elegir una.
4. **Confirmar y ver el resultado.** Para texto libre, mostrar la acción exacta y el destino. Para un acceso directo previamente autorizado, el toque cuenta como confirmación. Informar si el sistema aceptó la solicitud, la rechazó o quedó sin confirmar.
5. **Recuperar el control.** Un indicador visible en la PC muestra los dispositivos conectados. Desde allí se puede pausar el agente o desvincular un teléfono perdido. La app permite desconectarse y olvidar la PC.

| Orden o situación | Respuesta prevista |
|---|---|
| «Abre Descargas» | Muestra una sola propuesta para la carpeta autorizada en el equipo seleccionado. |
| «Abre el proyecto» y hay dos coincidencias | Ofrece los dos alias permitidos. Espera una selección. |
| «Abre mi carpeta privada» sin permiso | Explica cómo habilitarla desde la PC sin revelar si existe. |
| «Borra todo» | Indica que esa acción está fuera de alcance. No realiza cambios. |
| Modelo apagado | Ofrece los accesos directos. No deriva el texto a un servicio externo. |
| PC suspendida o sin red | Muestra «Sin conexión». Descarta la orden para evitar una ejecución tardía. |

**Pantallas del celular.** Equipos y vinculación, chat con accesos directos, confirmación con destino y actividad reciente. **Panel de escritorio.** Estado del agente y del modelo, carpetas permitidas, dispositivos vinculados y pausa. El uso diario se realiza desde el teléfono. Los permisos nuevos se otorgan en la PC.

## 2. Arquitectura en Rust

Se propone un único repositorio con un espacio de trabajo de Cargo. Tauri 2 empaquetará las interfaces de escritorio y móvil. Se evaluará Leptos con WebAssembly para escribir también la interfaz en Rust. La primera prueba en dispositivos reales debe validar la cámara, el almacenamiento de claves y el acceso a la red local. Si un sistema exige integración nativa, se aislará en un complemento pequeño.

```mermaid
flowchart TD
    A[App móvil] -->|Canal autenticado y cifrado| B[Agente Rust en la PC]
    B -->|Texto| C[Modelo local]
    C -->|Propuesta| D[Validador de acciones]
    B -->|Acceso directo| D
    D -->|Ambigüedad o confirmación| A
    D -->|Permiso vigente| E[Adaptador del sistema]
    E -->|Resultado| B
    B -->|Estado| A
```

| Componente propuesto | Responsabilidad |
|---|---|
| `apps/desktop` | Panel de configuración y agente visible en la sesión del usuario. Se ejecuta sin privilegios de administrador. |
| `apps/mobile` | Vinculación, selección de equipo, chat, accesos directos y confirmaciones. |
| `crates/protocol` | Mensajes versionados, identificadores de solicitud, estados y errores compartidos. |
| `crates/transport` | Conexión local autenticada, expiración, revocación y reconexión. |
| `crates/providers` | Interfaz común para probar el proveedor, listar sus modelos y proponer una intención. |
| `crates/policy` | Verificar dispositivo, equipo, acción y recurso. Decidir si corresponde solicitar confirmación o rechazar. |
| `crates/platform` | Abrir una carpeta mediante el explorador nativo de Windows, Finder o el administrador de archivos de Linux. |

La PC conserva la relación entre alias y ruta. El celular recibe solo los alias autorizados para ese dispositivo. La inferencia ocurre en la PC. Se propone mantener un único proceso de escritorio, limitar las peticiones simultáneas y reutilizar el servidor de IA instalado para evitar cargar otra copia del modelo en memoria.

### Cómo conectar distintos modelos

- **Primer proveedor, Ollama.** Seleccionar un modelo descargado y comprobar que devuelve la estructura esperada. Documentar el modo local de Ollama con `OLLAMA_NO_CLOUD=1`. Verificar el flujo completo sin salida a Internet después de instalar el modelo.
- **Segundo proveedor, LM Studio.** Usar su API local compatible con OpenAI y probar el mismo conjunto de órdenes. Agregar después otros servidores locales que pasen esas pruebas, entre ellos llama.cpp.
- **Compatibilidad por capacidad.** La configuración se realiza en la PC. Admitir solo direcciones de bucle local en la primera versión. El celular nunca recibe credenciales del proveedor. Comprobar que el modelo puede responder en el formato exigido, con tiempo límite y cancelación. Si falla, conservar los botones manuales.
- **Privacidad.** La IA recibe el texto de la orden y los alias necesarios para resolverla. Excluir rutas absolutas, contenido de archivos, historial completo, capturas y credenciales. Los modelos se descargan por separado y conservan sus licencias.

### Ejemplo de propuesta del modelo

```json
{"intent":"open_folder","folder_id":"downloads"}
```

El identificador corresponde a un recurso registrado en esa PC. Los otros resultados posibles son `clarify` y `unsupported`. El agente rechaza propiedades extra y comprueba la pertenencia del identificador al catálogo permitido. Un JSON válido por sí solo nunca concede permiso.

La app envía la confirmación asociada a un identificador temporal generado por el agente. Este conserva el destino, el dispositivo y la acción de la propuesta original. Si cambian los permisos o vence el plazo, la propuesta se descarta. Si se pierde la respuesta, la app consulta el estado de la solicitud antes de volver a intentarlo.

## 3. Límites de seguridad y privacidad

| Riesgo | Control que se debe probar |
|---|---|
| Otro equipo en la misma red | Canal con TLS y autenticación mutua mediante bibliotecas mantenidas. El QR vincula la identidad del equipo con una invitación de un uso que expira en 60 segundos. Aprobación local obligatoria. |
| Pérdida del celular | Claves en el almacén seguro del sistema. Revocar invalida sesiones y confirmaciones pendientes de ese dispositivo. |
| Uso de una carpeta ajena | Autorización por dispositivo, acción y recurso en cada solicitud. Revalidar la carpeta antes de abrirla. Rechazar sustituciones, enlaces o redirecciones fuera del permiso. |
| Modelo equivocado | Catálogo cerrado de acciones. La IA carece de acceso directo al sistema. El agente descarta texto ejecutable y argumentos libres. |
| Doble toque o reconexión | Identificadores únicos por dispositivo, deduplicación y caducidad. Al reiniciar, descartar propuestas pendientes. |
| Exposición de datos | Registrar localmente hora, acción, identificador del dispositivo y resultado. Omitir texto, rutas y secretos. Permitir borrar el historial. |
| Equipo bloqueado o agente pausado | Cancelar acciones pendientes y rechazar nuevas solicitudes. Si no se puede comprobar el estado de la sesión, suspender la ejecución. |

**Fuera del primer lanzamiento.** Terminal remota, borrado de archivos, capturas, control continuo de teclado y ratón, acceso administrativo, exposición de puertos públicos y ejecución desatendida. Para una etapa posterior se estudiará el acceso desde datos móviles mediante una red privada del usuario, manteniendo la misma autenticación y los mismos permisos.

## 4. Hoja de ruta para GitHub

Las versiones son hitos propuestos. Las duraciones son estimaciones de trabajo para una persona con dedicación completa, acceso a los equipos de prueba y experiencia previa en Rust. Se revisarán tras el primer prototipo. Las esperas de certificación y publicación se cuentan por separado.

| Hito | Duración | Resultado que permite cerrar el hito |
|---|---|---|
| M0 · Viabilidad | 1 semana | La interfaz arranca en Android y iPhone. Se valida una apertura local en cada escritorio y se documentan permisos y limitaciones. |
| M1 · Núcleo local | 1–2 semanas | Se registra una carpeta desde la PC y se abre desde el panel. Se rechaza cualquier carpeta sin permiso. |
| M2 · Primer control móvil | 2 semanas | Un teléfono vinculado abre Descargas por botón en la PC, sin usar un modelo. Al revocarlo pierde acceso al instante. |
| M3 · IA local | 1–2 semanas | La misma acción se solicita por texto con Ollama y LM Studio. El usuario puede aclarar, cancelar y confirmar. |
| M4 · Beta multiplataforma | 2 semanas | Las seis combinaciones de móvil y escritorio pasan las pruebas funcionales y de permisos. Hay paquetes de prueba por plataforma. |
| M5 · Publicación v0.1.0 | 1 semana | Una instalación limpia completa la primera demostración siguiendo la guía. Se verifican firmas, controles de integridad y documentación. |

**Estimación inicial de la versión 0.1.0** de 8 a 10 semanas. El primer control desde el celular se busca al terminar la semana 4 o 5. La demostración con IA se busca entre las semanas 5 y 7.

### Tareas listas para convertir en GitHub Issues

| ID | Hito | Tarea | Depende de | Criterios de aceptación |
|---|---|---|---|---|
| FH-01 | M0 | Preparar el proyecto de código abierto | — | Crear el espacio de trabajo de Cargo con pruebas y formato en las tres plataformas. Acordar la licencia, propuesta MIT, y publicar guías de contribución y reporte privado de fallos. |
| FH-02 | M0 | Validar Tauri 2 y Leptos en dispositivos físicos | FH-01 | Probar cámara, vinculación de prueba, almacén de claves y permisos de red local en Android e iOS. Documentar cómo recuperar la conexión si se deniega un permiso. |
| FH-03 | M0 | Probar la apertura de carpetas nativas | FH-01 | Abrir una carpeta de prueba con espacios y tildes en los tres sistemas desde una sesión de usuario. Devolver un error comprensible si falta la sesión gráfica o el administrador de archivos. |
| FH-04 | M1 | Definir el protocolo de solicitudes y resultados | FH-01 | Compartir tipos Rust, identificadores únicos, códigos de error y versión de protocolo. Cubrir mensajes incompletos, caducados y de versión incompatible con pruebas automatizadas. |
| FH-05 | M1 | Registrar carpetas y validar permisos | FH-03, FH-04 | Permitir elegir, renombrar y retirar carpetas desde la PC. Empezar sin permisos. Denegar identificadores desconocidos y cambios de destino entre registro y ejecución. |
| FH-06 | M1 | Integrar el panel con los adaptadores del sistema | FH-05 | Abrir una carpeta autorizada con la API de la plataforma y mostrar el resultado. La pausa y el bloqueo de sesión impiden la ejecución. Validar en los tres escritorios. |
| FH-07 | M2 | Vincular un dispositivo mediante QR | FH-02, FH-04 | Verificar identidad, caducidad de 60 segundos, uso único y aprobación en la PC. Confirmar que un segundo teléfono requiere aprobación propia y recibe permisos independientes. |
| FH-08 | M2 | Mantener el canal autenticado y revocable | FH-07 | Restaurar una sesión válida tras perder la red sin repetir órdenes y sin aceptar otro equipo por un cambio de IP. Cerrar la sesión inmediatamente al revocar el vínculo y anular las solicitudes pendientes. |
| FH-09 | M2 | Abrir una carpeta desde el móvil | FH-06, FH-08 | Mostrar el equipo seleccionado y únicamente sus accesos autorizados. Probar el botón sin proveedor de IA. Verificar en un equipo real que una solicitud duplicada produce una sola apertura y que una desconexión no deja acciones en cola. |
| FH-10 | M3 | Integrar Ollama en modo local | FH-04, FH-05 | Listar modelos, validar una propuesta de prueba y descartar respuestas fuera del contrato. Completar la prueba con Internet desconectado y comprobar que el texto no aparece en los registros. |
| FH-11 | M3 | Añadir LM Studio y la interfaz de proveedores | FH-10 | Cambiar de proveedor sin modificar los permisos ni reinstalar la app. Repetir las pruebas de contrato con dos modelos locales e indicar cuándo un modelo es incompatible. |
| FH-12 | M3 | Resolver órdenes escritas y confirmar el destino | FH-09, FH-10 | Mostrar la acción exacta, pedir aclaración cuando proceda y ejecutar solo tras confirmación válida. Probar cancelación, expiración, cambio de permisos, IA caída y respuesta fuera de plazo. |
| FH-13 | M4 | Ejecutar la matriz de compatibilidad | FH-11, FH-12 | Registrar resultados reales para las seis combinaciones móvil y escritorio con versiones y arquitectura. Medir tiempo de respuesta y consumo de memoria del agente por separado del modelo. |
| FH-14 | M4 | Revisar permisos y privacidad antes de la beta | FH-11, FH-12 | Verificar aislamiento entre teléfonos, revocación, pausa y rechazo de acciones fuera del catálogo. Comprobar que registros y mensajes de error omiten secretos, rutas y texto libre. |
| FH-15 | M4 | Generar paquetes de prueba por plataforma | FH-06, FH-09, FH-11, FH-12 | Automatizar compilación y pruebas en GitHub Actions por sistema y arquitectura. Probar instalación y desinstalación en equipos limpios. Mantener la firma fuera de solicitudes de cambio externas. |
| FH-16 | M5 | Publicar la primera versión estable del MVP | FH-13, FH-14, FH-15 | Documentar instalación, licencias, modelos compatibles, limitaciones y recuperación de vínculos. Verificar firmas, SHA-256 y guía de primera apertura antes de aprobar la publicación de v0.1.0. |

## 5. Ejecutables y distribución

Cada instalación necesita un paquete compatible con su sistema y procesador. El código fuente y el protocolo se comparten. La PC aloja el modelo y el agente. El teléfono solo instala la app de control.

| Destino inicial | Entrega prevista | Validación |
|---|---|---|
| Windows 11 x64 | Instalador `.exe` | Probar instalación por usuario y apertura en el Explorador. Firmar para distribución. |
| macOS Apple Silicon e Intel | `.dmg` con aplicación para cada arquitectura | Probar ambas arquitecturas, firma Developer ID y notarización para distribución directa. |
| Linux x64 | `.AppImage` y `.deb` | Empezar por Ubuntu con GNOME y probar KDE adicionalmente. Documentar distribuciones y versiones realmente verificadas. |
| Android ARM64 | `.apk` firmado para pruebas y `.aab` para Google Play | Probar cámara, permisos de red y almacenamiento de credenciales en un dispositivo físico. |
| iPhone ARM64 | Compilación firmada para TestFlight y después App Store | Preparar macOS con Xcode, inscripción en Apple Developer y perfiles de firma. |

**Automatización propuesta.** Ante cada solicitud de cambio, ejecutar formato, Clippy, pruebas de Cargo y validación del contrato. Compilar paquetes de ensayo en entornos nativos de GitHub Actions. Al etiquetar una versión, construir desde el mismo commit, firmar en un entorno protegido y adjuntar los paquetes de escritorio junto con sus sumas SHA-256 al borrador de GitHub Releases. Verificar la instalación antes de publicar. Las tiendas móviles siguen sus propios procesos de entrega.

**Pruebas de salida.** Cruzar Android e iOS con Windows, macOS y Linux. Repetir las pruebas en las arquitecturas anunciadas. En cada combinación verificar vinculación, apertura por botón, texto con ambos proveedores, cancelación, pérdida de red y revocación. Registrar si se abrió la ventana en la PC. La mera aceptación de la petición por el sistema no prueba que el usuario la haya visto.

**Metas de rendimiento por validar.** Medir 50 solicitudes manuales por combinación y publicar la mediana y el percentil 95. Objetivo inicial de menos de un segundo en el percentil 95 desde el toque hasta la respuesta del agente en red local. Para IA, informar por separado el tiempo de carga en frío y el de interpretación con el modelo cargado, indicando modelo, cuantización, memoria y hardware. Medir el consumo en reposo del agente tras cinco minutos sin actividad. Son metas y procedimientos de prueba pendientes de medición.

## 6. Después de la primera versión

**Actualización del 29 de diciembre de 2026.** Las fases de la línea 0.2 son posteriores a los hitos M0–M5 del plan inicial.

- **v0.2 · Fase 2.** [Volumen y reproducción](MULTIMEDIA.md) disponibles en 0.2.0-alpha.1 con permisos por dispositivo.
- **v0.2 · Fase 3.** [FreeHands para ESP32 y objetos físicos](ESP32.md). La versión 0.2.0-alpha.2 incorpora firmware autónomo y un selector de dispositivos en Android. Faltan las pruebas físicas. Las tareas FH-17 a FH-22 cubren el control directo de objetos, la lectura de entradas, los permisos por objeto y las pruebas con la PC apagada.
- **Trabajo posterior.** Retomar el dictado local opcional después de la fase 3. Mantener en la hoja de ruta la apertura de aplicaciones preautorizadas, con permisos y pruebas independientes.
- **v0.3.** Ampliar el selector a varias computadoras vinculadas y permitir una conexión mediante una red privada del usuario. Probar el cambio de equipo con solicitudes pendientes.
- **v0.4.** Explorar secuencias breves de acciones con vista previa y capacidad de cancelar. Ampliar proveedores y arquitecturas según las pruebas de la comunidad.

## 7. Referencias de implementación

- [Tauri 2](https://v2.tauri.app/start/) y [configuración con Leptos](https://v2.tauri.app/start/frontend/leptos/).
- [Respuestas estructuradas de Ollama](https://docs.ollama.com/capabilities/structured-outputs), [configuración local](https://docs.ollama.com/faq) y [respuestas estructuradas de LM Studio](https://lmstudio.ai/docs/developer/openai-compat/structured-output).
- [OWASP sobre seguridad de agentes](https://cheatsheetseries.owasp.org/cheatsheets/AI_Agent_Security_Cheat_Sheet.html) y [autorización de solicitudes](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html).
- [Entornos de GitHub Actions](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), [distribución con Tauri](https://v2.tauri.app/distribute/), [firma en macOS](https://v2.tauri.app/distribute/sign/macos/) y [distribución mediante App Store](https://v2.tauri.app/distribute/app-store/).
