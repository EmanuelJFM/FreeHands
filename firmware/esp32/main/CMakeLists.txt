idf_component_register(SRCS board.c INCLUDE_DIRS "." PRIV_REQUIRES esp_https_server esp_wifi esp_event nvs_flash esp_driver_gpio esp_timer esp_partition)
add_prebuilt_library(fh_core "${CMAKE_CURRENT_LIST_DIR}/../target/xtensa-esp32-none-elf/release/libfreehands_objects.a")
target_link_libraries(${COMPONENT_LIB} PRIVATE fh_core)
