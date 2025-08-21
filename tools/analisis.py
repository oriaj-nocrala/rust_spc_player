import os
import re
import toml
import argparse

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

def analizar_archivos_rust(archivos_a_analizar, directorio_base_src):
    """Analiza archivos .rs para extraer visibilidad, rango de líneas y llamadas a funciones con su línea."""
    declaraciones = {
        'funciones': [], 'structs': [], 'enums': [], 'traits': [], 'impls': [], 'macros': [], 'mods': []
    }
    
    # Para agrupar funciones bajo sus impls
    impls_con_funciones = {}
    current_impl_name = None
    current_impl_line_end = 0
    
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

    if not archivos_a_analizar: # Si no se especifican archivos, recorrer todo el directorio
        for root, _, files in os.walk(directorio_base_src):
            for file in files:
                if file.endswith('.rs'):
                    archivos_a_analizar.append(os.path.join(root, file))
    
    for ruta_completa in archivos_a_analizar:
        if not ruta_completa.endswith('.rs'):
            continue

        ruta_relativa = os.path.relpath(ruta_completa, directorio_base_src)
        try:
            with open(ruta_completa, 'r', errors='ignore') as f:
                lines = f.readlines()
        except FileNotFoundError:
            print(f"Advertencia: Archivo no encontrado: {ruta_completa}")
            continue
        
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

                    if key == 'impls':
                        current_impl_name = nombre
                        current_impl_line_end = linea_fin
                        impls_con_funciones[nombre] = {
                            'nombre': nombre,
                            'visibilidad': visibilidad,
                            'archivo': ruta_relativa,
                            'linea_inicio': linea_inicio,
                            'linea_fin': linea_fin,
                            'funciones': [] # Lista para almacenar funciones de este impl
                        }
                    elif key == 'funciones':
                        if current_impl_name and i < current_impl_line_end:
                            # La función pertenece al impl actual
                            impls_con_funciones[current_impl_name]['funciones'].append({
                                'nombre': nombre,
                                'visibilidad': visibilidad,
                                'archivo': ruta_relativa,
                                'linea_inicio': linea_inicio,
                                'linea_fin': linea_fin,
                                'llamadas': llamadas
                            })
                        else:
                            # Función independiente
                            declaraciones[key].append({
                                'nombre': nombre,
                                'visibilidad': visibilidad,
                                'archivo': ruta_relativa,
                                'linea_inicio': linea_inicio,
                                'linea_fin': linea_fin,
                                'llamadas': llamadas
                            })
                        
                    else:
                        declaraciones[key].append({
                            'nombre': nombre,
                            'visibilidad': visibilidad,
                            'archivo': ruta_relativa,
                            'linea_inicio': linea_inicio,
                            'linea_fin': linea_fin,
                            'llamadas': llamadas
                        })
                    
                    # No saltar si es un impl o mod, ya que pueden contener otras declaraciones
                    if key not in ['impls', 'mods']:
                        i = linea_fin - 1
                    break
            i += 1

    # Después del bucle, añadir los impls recolectados con sus funciones a declaraciones
    declaraciones['impls'] = list(impls_con_funciones.values())

    for key in declaraciones:
        if key != 'impls': # Ordenar otras categorías como antes
            declaraciones[key] = sorted(declaraciones[key], key=lambda x: x['nombre'])
        else: # Ordenar impls por nombre
            declaraciones[key] = sorted(declaraciones[key], key=lambda x: x['nombre'])
            # También ordenar funciones dentro de cada impl
            for impl_data in declaraciones[key]:
                impl_data['funciones'] = sorted(impl_data['funciones'], key=lambda x: x['nombre'])

    return declaraciones

def generar_informe(info_cargo, info_rust, include_project_summary=True):
    """Genera un informe en formato Markdown con la información analizada."""
    informe = ""
    if include_project_summary:
        informe += f"# Resumen del Proyecto: {info_cargo.get('proyecto', 'N/A')}\n\n"
        informe += f"- **Versión**: `{info_cargo.get('version', 'N/A')}`\n"
        informe += f"- **Edición**: `{info_cargo.get('edicion', 'N/A')}`\n"
        
        informe += "\n## Dependencias\n\n"
        if info_cargo.get('dependencias'):
            for dep in info_cargo['dependencias']:
                informe += f"- `{dep}`\n"
        else:
            informe += "- Ninguna\n"
        informe += "\n"
        
    informe += "## Estructura del Código (src)\n"
    
    processed_structs = set()

    # Manejar impls y sus funciones, y los structs asociados
    if info_rust.get('impls'):
        informe += "\n### Impls y Structs Asociados\n\n"
        for impl_item in info_rust['impls']:
            prefijo_visibilidad = 'pub ' if impl_item['visibilidad'] == 'pub' else ''
            rango = f"`{impl_item['archivo']}:{impl_item['linea_inicio']}-{impl_item['linea_fin']}`"
            informe += f"- `{prefijo_visibilidad}impl {impl_item['nombre']}` {rango}\n"
            
            # Buscar el struct asociado
            found_struct = None
            for struct_item in info_rust.get('structs', []):
                if struct_item['nombre'] == impl_item['nombre']:
                    found_struct = struct_item
                    break
            
            if found_struct:
                struct_visibilidad = 'pub ' if found_struct['visibilidad'] == 'pub' else ''
                struct_rango = f"`{found_struct['archivo']}:{found_struct['linea_inicio']}-{found_struct['linea_fin']}`"
                informe += f"  - `{struct_visibilidad}struct {found_struct['nombre']}` {struct_rango}\n"
                processed_structs.add(found_struct['nombre'])

            if impl_item.get('funciones'):
                for func_item in impl_item['funciones']:
                    func_visibilidad = 'pub ' if func_item['visibilidad'] == 'pub' else ''
                    func_rango = f"`{func_item['archivo']}:{func_item['linea_inicio']}-{func_item['linea_fin']}`"
                    informe += f"  - `{func_visibilidad}fn {func_item['nombre']}` {func_rango}\n"
                    if func_item.get('llamadas'):
                        llamadas_str = ", ".join([f"`{c['nombre']}` (l:{c['linea']})" for c in func_item['llamadas']])
                        informe += f"    - **Llamadas**: {llamadas_str}\n"

    # Manejar structs no asociados a impls
    remaining_structs = [s for s in info_rust.get('structs', []) if s['nombre'] not in processed_structs]
    if remaining_structs:
        informe += "\n### Otros Structs\n\n"
        for item in remaining_structs:
            prefijo_visibilidad = 'pub ' if item['visibilidad'] == 'pub' else ''
            rango = f"`{item['archivo']}:{item['linea_inicio']}-{item['linea_fin']}`"
            informe += f"- `{prefijo_visibilidad}{item['nombre']}` {rango}\n"
            if item.get('llamadas'):
                llamadas_str = ", ".join([f"`{c['nombre']}` (l:{c['linea']})" for c in item['llamadas']])
                informe += f"  - **Llamadas**: {llamadas_str}\n"

    # Manejar otras categorías (excluyendo funciones y structs, ya que ahora están anidadas o manejadas)
    for key, items in info_rust.items():
        if key not in ['impls', 'funciones', 'structs'] and items: 
            informe += f"\n### {key.capitalize()}\n\n"
            for item in items:
                prefijo_visibilidad = 'pub ' if item['visibilidad'] == 'pub' else ''
                rango = f"`{item['archivo']}:{item['linea_inicio']}-{item['linea_fin']}`"
                informe += f"- `{prefijo_visibilidad}{item['nombre']}` {rango}\n"
                if item.get('llamadas'):
                    llamadas_str = ", ".join([f"`{c['nombre']}` (l:{c['linea']})" for c in item['llamadas']])
                    informe += f"  - **Llamadas**: {llamadas_str}"
    return informe

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Analiza un proyecto Rust o archivos Rust específicos.")
    parser.add_argument('--file', '-f', nargs='*', help='Ruta(s) a archivo(s) Rust específico(s) a analizar. Si no se especifica, se analiza todo el directorio src.')
    args = parser.parse_args()

    ruta_base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    ruta_cargo_toml = os.path.join(ruta_base, 'Cargo.toml')
    directorio_src = os.path.join(ruta_base, 'src')
    
    info_cargo = analizar_cargo_toml(ruta_cargo_toml)
    
    archivos_a_analizar = []
    if args.file:
        for f_path in args.file:
            # Asegurarse de que la ruta del archivo sea absoluta
            if not os.path.isabs(f_path):
                f_path = os.path.join(ruta_base, f_path)
            archivos_a_analizar.append(f_path)
        include_summary = False
    else:
        include_summary = True

    info_rust = analizar_archivos_rust(archivos_a_analizar, directorio_src)
    
    informe = generar_informe(info_cargo, info_rust, include_project_summary=include_summary)
    
    print(informe)

