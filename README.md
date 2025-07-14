
# SPC - Reproductor y Analizador de Archivos SPC

Este proyecto es una herramienta de línea de comandos (CLI) escrita en Rust para analizar y, en el futuro, reproducir archivos de música de Super Nintendo (`.spc`).

## Características Actuales

*   Análisis de metadatos de archivos `.spc`.
*   Extracción de información de la cabecera y etiquetas ID666.
*   Estructura básica para un emulador del procesador de sonido S-SMP (SPC700).

## Requisitos

*   **Rust**: Necesitarás tener `rustc` y `cargo` instalados. Puedes obtenerlos desde [rustup.rs](https://rustup.rs/).

## Construcción

Para compilar el proyecto, simplemente clona el repositorio y usa `cargo`:

```bash
git clone <URL_DEL_REPOSITORIO>
cd spc
cargo build --release
```

El ejecutable se encontrará en `target/release/spc`.

## Uso

Actualmente, la herramienta puede analizar un archivo `.spc` y mostrar su información.

```bash
./target/release/spc info /ruta/a/tu/archivo.spc
```

## Herramientas de Desarrollo

Este repositorio incluye un script de análisis de código para facilitar el desarrollo y reducir el consumo de tokens al interactuar con asistentes de IA.

### Uso del Script de Análisis

El script `tools/analisis.py` genera un resumen de alto nivel de la estructura del código Rust.

1.  **Navega al directorio de herramientas**:
    ```bash
    cd tools
    ```

2.  **Crea un entorno virtual y activa las dependencias** (solo la primera vez):
    ```bash
    python3 -m venv venv
    source venv/bin/activate
    pip install -r requirements.txt
    ```

3.  **Ejecuta el script**:
    ```bash
    python analisis.py
    ```

Esto imprimirá en la consola un resumen de las dependencias, funciones, structs y otros elementos importantes del código fuente de Rust.
