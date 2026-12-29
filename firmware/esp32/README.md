# FreeHands para ESP32 · 0.2.0-alpha.2

Firmware de prueba para **ESP32 clásico, ESP32-DevKitC V4 con ESP32-WROOM y 4 MB de flash**. Funciona como destino independiente de la APK Android. El control diario utiliza la red local de la placa o la red privada del usuario. La carga inicial sí requiere un equipo con USB y Python.

**Estado experimental.** Se compiló para Xtensa y se probaron la lógica Rust y la interfaz mediante simulación. Faltan las pruebas en una placa y un teléfono físicos. Usa una placa de ensayo vacía y una red de pruebas. Esta imagen no activa el cifrado de flash ni el arranque seguro. Alguien con acceso físico podría extraer credenciales. No uses una contraseña Wi-Fi sensible.

## Material y conexiones

Usa un cable USB de datos y una placa sin otros usos. Haz el montaje con la placa desconectada. Este perfil solo contempla un LED indicador y pulsadores de baja tensión. No conectes tensión de red, cargas de potencia ni sistemas de seguridad.

| Conexión | Uso |
|---|---|
| GPIO25 → resistencia de 470 Ω → ánodo del LED. Cátodo → GND | Salida de prueba activa en alto, apagada al iniciar |
| GPIO26 → pulsador → GND | Entrada con resistencia interna de subida. Al pulsar se muestra «Activa» |
| GPIO27 → pulsador independiente → GND | Configuración y restablecimiento físico |

Comprueba las etiquetas en la [guía de la placa](https://docs.espressif.com/projects/esp-idf/en/v4.4.8/esp32/hw-reference/esp32/get-started-devkitc.html) y los [GPIO del ESP32](https://docs.espressif.com/projects/esp-idf/en/v5.4.2/esp32/api-reference/peripherals/gpio.html). Este binario no sirve para C3 ni S3.

## 1. Crear la identidad privada de una placa

Extrae el ZIP y abre una terminal en la carpeta que contiene los tres binarios, este archivo y `prepare.py`. Usa Python 3.11 o 3.12 en un entorno virtual. En Windows puedes sustituir `python` por `py`.

```sh
python -m pip install -r requirements.txt
python prepare.py mi-placa
```

Se creará una carpeta privada nueva. Guarda sus archivos fuera de Git y de ubicaciones compartidas. El script nunca necesita subir datos de la placa. Cada unidad requiere una carpeta diferente.

- `identity.private.bin` contiene la clave de la placa, su certificado y la configuración inicial.
- `setup.private.txt` contiene el nombre y la contraseña de la red temporal, además del enlace de propietario.
- `setup.private.png` contiene el QR del propietario. No lo uses para invitar a otras personas.

## 2. Cargar el firmware

**La escritura reemplaza el firmware y la tabla de particiones existentes.** Comprueba el puerto y el modelo de placa. El ejemplo usa COM5. En Linux y macOS usa el puerto de tu dispositivo, por ejemplo `/dev/ttyUSB0` o `/dev/cu.usbserial-…`. El comando corresponde a esptool 4.x, instalado en el paso anterior.

```sh
python -m esptool --chip esp32 --port COM5 flash_id
python -m esptool --chip esp32 --port COM5 write_flash --flash_mode dio --flash_size 4MB --flash_freq 40m 0x1000 bootloader.bin 0x8000 partition-table.bin 0x10000 freehands_esp32.bin 0x310000 mi-placa/identity.private.bin
```

No cargues la identidad de otra unidad. Para actualizar una placa de esta misma versión y distribución de particiones, conserva la identidad y los datos de usuario. El archivo de aplicación por sí solo no permite el primer arranque. No automatices el borrado de una placa existente.

## 3. Vincular un Android sin depender de una PC

1. Instala el APK de prueba. Si otra versión tiene una firma diferente, Android puede requerir desinstalarla. Esto borra los vínculos del teléfono. Revoca primero los permisos anteriores. La migración automática solo se puede probar cuando Android conserva los datos de la app.
2. Con la placa alimentada, mantén pulsado **GPIO27 durante dos segundos** y suelta. Se abre una ventana de 120 segundos. Conecta el celular a la red `FreeHands-xxxxxx` con la contraseña de tu archivo privado. Si Android avisa que no hay Internet, mantén esa conexión.
3. En FreeHands toca **Añadir**, escanea el QR privado o pega el enlace. El primer teléfono será el propietario. Si vence el plazo, vuelve a pulsar dos segundos.
4. Prueba **Encender**, **Apagar** y el pulsador de entrada. La app muestra el estado aplicado en la salida. Comprueba el LED visualmente. El firmware lo apaga tras 30 segundos sin comunicación del teléfono que lo activó.
5. En **Configurar nombres**, asigna un nombre a la placa y a sus objetos. El vínculo usa la identidad de la placa, incluso si cambias el nombre.

### Red privada opcional

- Para una sola placa puedes quedarte en su red propia. Tras un reinicio sin red configurada, vuelve a pulsar GPIO27 durante dos segundos para activarla. Si ya hay propietario, su vínculo sigue vigente.
- Para alternar entre varias placas y una PC, configura cada placa en la misma red privada de 2,4 GHz desde **Red Wi-Fi de la placa**. Espera a ver la IP local y anótala. La red de configuración se cerrará pasados dos minutos. Conecta Android a la misma red y usa **Conectar por la red local** o **Verificar nueva IP** si aparece sin conexión. La app volverá a verificar el certificado antes de guardar el cambio.
- Si cambia la IP, usa la indicada por tu router. Para corregir la red, pulsa GPIO27 dos segundos y vuelve a conectar a la red propia. Verifica la dirección `192.168.4.1` para ese vínculo. Evita redes de ensayo que también usen esa misma subred durante el alta.

### Otros teléfonos y recuperación

El propietario puede crear una invitación de un solo uso, válida 60 segundos, en **Acceso de teléfonos**. El invitado debe estar en la misma red y pegar el enlace en la app. Inicialmente no podrá controlar ni leer objetos. Verifica el nombre e identificador antes de otorgar lectura, control de luz o lectura de entrada. Se admiten un propietario y cuatro invitados.

Mantener GPIO27 durante **diez segundos** borra todos los vínculos y los datos de la red privada y reinicia la placa. La identidad de fábrica y el QR de propietario permanecen. Si se expusieron, retira la placa de la red, restablécela y carga una identidad nueva. Olvidar el vínculo local no revoca permisos en el dispositivo.

## Compilar desde el repositorio

La lógica, los permisos y el protocolo se implementan en Rust. El archivo `main/board.c` integra las interfaces de ESP-IDF de red, HTTPS, memoria, almacenamiento y GPIO. Con Rust estable, desde `firmware/esp32` puedes probar el núcleo sin hardware.

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --bin simulator
```

Para crear los binarios en Linux x86_64 instala rustup y ESP-IDF 5.4.2 para ESP32. El instalador de la herramienta Xtensa verifica los dos archivos descargados y crea un perfil independiente. Si ya dispones de ese compilador, omite el primer comando y usa `FH_TOOLCHAIN=esp ./build.sh` con el nombre de tu perfil.

```sh
./toolchain-linux.sh
. "$HOME/esp/esp-idf/export.sh"
./build.sh
```

El paquete se prepara en `dist/`. El simulador de entrada y salida estándar utiliza identidades de prueba y no inicia un servidor. Desde la raíz del repositorio, después de compilar el APK, ejecuta `python tests/objects_ui.py` con Playwright y Chromium. La prueba sustituye el puente nativo de Android y los periféricos. No sustituye la validación física de TLS, Wi-Fi, GPIO o Android Keystore.
