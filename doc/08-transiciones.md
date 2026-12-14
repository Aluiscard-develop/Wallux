# Transiciones entre fondos

Al cambiar de fondo con el motor Wallux (`wallux motor wallux`), el fondo de Plasma «Wallux» no
salta de golpe: congela lo que se veía, carga el fondo nuevo debajo y, cuando ya pinta, lo destapa
con un efecto. Funciona igual para escenas, vídeos y webs, y vale para todo lo que cambie el fondo
(ventana, selector, rotador de playlists, `wallux poner`). Con el plugin de Wallpaper Engine
(`wallux motor plugin`) no hay transiciones: ese fondo no es nuestro.

Idea tomada de skwd-wall (sus «transiciones elegantes»); los efectos son propios, escritos desde
cero en GLSL para Qt Quick, no se copia código ni arte.

## Efectos

| Clave | Qué se ve |
|---|---|
| `fundido` | Fundido cruzado con un leve acercamiento |
| `prisma` | Abanico de esquirlas que sale del borde derecho; cada una gira y deja ver el nuevo, con filo de luz |
| `polvo` | El fondo viejo se deshace en granos que se lleva el viento |
| `boceto` | Una franja diagonal dibuja el nuevo a lápiz sobre papel y detrás se colorea |
| `grieta` | Un rayo parte la pantalla y la grieta se abre hacia los lados |
| `barrido` | Las filas se estiran como pintura corrida |
| `carta` | El nuevo nace como una carta en el centro y crece hasta llenar la pantalla |
| `estrellas` | Estrellas que crecen y giran desde el centro |
| `onda` | Un anillo de agua sale del centro |
| `persianas` | Lamas verticales que giran sobre su eje, de izquierda a derecha |
| `panal` | Celdas hexagonales que se voltean en ola desde un punto al azar |
| `pixeles` | El viejo se pixela en bloques grandes y el nuevo se afina |
| `remolino` | El viejo se retuerce hacia el centro y el nuevo sale desenroscándose |
| `cubo` | La pantalla gira como la cara de un cubo |
| `pagina` | El viejo se dobla como una hoja desde la esquina y deja ver su reverso |
| `tinta` | Manchas de tinta que se extienden |
| `fuego` | El viejo se quema con un borde de brasas |
| `glitch` | Bloques corridos y canales de color separados |
| `diafragma` | Un diafragma de cámara de seis láminas se cierra y se abre |
| `lluvia` | Gotas que caen y dejan ver el nuevo a través del agua |
| `cuadros` | El viejo se parte en cuadros que giran y se van |
| `caleidoscopio` | La imagen se pliega en un caleidoscopio que gira |
| `luz` | **Sigue la imagen:** el nuevo aparece primero por sus partes más claras |
| `neon` | **Sigue la imagen:** los contornos del nuevo se encienden como neón y luego se rellena |
| `arcoiris` | **Sigue la imagen:** el nuevo llega color por color, por el círculo de matices |
| `zoom` | El viejo se acerca borroso y el nuevo llega desde lejos |
| `deslizar` | El nuevo entra por la derecha con un rebote |
| `cartas` | Una rejilla de cartas que se voltean en diagonal, como las del selector |
| `arena` | El viejo se vuelve arena que cae por columnas y deja ver el nuevo |
| `duna` | El viento barre la arena de izquierda a derecha en ondas de duna |
| `reloj` | Reloj de arena: el nuevo se llena desde abajo mientras cae un chorro |
| `acuarela` | Manchas de agua que se corren y dejan el color del nuevo, con borde oscuro |
| `carboncillo` | Trazos de carbón tapan el viejo y se borran sobre el nuevo |
| `pincel` | Un pincel de tinta recorre la pantalla en zigzag |
| `recortes` | Fotos del nuevo con marco blanco caen girando sobre la mesa |
| `lamas` | Lamas horizontales que giran en 3D |
| `corazon` | Un corazón de papel recortado crece desde el centro |
| `arcade` | El viejo se apaga como un televisor de tubo y el nuevo enciende pixelado |
| `polaroid` | El nuevo se revela como una foto instantánea |
| `espiral` | Barrido en espiral desde el centro |
| `gota` | Una gota cae en un punto al azar y su onda trae el nuevo |
| `burbujas` | Burbujas que suben y crecen hasta juntarse |
| `rasgado` | El viejo se rasga en dos por un borde irregular |
| `telon` | Un telón rojo con pliegues se abre desde el centro |
| `azar` | Uno distinto cada vez, sin repetir el anterior (por defecto) |
| `ninguna` | Cambio directo |

Los tres que **siguen la imagen** (`luz`, `neon`, `arcoiris`) miran el fondo nuevo para decidir
por dónde entra: claridad, contornos o color. Cada cambio se ve distinto según el fondo.

Se eligen en Plasma: clic derecho en el escritorio → «Configurar escritorio y fondo…» → fondo
«Wallux» → «Transición» y «Duración» (por defecto 1100 ms). Quedan en las claves `Transicion` y
`DuracionTransicion` del fondo (`contents/config/main.xml`).

## Cómo funciona

- `ui/Transicion.qml`: `congelar()` saca una foto (`ShaderEffectSource` sin `live`) de lo que se
  ve; `empezar()` anima `progreso` de 0 a 1 en un `ShaderEffect` que mezcla la foto con el fondo
  nuevo en vivo. Fuera de una transición no hay capas ni shader: el coste en reposo es cero.
- `shaders/transicion.frag` (fuente) → `contents/shaders/transicion.frag.qsb` (compilado con
  `qsb --qt6`, va en el repositorio para que instalar no pida qt6-shadertools). Un solo shader con
  todos los efectos; el efecto es un uniforme.
- `ui/main.qml` espera a que el fondo nuevo avise con la señal `listo()` antes de destapar:
  - Escena: wallux-render pone `NodeId` a 0 al quitar la escena vieja y anota el nodo nuevo cuando
    ya tiene su primer cuadro. Ese paso por 0 también arregla un fallo: `PipeWire` reusa los
    números de nodo, así que la escena nueva podía salir con el mismo número y el fondo se quedaba
    conectado a un nodo muerto (pantalla negra o congelada).
  - Vídeo: `MediaPlayer` en `BufferedMedia`.
  - Web: fin de la carga de la página.
  - Si no avisa en 4 s, se destapa igual.

## Probar sin Plasma

`empaquetado/plasma/prueba/probar-transiciones.py` pinta cada efecto con dos imágenes y guarda
10 cuadros por efecto (necesita PySide6 con PySide6-Addons y OpenGL; en un servidor, con Xvfb):

```
QSG_RHI_BACKEND=opengl xvfb-run -a python3 empaquetado/plasma/prueba/probar-transiciones.py a.png b.png /tmp/sal
```

Probado así (Mesa llvmpipe, Qt 6.12) los 28 primeros efectos (los 16 nuevos, de `arena` a `telon`, con `cuadros-fijos.py`), y el flujo completo de `main.qml` con
dobles de `org.kde.plasma.plasmoid` y `org.kde.pipewire`: vídeo → vídeo, y escena → escena con el
mismo número de nodo. Falta verlo en Plasma real (RTX 2060 Super).

Para comparar efectos cuadro a cuadro sin depender del reloj, `cuadros-fijos.py` pinta el shader con
el avance fijo (10 %, 25 % … 85 %):

```
QSG_RHI_BACKEND=opengl xvfb-run -a python3 empaquetado/plasma/prueba/cuadros-fijos.py a.png b.png /tmp/sal 9,10,11
```
