import os
import re
import toml

def analizar_cargo_toml(ruta_cargo_toml):
    """Analiza el archivo Cargo.toml y extrae información clave."""
    try:
        with open(ruta_cargo_toml, 'r') as f:
            data = toml.load(f)
        
        resumen = {
            'proyecto': data.get('package', {}).get('name', 'N/A'),
            'version': data.get('package', {}).get('version', 'N/A'),
            'edicion': data.get('package', {}).get('edition', 'N/A'),
            'dependencias': list(data.get('dependencies', {}).keys())
        }
        return resumen
    except Exception as e:
        return {'error': f"Error al leer Cargo.toml: {e}"}

def analizar_archivos_rust(directorio_src):
    """Analiza archivos .rs en el directorio src y extrae declaraciones con su ubicación."""
    declaraciones = {
        'funciones': [],
        'structs': [],
        'enums': [],
        'traits': [],
        'impls': [],
        'macros': [],
        'mods': []
    }
    
    regex_map = {
        'funciones': re.compile(r'^\s*(?:pub\s+)?(?:async\s+)?fn\s+([a-zA-Z0-9_]+)'),
        'structs': re.compile(r'^\s*(?:pub\s+)?struct\s+([a-zA-Z0-9_]+)'),
        'enums': re.compile(r'^\s*(?:pub\s+)?enum\s+([a-zA-Z0-9_]+)'),
        'traits': re.compile(r'^\s*(?:pub\s+)?trait\s+([a-zA-Z0-9_]+)'),
        'impls': re.compile(r'^\s*impl\s+(?:<.*>)?\s*([a-zA-Z0-9_:]+)\s*(?:for\s+([a-zA-Z0-9_:]+))?'),
        'macros': re.compile(r'^\s*macro_rules!\s+([a-zA-Z0-9_]+)'),
        'mods': re.compile(r'^\s*(?:pub\s+)?mod\s+([a-zA-Z0-9_]+);?'),
    }

    for root, _, files in os.walk(directorio_src):
        for file in files:
            if file.endswith('.rs'):
                ruta_completa = os.path.join(root, file)
                ruta_relativa = os.path.relpath(ruta_completa, directorio_src)
                with open(ruta_completa, 'r', errors='ignore') as f:
                    for i, line in enumerate(f, 1):
                        for key, regex in regex_map.items():
                            match = regex.search(line)
                            if match:
                                nombre = ""
                                if key == 'impls':
                                    implementacion = match.group(1)
                                    para_struct = match.group(2)
                                    nombre = f"{implementacion} for {para_struct}" if para_struct else implementacion
                                else:
                                    nombre = match.group(1)
                                
                                declaraciones[key].append({
                                    'nombre': nombre,
                                    'archivo': ruta_relativa,
                                    'linea': i
                                })
                                break

    # Eliminar duplicados y ordenar
    for key in declaraciones:
        # Usamos un truco con diccionarios para eliminar duplicados basados en una tupla de sus valores
        items_unicos = list({(d['nombre'], d['archivo']): d for d in declaraciones[key]}.values())
        # Ordenamos la lista de diccionarios por nombre
        declaraciones[key] = sorted(items_unicos, key=lambda x: x['nombre'])
        
    return declaraciones

def generar_informe(info_cargo, info_rust):
    """Genera un informe de texto con la información analizada."""
    informe = f"--- Resumen del Proyecto: {info_cargo.get('proyecto', 'N/A')} ---\n\n"
    informe += f"Versión: {info_cargo.get('version', 'N/A')}\n"
    informe += f"Edición: {info_cargo.get('edicion', 'N/A')}\n"
    
    informe += "\n--- Dependencias ---\n"
    if info_cargo.get('dependencias'):
        for dep in info_cargo['dependencias']:
            informe += f"- {dep}\n"
    else:
        informe += "Ninguna\n"
        
    informe += "\n--- Estructura del Código (src) ---\n"
    for key, items in info_rust.items():
        if items:
            informe += f"\n{key.capitalize()}:\n"
            for item in items:
                informe += f"  - {item['nombre']} ({item['archivo']}:{item['linea']})\n"
    
    return informe

if __name__ == "__main__":
    ruta_base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    ruta_cargo_toml = os.path.join(ruta_base, 'Cargo.toml')
    directorio_src = os.path.join(ruta_base, 'src')
    
    info_cargo = analizar_cargo_toml(ruta_cargo_toml)
    info_rust = analizar_archivos_rust(directorio_src)
    
    informe = generar_informe(info_cargo, info_rust)
    
    print(informe)