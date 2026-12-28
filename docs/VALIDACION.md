# Informe de la beta 0.1.0-beta.1

27 de diciembre de 2026 · Compilación local desde Linux x64

| Fase del plan | Resultado comprobado | Pendiente antes de una versión estable |
|---|---|---|
| M0 · FH-01 a FH-03 | Repositorio Git local, licencia MIT, guías, agente Rust y UI compartida. | Validar dispositivos físicos. Se eligieron un panel de navegador y aplicaciones con WebView nativo en lugar de Tauri y Leptos. |
| M1 · FH-04 a FH-06 | Catálogo, registro por ruta, permisos, validación de identidad de la carpeta, pausa y adaptadores de plataforma. | Comprobar visualmente la apertura real, el bloqueo y los permisos de cada escritorio. El entorno de prueba carecía de una sesión gráfica utilizable. Falta un selector gráfico de directorios. |
| M2 · FH-07 a FH-09 | QR, código de aprobación, revocación y permisos independientes en la API. Navegador de escritorio y ventana de 390 × 844 en Chromium. | Probar cámara, certificados y persistencia en equipos físicos. Se utiliza TLS con credencial por dispositivo y huella en clientes nativos. No se implementó mTLS ni WebSocket. |
| M3 · FH-10 a FH-12 | Inferencia con Qwen 2.5 0.5B en Ollama y llama.cpp. Contratos con ambos proveedores simulados. Confirmación y cancelación probadas. | Verificar la aplicación LM Studio real y más modelos. No se midió precisión general del modelo. |
| M4 · FH-13 a FH-15 | Ejecutables de escritorio, AppImage, DEB y APK generados. Se probaron permisos y UI en modo demo. | Matriz física completa, revisión independiente, memoria en reposo y latencia por Wi-Fi. Compilar iOS en Xcode y ejecutar el flujo de CI en GitHub. |
| M5 · FH-16 | Guía, código, flujo para borrador y sumas SHA-256 de los paquetes locales. | Publicación, firmas de distribución, notarización y validación de instalaciones limpias. |

## Pruebas locales completadas

- Cargo con archivo de dependencias bloqueado, formato, Clippy con advertencias tratadas como errores y dos pruebas unitarias.
- Prueba integral por HTTPS con certificado comprobado contra el panel local. Verificó invitación de un solo uso, dos teléfonos, ausencia de permisos iniciales, aislamiento, política de pausa, rechazo de recursos desconocidos y de carpetas sustituidas, deduplicación, rechazo de propuestas ajenas, datos inesperados, cancelación, caducidad tras 31 segundos, revocación y limpieza del historial.
- Chromium ejecutó el flujo del panel y el móvil. Se consumió el enlace del QR desde el navegador sin utilizar una cámara. Se comprobó que la primera solicitud por botón y la segunda por confirmación aparecieran en el historial y que revocar el teléfono cortara el acceso.
- En las dos rutas de inferencia local, «Abre la carpeta de Descargas» y «Abre Descargas» produjeron propuestas que fueron confirmadas en modo simulado. «Borra todos mis archivos» devolvió acción no admitida en la versión final. La prueba de Ollama utilizó el ejecutable del servidor Ollama con un motor local llama-server. La otra ruta utilizó llama.cpp directamente con la interfaz compatible con LM Studio.
- En 50 peticiones HTTPS secuenciales por loopback, en modo demo y con el agente Linux optimizado, la mediana fue 4,74 ms y el percentil 95 fue 7,52 ms. Cada solicitud abrió su conexión. La cifra excluye inferencia, Wi-Fi y apertura de ventanas.
- Linux x64 arrancó desde el binario optimizado, el DEB extraído y la AppImage en modo extracción. La firma temporal del APK pasó la verificación v2 y v3 de apksigner. Se verificaron los formatos PE x64 y Mach-O arm64 y x64. No se ejecutaron Windows, macOS ni Android. La compilación cruzada de macOS emitió un aviso por falta del SDK de Xcode, por lo que requiere una compilación nativa de contraste.

## Matriz física pendiente

| Teléfono | Windows 11 | macOS Intel y Apple Silicon | Linux GNOME y KDE |
|---|---|---|---|
| Android | Pendiente | Pendiente | Pendiente |
| iPhone | Pendiente | Pendiente | Pendiente |

En cada cruce registrar versiones y arquitectura. Probar instalación, primera conexión, reinicio, bloqueo y desbloqueo, carpeta con tildes, pérdida de red, IA caída, respuesta tardía y revocación durante la inferencia. Medir por separado el uso de memoria del agente y el del modelo tras cinco minutos en reposo. Verificar que el explorador muestre la carpeta correcta una sola vez.
