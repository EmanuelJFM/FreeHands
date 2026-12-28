# FreeHands · 0.1.0-beta.1

Abre una carpeta de tu computadora desde el celular. Toca un acceso directo o escribe «Abre Descargas» y comprueba el destino antes de confirmar. La PC ejecuta el modelo local y conserva las rutas. Cada teléfono tiene sus propios permisos.

**Beta técnica para redes privadas de confianza.** El agente arranca en pausa. La instalación no activa un servicio permanente. Las acciones se limitan a mostrar carpetas ya registradas en el explorador del equipo. Lee [las limitaciones y medidas de seguridad](SECURITY.md) antes de vincular dispositivos y revisa [qué se ha probado](docs/VALIDACION.md).

## Primera conexión

1. Ejecuta el agente de tu sistema en la cuenta que usas a diario. Mantén abierta la terminal mientras uses FreeHands. Se abrirá el panel web privado. Si el navegador no se abre, copia la dirección que empieza por `http://127.0.0.1:47370/#` de la terminal al navegador de esa PC.
2. En **Carpetas disponibles**, usa **Usar Descargas** o escribe un alias y una ruta local absoluta. Pulsa **Agregar**, después **Activar** y **Probar**. Verifica visualmente que se abra la carpeta. Para la primera prueba puedes crear una carpeta vacía.
3. Conecta ambos dispositivos a la misma red privada. En la PC pulsa **Vincular teléfono**. En Android abre la aplicación, pulsa **Escanear QR** y usa el código de la PC. También puedes pegar el enlace de la invitación en la aplicación. La invitación vence en 60 segundos.
4. Pulsa **Solicitar acceso** en el móvil. Compara los seis dígitos y aprueba en la PC solo si coinciden. Marca **Descargas** debajo del teléfono autorizado. Inicialmente los teléfonos no tienen acceso a ninguna carpeta.
5. Toca **Descargas** en el teléfono. Comprueba el resultado en la PC. La respuesta «Solicitud enviada» significa que se inició el programa de apertura. El agente no observa la pantalla.
6. Para usar órdenes escritas, configura el modelo siguiendo el apartado siguiente. Para cortar el acceso, pulsa **Pausar**, **Revocar** o cierra el agente con Ctrl+C.

### Paquetes de prueba

| Plataforma | Uso y alcance |
|---|---|
| Windows 11 x64 | Ejecuta `FreeHands-windows-x64.exe` desde una terminal. Es un binario portátil sin firma comercial. |
| Linux x64 | Instala el paquete con `sudo apt install ./FreeHands-linux-x64.deb` y ejecuta `freehands` como usuario normal. Para AppImage, usa `chmod +x FreeHands-linux-x64.AppImage` y `./FreeHands-linux-x64.AppImage`. Requiere glibc 2.39 o posterior, xdg-open y una sesión local X11 o Wayland verificable mediante loginctl. |
| macOS | Elige `FreeHands-macos-arm64` para Apple Silicon o `FreeHands-macos-x64` para Intel. Si hace falta, usa `chmod +x FreeHands-macos-arm64` y después `./FreeHands-macos-arm64` con el nombre correspondiente. Los dos binarios son experimentales, sin notarización. Si el sistema bloquea el archivo, compila desde el código revisado. |
| Android 8 o posterior | El APK de pruebas contiene la interfaz móvil y el lector de QR. Usa una clave temporal, por lo que actualizar a otra compilación puede requerir reinstalar y vincular de nuevo. Revoca el vínculo anterior en la PC. |
| iPhone | La opción actual de prueba es el cliente web en Safari o una compilación local de iOS con Xcode. No hay IPA firmado ni versión de TestFlight. |

**Cliente web.** Utiliza la cámara del teléfono para abrir el enlace HTTPS del QR en el navegador. El certificado local es autofirmado. Comprueba su huella con el valor de **Dirección y huella SHA-256** en la PC. Si el navegador no permite verificarlo, no continúes. Usa un cliente nativo o prueba en la misma PC. La versión web guarda la credencial en el navegador. No uses navegadores compartidos. Al volver, abre la misma dirección HTTPS sin la parte del enlace que empieza por `#`.

### Conecta tu IA local

El modelo se instala aparte. En Ollama usa un modelo descargado y activa el modo local mediante `OLLAMA_NO_CLOUD=1` al iniciar el servidor. La beta fue ensayada con Qwen 2.5 de 0,5B. Si tienes Ollama disponible, puedes preparar ese modelo con `ollama pull qwen2.5:0.5b`.

| Opción del panel | Servicio local esperado |
|---|---|
| Ollama | `127.0.0.1:11434` con las rutas de modelos y chat de Ollama |
| LM Studio | `127.0.0.1:1234/v1` con modelos y chat compatibles con OpenAI y salida JSON estructurada. También se probó con llama.cpp en este puerto. |

En **Inteligencia local**, selecciona el proveedor, pulsa **Buscar modelos** y luego **Probar y guardar**. Antes de guardar se comprueba que el modelo sepa resolver «Abre Descargas» con un catálogo de prueba. Si falla, prueba otro modelo compatible. El agente no instala modelos ni cambia la configuración del proveedor. Las conexiones a la IA se mantienen en la PC y los botones siguen funcionando sin ella.

### Si el teléfono no conecta

- Si la terminal muestra `127.0.0.1:47371`, reinicia el agente con `--ip` y la IPv4 privada de la PC, por ejemplo `freehands --ip 192.168.1.25`. La dirección de la PC debe pertenecer a la red del teléfono. Usa una red que permita comunicación entre sus clientes.
- Si el sistema solicita acceso de red, limítalo a la red privada. No abras el puerto en el router. La app móvil necesita el puerto TCP 47371 de la PC, nunca el del panel ni el de la IA.
- Si la IP de la PC cambia, vincula el teléfono otra vez y revoca el registro anterior. El certificado se genera de nuevo al cambiar la dirección.
- Si el agente vuelve a pausa, revisa que la sesión gráfica esté activa y desbloqueada. En Linux utiliza `loginctl show-session self -p Type -p Active -p LockedHint -p Remote`. Los equipos sin escritorio utilizable pueden probar el flujo con `freehands --demo`. Ese modo usa una configuración independiente y simula la apertura.
- Para restablecer todo, cierra el agente y aparta su carpeta de configuración. Se encuentra en `%APPDATA%\\FreeHands`, `~/Library/Application Support/FreeHands` o `$XDG_CONFIG_HOME/FreeHands` (habitualmente `~/.config/FreeHands`). Protege esos archivos como credenciales. No los agregues a Git.

## Compilar y probar

Usa Rust estable con Cargo. El agente incluye los recursos web en el ejecutable. Vuelve a compilar después de cambiar HTML, CSS o JavaScript.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo run --locked -- --demo
```

Las pruebas adicionales usan Python 3 en Linux, un directorio temporal y proveedores simulados. Cierra cualquier otra instancia que ocupe los puertos 47370, 47371, 11434 o 1234. La prueba de interfaz requiere Playwright y Chromium. Puedes indicar su ruta con `CHROMIUM`.

```sh
cargo build --locked
LONG_TEST=1 python3 tests/e2e.py
python3 tests/ui.py
python3 tests/latency.py
```

- **Linux**. Ejecuta `scripts/linux.sh` después de compilar en modo release. Requiere dpkg-deb. Si están definidas las rutas locales de APPIMAGETOOL y APPIMAGE_RUNTIME, genera también el AppImage.
- **Android**. En Linux con JDK 21, Android SDK Platform 35, Build Tools 35.0.0 y ANDROID_HOME, ejecuta `scripts/android.sh`. El script comprueba la descarga de ZXing y genera una clave temporal de prueba bajo target. Para distribuir bajo una identidad propia configura ANDROID_KEYSTORE y FH_STORE_PASS en un entorno privado, con una sola entrada y la misma clave para almacén y entrada.
- **iOS**. En macOS con Xcode y XcodeGen ejecuta `scripts/ios.sh`. Abre el proyecto generado en ios y configura un equipo de desarrollo y un identificador de aplicación propio para probar en un iPhone. El flujo de CI solo compila para simulador.
- **GitHub Actions**. El flujo de beta prueba y compila el agente, genera paquetes por plataforma y comprueba la compilación del cliente iOS. Una etiqueta que empiece por v prepara un borrador de versión preliminar si terminan los trabajos requeridos. Revisa artefactos, firma y resultados antes de publicar.

## Organización

El núcleo Rust usa Axum, Tokio, rustls y un catálogo cerrado de acciones. Los clientes móviles comparten HTML, CSS y JavaScript. Los adaptadores de Android e iOS usan Java y Swift para cámara, almacenamiento protegido y verificación del certificado. La comunicación utiliza solicitudes HTTPS y consultas de estado periódicas. La beta evita instalar un servidor web externo.

- [Plan inicial](docs/PLAN.md) y [resultado por fase](docs/VALIDACION.md).
- [Contribuir](CONTRIBUTING.md) y [seguridad](SECURITY.md).
- Código del proyecto bajo [MIT](LICENSE). El lector de Android usa ZXing Core 3.5.3 bajo [Apache 2.0](docs/ZXing-Apache-2.0.txt). Cada dependencia y modelo conserva su propia licencia.
