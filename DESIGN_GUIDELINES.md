# McClean — Lineamientos de Marca y UI/UX (macOS Native)

Este documento define las políticas, reglas y estándares de diseño visual e interacción para **McClean**. Toda pantalla, componente, texto e ícono debe cumplir estas reglas sin excepción.

---

## 1. Filosofía de Diseño

McClean es una utilidad técnica nativa para macOS, inspirada en el nivel de oficio de **Apple Human Interface Guidelines (macOS Sequoia)**, **Disk Utility**, **DaisyDisk**, **Linear** y **Transmit**.

- **Sobriedad industrial:** La interfaz es una herramienta de precisión, no un sitio promocional. El protagonismo pertenece a los datos del disco, las rutas y las acciones seguras.
- **Cero estética "AI-slop":**
  - **PROHIBIDO** usar magenta/fucsia neón (`#c026d3`), morados fluorescentes, cianes eléctricos ni gradientes "cyberpunk/glow".
  - **PROHIBIDO** usar fondos azul marino saturados (`#0d121d`, `#131a29`). Se usan neutros grafito reales (carbon/zinc de macOS Dark Mode).
  - **PROHIBIDO** mostrar badges técnicos internos en la UI (como `"GPUI"`, `"Rust"`, `"v0.2 Beta"` en el sidebar).
  - **PROHIBIDO** usar emojis decorativos en títulos, botones o estados vacíos.
  - **PROHIBIDO** texto relleno o explicaciones largas estilo marketing. El copy debe ser breve, técnico y claro.

---

## 2. Sistema de Color (Tokens Oficiales)

### Superficies (Neutros Grafito macOS)
| Token | Hex | Uso |
|---|---|---|
| `BG_SIDEBAR` | `#161618` | Barra lateral y barra superior compacta |
| `BG_CANVAS` | `#1C1C1F` | Lienzo principal de contenido |
| `BG_SURFACE` | `#232327` | Tarjetas, filas de lista y contenedores elevados |
| `BG_SURFACE_HOVER` | `#2A2A2F` | Estado hover en filas y tarjetas interactivas |
| `BG_CONTROL` | `#2E2E34` | Botones secundarios y controles neutros |
| `BG_CONTROL_HOVER` | `#383840` | Hover en botones secundarios |
| `BORDER_HAIRLINE` | `#2F2F35` | Bordes de `1px` sutiles (separadores y contornos) |

### Tipografía
| Token | Hex | Uso |
|---|---|---|
| `TEXT_PRIMARY` | `#F5F5F7` | Títulos, valores numéricos y nombres de archivos |
| `TEXT_SECONDARY` | `#A1A1AA` | Subtítulos, descripciones y navegación inactiva |
| `TEXT_TERTIARY` | `#71717A` | Rutas de disco, PIDs, etiquetas de sección y metadatos |

### Acento y Semántica (Uso Estricto)
| Token | Hex | Uso exclusivo |
|---|---|---|
| `ACCENT_PRIMARY` | `#0A84FF` | Acción principal de la vista (máximo 1 botón primario por pantalla) y selección activa |
| `ACCENT_PRIMARY_HOVER` | `#2E96FF` | Hover de acción principal |
| `SEMANTIC_SAFE` | `#30D158` | Estado saludable, elementos seguros de limpiar (`Seguro`) |
| `SEMANTIC_WARN` | `#FF9F0A` | Elementos que requieren revisión (`Revisar`), actualizaciones disponibles |
| `SEMANTIC_DANGER` | `#FF453A` | Acciones destructivas (`Limpiar`, `Papelera`, `Terminar`, `Vaciar`) |

> **Regla de contención cromática:** Los colores saturados en tarjetas de categoría o gráficas de disco deben usar tonos sobrios calibrados para modo oscuro, nunca neones. En una fila de lista, los botones destructivos usan fondo sutil (`#3A1B1D` con texto `#FF6961`), reservando el rojo sólido solo para acciones críticas confirmadas.

---

## 3. Tipografía y Jerarquía

- **Fuente del sistema macOS** (San Francisco vía `font-kit` de GPUI).
- **Escala fija:**
  - Título de vista: `20px` (`text_xl`), `Semibold`, `TEXT_PRIMARY`.
  - Subtítulo de vista: `12px` (`text_xs`), `Regular`, `TEXT_SECONDARY`.
  - Métrica destacada (KPI): `22px` (`text_2xl`), `Semibold`, `TEXT_PRIMARY`.
  - Nombre de elemento / fila: `13px` (`text_sm`), `Medium`, `TEXT_PRIMARY`.
  - Metadato / ruta / botón: `12px` (`text_xs`), `TEXT_TERTIARY` o `TEXT_SECONDARY`.
- **Unidades de almacenamiento:** Siempre en **base 10 decimal** (`KB`, `MB`, `GB`, `TB` = `1000^n`), coincidiendo con **Ajustes del Sistema > Almacenamiento** de macOS.

---

## 4. Espaciado, Radios y Densidad

- **Retícula base:** múltiplos de `4px` (`4`, `8`, `12`, `16`, `20`, `24`).
- **Radios de borde consistentes:**
  - Controles pequeños / badges / botones de fila: `6px` (`rounded_md`).
  - Tarjetas y filas de lista: `8px` (`rounded_lg`).
  - Contenedores principales (Hero / Resumen de volumen): `10px` (`rounded_xl`).
- **Regla de truncamiento y overflow:** Toda columna de texto dentro de una fila `flex` debe llevar `.flex_1().min_w_0().overflow_hidden()` para garantizar que rutas largas jamás empujen botones fuera de la pantalla.

---

## 5. Comportamiento Nativo de Ventana (macOS HIG)

1. **Barra de título integrada (38px):**
   - Transparente (`appears_transparent: true`) con semáforos posicionados en `(14px, 14px)`.
   - **Doble clic en la barra de título:** Ejecuta `window.zoom_window()` para expandir la ventana llenando el área disponible de la pantalla (sin entrar a Pantalla Completa) y restaurarla a su tamaño anterior al volver a dar doble clic.
2. **Barra de menú nativa completa:**
   - Menús `McClean`, `Archivo`, `Edición`, `Vista` y `Window` (registrado con `NSApplication.setWindowsMenu_` para habilitar el menú nativo **Mover y cambiar tamaño** de macOS).
   - Atajos estándar: `⌘Q`, `⌘H`, `⌥⌘H`, `⌘W`, `⌘M`, `⌃⌘F`, `⌘\`, `⌘R`, `⇧⌘R`, `⇧⌘⌫`, `⌘1`–`⌘0`.
3. **Adaptabilidad a cualquier geometría (tiling y redimensionado):**
   - Tamaño mínimo `460×360` para permitir acoplamiento lateral, vertical, superior/inferior y en cuartos.
   - Ancho `< 820px`: colapso automático del sidebar a barra superior compacta con botón `☰` y pestañas desplazables (respetando el margen de `82px` de los semáforos).
   - Alto `< 520px`: compactación automática del monitor de sistema del sidebar a una sola línea.

---

## 6. Identidad del Ícono de la Aplicación

- **Formato:** Squircle estilo macOS con volumen sutil, iluminación superior realista y acabado de aluminio/titanio anodizado oscuro (`#1A1B1E` a `#26282C`).
- **Símbolo:** Dial/anillo de almacenamiento mecanizado en aluminio cepillado con un único arco de precisión en azul sistema macOS (`#0A84FF`).
- **Sin clichés:** Prohibidos los íconos de escoba, bote de basura genérico, texto dentro del ícono o resplandores neón.

---

## 7. Checklist de Auditoría antes de cada Release

- [ ] Ningún color fuera de `gui/src/theme.rs` (cero neones `#c026d3` ni fondos azulados `#0d121d`/`#131a29`).
- [ ] Cero badges técnicos internos (`GPUI`, `Beta`, etc.) y cero emojis decorativos.
- [ ] Doble clic en la barra de título expande y restaura la ventana correctamente (`zoom_window`).
- [ ] Todos los menús nativos y atajos responden sin error.
- [ ] La ventana renderiza sin recortes ni solapamientos en `460×700` (vertical), `720×800` (mitad lateral), `1200×400` (mitad horizontal) y `1440×900` (amplia).
- [ ] Ícono `.icns` multi-resolución (16px–1024px) incluido en `McClean.app/Contents/Resources/icon.icns`.
