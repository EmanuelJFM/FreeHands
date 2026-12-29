# Fase 2 · Volumen y reproducción

FreeHands 0.2.0-alpha.1 agrega nueve acciones al agente Rust. Usa el panel privado de la PC para elegir qué puede hacer cada teléfono. No necesitas compartir carpetas ni instalar un modelo para probarlas.

## Prueba de cinco minutos

1. Abre un reproductor en la PC, elige una lista con varias pistas y comienza con un volumen bajo. También puedes ejecutar `freehands --demo` para simular el flujo sin tocar el audio.
2. Activa el agente y [vincula el celular](../README.md#primera-conexión-con-una-pc). En **Teléfonos** marca solo **Volumen y silencio**. Comprueba que aparezca el deslizador y que los botones de reproducción sigan ocultos.
3. Elige 20 % y toca **Fijar al 20 %**. El deslizador muestra el objetivo elegido, no una lectura del equipo. Subir y bajar cambian el nivel en cinco puntos. Silenciar y activar el sonido son acciones separadas.
4. Habilita **Reproducción y pistas**. Prueba reproducir, pausar y cambiar a la pista anterior o siguiente. Los botones actúan en el momento. Solo se procesa una orden multimedia a la vez.
5. Escribe «Pausa la música». Comprueba la propuesta y confírmala en menos de 30 segundos. Repite la prueba y retira el permiso antes de confirmar. La propuesta debe quedar invalidada. **Pausar** en la PC suspende el control remoto. Para pausar la música usa el control de reproducción del celular.

## Compatibilidad

| Equipo | Volumen y silencio | Reproducción |
|---|---|---|
| Windows x64 | Salida multimedia predeterminada de Core Audio | Sesión actual de los controles multimedia de Windows |
| macOS Intel y Apple Silicon | Salida del sistema que permita cambiar el volumen | Spotify o Música ya abiertos. Se elige Spotify si ambos están en ejecución. macOS puede solicitar permiso de Automatización. |
| Linux x64 | Se usa `/usr/bin/wpctl` si existe y en su ausencia `/usr/bin/pactl` | Se requiere `/usr/bin/playerctl` y un reproductor compatible con MPRIS. |

Si varios reproductores están abiertos, cierra los que no quieras controlar. Un reproductor puede ignorar una acción que no admita. FreeHands no recibe el título de la canción ni verifica lo que se oye en los altavoces.

## Texto e IA local

«Sube el volumen», «Pon el volumen al 40 %», «Silencia», «Activa el sonido», «Reanuda», «Pausa la música», «Siguiente pista» y «Pista anterior» funcionan sin inferencia. Otras expresiones se envían al proveedor configurado en la PC. Se omiten los alias de carpetas cuando se identifica una petición de audio y se excluyen órdenes multimedia ante una petición explícita de apertura. El agente valida el tipo, los parámetros y los permisos. Cancela cualquier propuesta que no corresponda a tu intención.

## Validación de esta versión

- Rust cubre límites, formatos, frases y lectura del volumen de PulseAudio. La prueba opcional `pulse_virtual_output` se probó con una salida virtual aislada llamada `FreeHandsTest`. Modifica el volumen de esa salida. No la ejecutes en tu sesión de uso diario.
- En Linux se comprobó el cambio de volumen y silencio con PulseAudio y se probaron las cuatro órdenes de playerctl con un reproductor MPRIS simulado.
- La suite de integración usa dos teléfonos simulados y proveedores de prueba. Comprueba permisos independientes, entradas inválidas, duplicados, confirmación, caducidad, pausa y revocación. La prueba de interfaz utiliza Chromium.
- Se probó la interpretación de frases en español con Qwen 2.5 de 0,5B Q4_K_M en llama.cpp y el agente en modo demo. El modelo puede equivocarse. Las propuestas por texto requieren confirmación.
- Falta validar el audio en equipos Windows y Mac, así como el uso en dispositivos móviles físicos. El APK tiene firma de prueba. Los binarios de macOS compilados desde Linux son experimentales y no están notarizados. No se incluye un IPA firmado.
