// ESP-IDF adapter for ESP32-DevKitC V4. All policy and protocol handling lives in Rust.
#include "driver/gpio.h"
#include "esp_event.h"
#include "esp_https_server.h"
#include "esp_netif.h"
#include "esp_partition.h"
#include "esp_system.h"
#include "esp_timer.h"
#include "esp_wifi.h"
#include "freertos/FreeRTOS.h"
#include "freertos/semphr.h"
#include "nvs.h"
#include "nvs_flash.h"
#include <stdint.h>
#include <string.h>

#define LIGHT GPIO_NUM_25
#define INPUT GPIO_NUM_26
#define SETUP GPIO_NUM_27

extern void *fh_init(const uint8_t *, const uint8_t *, size_t);
extern void fh_step(void *, uint64_t, const uint8_t *);
extern int fh_call(void *, uint64_t, const uint8_t *, const uint8_t *, size_t, uint8_t *, size_t);

typedef struct {
    uint8_t magic[4], uid[8], claim_hash[32], password[24];
    uint16_t cert_len, key_len;
    uint8_t cert[1024], key[512];
} identity_t;
_Static_assert(sizeof(identity_t) == 1608, "identity layout");
static identity_t unit;
static SemaphoreHandle_t lock;
static nvs_handle_t settings;
static esp_netif_t *sta;
static void *board;
static bool configured, ap_running;
static uint64_t ap_until;
static uint8_t data[3072];
static uint64_t seconds(void) { return esp_timer_get_time() / 1000000; }

bool fh_input(void) { return !gpio_get_level(INPUT); }
bool fh_output(bool on) { return gpio_set_level(LIGHT, on) == ESP_OK; }

static bool save(const char *key, const void *p, size_t n) {
    return nvs_set_blob(settings, key, p, n) == ESP_OK && nvs_commit(settings) == ESP_OK;
}
bool fh_save(const uint8_t *p, size_t n) { return n <= sizeof data && save("users", p, n); }
size_t fh_address(char *out) {
    esp_netif_ip_info_t info;
    if (!esp_netif_is_netif_up(sta) || esp_netif_get_ip_info(sta, &info) != ESP_OK || !info.ip.addr)
        return 0;
    return snprintf(out, 16, IPSTR, IP2STR(&info.ip));
}
static bool connect_wifi(const wifi_config_t *cfg) {
    esp_wifi_disconnect();
    wifi_config_t copy = *cfg;
    return esp_wifi_set_config(WIFI_IF_STA, &copy) == ESP_OK && esp_wifi_connect() == ESP_OK;
}
bool fh_wifi(const uint8_t *ssid, size_t n, const uint8_t *pass, size_t m) {
    if (n > 32 || m > 63)
        return false;
    wifi_config_t cfg = {0};
    memcpy(cfg.sta.ssid, ssid, n);
    memcpy(cfg.sta.password, pass, m);
    cfg.sta.threshold.authmode = WIFI_AUTH_WPA2_PSK;
    if (!save("wifi", &cfg, sizeof cfg))
        return false;
    configured = true;
    ap_until = seconds() + 120;
    return connect_wifi(&cfg);
}

static esp_err_t api(httpd_req_t *r) {
    char auth[72];
    // HTTP server has one worker. No board lock is held during network I/O.
    static uint8_t body[896], out[2048];
    if (httpd_req_get_hdr_value_str(r, "Authorization", auth, sizeof auth) != ESP_OK ||
        strlen(auth) != 71 || memcmp(auth, "Bearer ", 7)) {
        return httpd_resp_send_err(r, HTTPD_403_FORBIDDEN, "Acceso denegado");
    }
    if (!r->content_len || r->content_len > sizeof body)
        return httpd_resp_send_err(r, HTTPD_400_BAD_REQUEST, "Solicitud inválida");
    size_t n = 0;
    while (n < r->content_len) {
        int got = httpd_req_recv(r, (char *)body + n, r->content_len - n);
        if (got <= 0)
            return ESP_FAIL;
        n += got;
    }
    xSemaphoreTake(lock, portMAX_DELAY);
    int result = fh_call(board, seconds(), (uint8_t *)auth + 7, body, n, out, sizeof out);
    xSemaphoreGive(lock);
    memset(body, 0, n);
    httpd_resp_set_hdr(r, "Cache-Control", "no-store");
    httpd_resp_set_hdr(r, "X-FreeHands-Protocol", "1");
    if (result < 0) {
        httpd_resp_set_status(r, result == -403   ? "403 Forbidden"
                                 : result == -409 ? "409 Conflict"
                                 : result == -400 ? "400 Bad Request"
                                                  : "503 Service Unavailable");
        return httpd_resp_sendstr(r, result == -403   ? "Acceso denegado"
                                     : result == -409 ? "Actualiza el estado antes de continuar"
                                                      : "Solicitud no aplicada");
    }
    httpd_resp_set_type(r, "application/json");
    return httpd_resp_send(r, (char *)out, result);
}

static void setup_ap(void) {
    ap_until = seconds() + 120;
    if (ap_running)
        return;
    wifi_config_t ap = {0};
    snprintf((char *)ap.ap.ssid, sizeof ap.ap.ssid, "FreeHands-%02x%02x%02x", unit.uid[0],
             unit.uid[1], unit.uid[2]);
    memcpy(ap.ap.password, unit.password, sizeof unit.password);
    ap.ap.authmode = WIFI_AUTH_WPA2_PSK;
    ap.ap.max_connection = 3;
    ap.ap.channel = 1;
    // Configure credentials while stopped, before the AP can advertise.
    ESP_ERROR_CHECK(esp_wifi_stop());
    ESP_ERROR_CHECK(esp_wifi_set_mode(WIFI_MODE_APSTA));
    ESP_ERROR_CHECK(esp_wifi_set_config(WIFI_IF_AP, &ap));
    ESP_ERROR_CHECK(esp_wifi_start());
    if (configured) esp_wifi_connect();
    ap_running = true;
}

void app_main(void) {
    ESP_ERROR_CHECK(gpio_set_level(LIGHT, 0));
    ESP_ERROR_CHECK(gpio_set_direction(LIGHT, GPIO_MODE_OUTPUT));
    gpio_config_t inputs = {.pin_bit_mask = (1ULL << INPUT) | (1ULL << SETUP),
                            .mode = GPIO_MODE_INPUT,
                            .pull_up_en = GPIO_PULLUP_ENABLE};
    ESP_ERROR_CHECK(gpio_config(&inputs));
    const esp_partition_t *part =
        esp_partition_find_first(ESP_PARTITION_TYPE_DATA, 0x40, "identity");
    if (!part || esp_partition_read(part, 0, &unit, sizeof unit) != ESP_OK ||
        memcmp(unit.magic, "FHO1", 4) || !unit.cert_len || !unit.key_len ||
        unit.cert_len > sizeof unit.cert || unit.key_len > sizeof unit.key) {
        printf("FreeHands: falta la identidad de la placa. Usa prepare.py.\n");
        return;
    }
    ESP_ERROR_CHECK(nvs_flash_init());
    ESP_ERROR_CHECK(nvs_open("fh", NVS_READWRITE, &settings));
    size_t n = sizeof data;
    esp_err_t result = nvs_get_blob(settings, "users", data, &n);
    if (result == ESP_ERR_NVS_NOT_FOUND)
        n = 0;
    else
        ESP_ERROR_CHECK(result);
    board = fh_init(unit.uid, data, n);
    lock = xSemaphoreCreateMutex();
    if (!board || !lock)
        return;
    ESP_ERROR_CHECK(esp_netif_init());
    ESP_ERROR_CHECK(esp_event_loop_create_default());
    sta = esp_netif_create_default_wifi_sta();
    esp_netif_create_default_wifi_ap();
    wifi_init_config_t init = WIFI_INIT_CONFIG_DEFAULT();
    ESP_ERROR_CHECK(esp_wifi_init(&init));
    ESP_ERROR_CHECK(esp_wifi_set_storage(WIFI_STORAGE_RAM));
    ESP_ERROR_CHECK(esp_wifi_set_mode(WIFI_MODE_STA));
    ESP_ERROR_CHECK(esp_wifi_start());
    wifi_config_t cfg = {0};
    size_t size = sizeof cfg;
    configured = nvs_get_blob(settings, "wifi", &cfg, &size) == ESP_OK && size == sizeof cfg;
    if (configured)
        connect_wifi(&cfg);
    httpd_ssl_config_t server = HTTPD_SSL_CONFIG_DEFAULT();
    server.port_secure = 47371;
    server.servercert = unit.cert;
    server.servercert_len = unit.cert_len;
    server.prvtkey_pem = unit.key;
    server.prvtkey_len = unit.key_len;
    server.httpd.stack_size = 24576;
    server.httpd.max_open_sockets = 2;
    httpd_handle_t handle = NULL;
    ESP_ERROR_CHECK(httpd_ssl_start(&handle, &server));
    httpd_uri_t endpoint = {.uri = "/api", .method = HTTP_POST, .handler = api};
    ESP_ERROR_CHECK(httpd_register_uri_handler(handle, &endpoint));

    uint64_t retry = seconds() + 15;
    int ticks = 0;
    bool owned = n > 0;
    while (true) {
        vTaskDelay(pdMS_TO_TICKS(100));
        ticks = gpio_get_level(SETUP) ? 0 : ticks + 1;
        xSemaphoreTake(lock, portMAX_DELAY);
        if (ticks >= 100) {
            fh_output(false);
            ESP_ERROR_CHECK(nvs_erase_all(settings));
            ESP_ERROR_CHECK(nvs_commit(settings));
            esp_restart();
        }
        if (ticks == 20)
            setup_ap();
        uint64_t now = seconds();
        fh_step(board, now, ticks == 20 ? unit.claim_hash : NULL);
        if (!owned) {
            size_t bytes = 0;
            owned = nvs_get_blob(settings, "users", NULL, &bytes) == ESP_OK && bytes > 0;
        }
        if (ap_running && now >= ap_until && (configured || !owned)) {
            ESP_ERROR_CHECK(esp_wifi_set_mode(WIFI_MODE_STA));
            ap_running = false;
        }
        if (configured && now >= retry) {
            char address[16];
            if (!fh_address(address))
                esp_wifi_connect();
            retry = now + 15;
        }
        xSemaphoreGive(lock);
    }
}
