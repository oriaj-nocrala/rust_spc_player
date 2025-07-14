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
    """Analiza archivos .rs para extraer visibilidad, rango de líneas y llamadas a funciones con su línea."""
    declaraciones = {
        'funciones': [], 'structs': [], 'enums': [], 'traits': [], 'impls': [], 'macros': [], 'mods': []
    }
    
    regex_map = {
        'funciones': re.compile(r'^\s*(pub\s+)?(?:async\s+)?fn\s+([a-zA-Z0-9_]+)'),
        'structs': re.compile(r'^\s*(pub\s+)?struct\s+([a-zA-Z0-9_]+)'),
        'enums': re.compile(r'^\s*(pub\s+)?enum\s+([a-zA-Z0-9_]+)'),
        'traits': re.compile(r'^\s*(pub\s+)?trait\s+([a-zA-Z0-9_]+)'),
        'impls': re.compile(r'^\s*impl\s+(?:<.*>)?\s*([a-zA-Z0-9_:]+)\s*(?:for\s+([a-zA-Z0-9_:]+))?'),
        'macros': re.compile(r'^\s*macro_rules!\s+([a-zA-Z0-9_]+)'),
        'mods': re.compile(r'^\s*(pub\s+)?mod\s+([a-zA-Z0-9_]+);?'),
    }
    
    regex_llamada = re.compile(r'\b([a-zA-Z0-9_]+)(?:::[a-zA-Z0-9_<>]+)?\s*\(')
    keywords_a_ignorar = {'if', 'for', 'while', 'match', 'let', 'Ok', 'Err', 'Some', 'None'}

    for root, _, files in os.walk(directorio_src):
        for file in files:
            if file.endswith('.rs'):
                ruta_completa = os.path.join(root, file)
                ruta_relativa = os.path.relpath(ruta_completa, directorio_src)
                with open(ruta_completa, 'r', errors='ignore') as f:
                    lines = f.readlines()
                
                i = 0
                while i < len(lines):
                    line = lines[i]
                    for key, regex in regex_map.items():
                        match = regex.search(line)
                        if match:
                            visibilidad = 'pub' if match.group(1) else 'priv'
                            nombre = match.group(2) if key != 'impls' else (f"{match.group(1)} for {match.group(2)}" if match.group(2) else match.group(1))
                            
                            linea_inicio = i + 1
                            linea_fin = linea_inicio
                            llamadas = []

                            # Encontrar el cuerpo del bloque (si existe)
                            if '{' in line or key in ['impls', 'traits']:
                                llaves_abiertas = line.count('{') - line.count('}')
                                j = i + 1
                                while j < len(lines) and llaves_abiertas > 0:
                                    llaves_abiertas += lines[j].count('{')
                                    llaves_abiertas -= lines[j].count('}')
                                    j += 1
                                linea_fin = j

                                # Analizar llamadas solo dentro de funciones
                                if key == 'funciones':
                                    for k in range(i, linea_fin):
                                        for llamada_match in regex_llamada.finditer(lines[k]):
                                            nombre_llamada = llamada_match.group(1)
                                            if nombre_llamada not in keywords_a_ignorar and nombre_llamada != nombre:
                                                llamadas.append({'nombre': nombre_llamada, 'linea': k + 1})
                            
                            # Eliminar duplicados y ordenar
                            items_unicos = list({(d['nombre'], d['linea']): d for d in llamadas}.values())
                            llamadas = sorted(items_unicos, key=lambda x: x['linea'])

                            declaraciones[key].append({
                                'nombre': nombre,
                                'visibilidad': visibilidad,
                                'archivo': ruta_relativa,
                                'linea_inicio': linea_inicio,
                                'linea_fin': linea_fin,
                                'llamadas': llamadas
                            })
                            i = linea_fin - 1
                            break
                    i += 1

    for key in declaraciones:
        declaraciones[key] = sorted(declaraciones[key], key=lambda x: x['nombre'])
        
    return declaraciones

def generar_informe(info_cargo, info_rust):
    """Genera un informe en formato Markdown con la información analizada."""
    informe = f"# Resumen del Proyecto: {info_cargo.get('proyecto', 'N/A')}\n\n"
    informe += f"- **Versión**: `{info_cargo.get('version', 'N/A')}`\n"
    informe += f"- **Edición**: `{info_cargo.get('edicion', 'N/A')}`\n"
    
    informe += "\n## Dependencias\n\n"
    if info_cargo.get('dependencias'):
        for dep in info_cargo['dependencias']:
            informe += f"- `{dep}`\n"
    else:
        informe += "- Ninguna\n"
        
    informe += "\n## Estructura del Código (src)\n"
    for key, items in info_rust.items():
        if items:
            informe += f"\n### {key.capitalize()}\n\n"
            for item in items:
                prefijo_visibilidad = 'pub ' if item['visibilidad'] == 'pub' else ''
                rango = f"`{item['archivo']}:{item['linea_inicio']}-{item['linea_fin']}`"
                informe += f"- `{prefijo_visibilidad}{item['nombre']}` {rango}\n"
                if item.get('llamadas'):
                    llamadas_str = ", ".join([f"`{c['nombre']}` (l:{c['linea']})" for c in item['llamadas']])
                    informe += f"  - **Llamadas**: {llamadas_str}\n"
    
    return informe

if __name__ == "__main__":
    ruta_base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    ruta_cargo_toml = os.path.join(ruta_base, 'Cargo.toml')
    directorio_src = os.path.join(ruta_base, 'src')
    
    info_cargo = analizar_cargo_toml(ruta_cargo_toml)
    info_rust = analizar_archivos_rust(directorio_src)
    
    informe = generar_informe(info_cargo, info_rust)
    
    print(informe)