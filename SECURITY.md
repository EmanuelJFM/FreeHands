# Seguridad de FreeHands

## ESP32 experimental

Cada placa necesita una identidad generada localmente. No publiques la carpeta privada, el QR inicial, enlaces de invitación ni binarios personalizados. El alta de propietario requiere acceso físico, la red de la placa y el enlace privado. Un restablecimiento físico borra usuarios y red privada, pero conserva la identidad inicial. Si el enlace privado se filtra, sustituye la identidad y vuelve a vincular los teléfonos.

El firmware de laboratorio no habilita el cifrado de flash ni el arranque seguro. Protege el acceso físico y usa una red de ensayo. Limita la salida a un LED indicador de baja tensión. Revisa [las instrucciones de montaje y recuperación](firmware/esp32/README.md). No conectes cargas peligrosas ni expongas la placa a Internet.

## Escritorio

Utiliza una PC personal y una red privada de confianza. Arranca el agente en tu sesión de usuario. Mantén el panel y la terminal en privado. El acceso al panel equivale a administrar el agente. No publiques su enlace, el QR, la carpeta de configuración ni registros que contengan claves. No habilites reenvío de puertos ni una dirección pública.

- El panel escucha solo en 127.0.0.1:47370. Una clave aleatoria cambia al arrancar. El teléfono utiliza HTTPS en una IPv4 privada, puerto 47371. No necesita acceso al puerto de la IA.
- El QR contiene la dirección, la huella SHA-256 y un secreto de un solo uso válido durante 60 segundos. Una solicitud de vinculación requiere aprobación local en los siguientes 60 segundos. Comprueba el código de seis dígitos y la identidad física del teléfono.
- Cada teléfono crea una credencial aleatoria de 256 bits y el agente guarda su resumen. Android protege la credencial con Android Keystore. El código de iOS usa Keychain. La versión web usa almacenamiento local del navegador. Revoca el teléfono desde el panel si lo pierdes, si compartes su navegador o si se borra la aplicación.
- Las apps nativas comparan el certificado con la huella del QR. En el navegador, el certificado es autofirmado y no hay validación automática de la huella por la app. Si el navegador muestra un aviso y no puedes verificar el certificado con el panel, detente y usa un cliente nativo. No desactives las protecciones TLS del sistema.
- El modelo recibe la petición, los alias e identificadores de carpetas autorizadas y el catálogo de acciones permitidas. Puede equivocarse. Revisa la propuesta antes de confirmar. El agente admite abrir carpetas registradas, ajustar el volumen, silenciar, activar el sonido y controlar la reproducción. Los botones se ejecutan al tocarlos. Las propuestas por texto caducan a los 30 segundos. El agente nunca interpreta una orden de terminal enviada por el modelo o el teléfono.
- Los permisos de volumen y reproducción se conceden por separado en la PC. El volumen afecta a la salida predeterminada del sistema. Revocar permisos o pausar impide nuevas órdenes e invalida las confirmaciones pendientes. Una orden ya enviada al sistema puede completarse.
- El sistema vuelve a comprobar la identidad de la carpeta al ejecutar. Evita montajes externos y directorios modificables por terceros. Queda un intervalo entre comprobar la ruta y pasarla al explorador. Tras un reinicio revisa las rutas antes de activar el agente. No se protege frente a procesos maliciosos con acceso a la misma cuenta local.
- El bloqueo se comprueba según el sistema y puede depender del entorno de escritorio. Si Linux no informa una sesión gráfica activa y desbloqueada, el agente vuelve a pausa. Pausa manualmente antes de alejarte de la PC.
- El agente conserva en memoria hasta 50 eventos y 512 resultados recientes para deduplicar solicitudes. El historial muestra la acción multimedia y el porcentaje solicitado cuando corresponde. No conserva el texto original de las órdenes. El proveedor de IA puede tener su propia política de registros.
- Las solicitudes de inferencia expiran y los botones siguen disponibles si la IA está caída. Comprueba que el proveedor procese localmente el modelo escogido. Un servidor en localhost puede reenviar información si se lo configura así.

Para comunicar una incidencia, usa el canal privado de seguridad del repositorio cuando esté habilitado. No adjuntes datos personales ni credenciales en una incidencia pública.
