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
| `luz` | **Sigue la imagen:** el nuevo aparece primero por sus partes más claras |
| `neon` | **Sigue la imagen:** los contornos del nuevo se encienden como neón y luego se rellena |
| `zoom` | El viejo se acerca y se desvanece; el nuevo se asienta desde un poco más grande |
| `deslizar` | El nuevo entra por la derecha y el viejo se corre detrás, sin rebote |
| `arena` | El viejo se vuelve arena que cae por columnas y deja ver el nuevo |
| `duna` | El viento barre la arena de izquierda a derecha en ondas de duna |
| `reloj` | Reloj de arena: el nuevo se llena desde abajo mientras cae un chorro |
| `acuarela` | Manchas de agua que se corren y dejan el color del nuevo, con borde oscuro |
| `carboncillo` | Trazos de carbón tapan el viejo y se borran sobre el nuevo |
| `pincel` | Un pincel de tinta recorre la pantalla en zigzag |
| `recortes` | Fotos del nuevo con marco blanco caen girando sobre la mesa |
| `arcade` | El viejo se apaga como un televisor de tubo y el nuevo enciende pixelado |
| `polaroid` | El nuevo se revela como una foto instantánea |
| `espiral` | Barrido en espiral desde el centro |
| `gota` | Una gota cae en un punto al azar y su onda trae el nuevo |
| `rasgado` | El viejo se rasga en dos por un borde irregular |
| `circulo` | El nuevo se abre en un círculo de borde suave desde el centro |
| `azar` | Uno distinto cada vez, sin repetir el anterior (por defecto) |
| `ninguna` | Cambio directo |

Los dos que **siguen la imagen** (`luz`, `neon`) miran el fondo nuevo para decidir por dónde
entra: claridad o contornos. Cada cambio se ve distinto según el fondo.

De 44 se pasó a 36 (diciembre de 2026, a pedido de Luis): se quitaron `estrellas`, `cuadros`,
`caleidoscopio`, `arcoiris`, `cartas`, `lamas`, `corazon`, `burbujas` y `telon`, y se añadió
`circulo` (idea del «Circle» de sarthakaksh/windhawk-wallpaper-adaptive-widgets, MIT; código
propio). Si la configuración guardada nombra uno que ya no existe, se usa `azar`.

## Duración y curva

Por defecto 550 ms (antes 1100). Los de varias fases (`polvo`, `boceto`, `tinta`, `fuego`, `arena`,
`duna`, `reloj`, `acuarela`, `carboncillo`, `pincel`, `recortes`, `polaroid`) duran un 40 % más. La
curva es `OutCubic`: el cambio se nota desde el primer cuadro y frena suave al final (antes
`InOutSine`, que tardaba en arrancar). La foto del fondo de antes se saca a los 32 ms (antes 50) y,
si el nuevo no avisa, se destapa a los 2 s (antes 4).

Se eligen en Plasma: clic derecho en el escritorio → «Configurar escritorio y fondo…» → fondo
«Wallux» → «Transición» y «Duración» (por defecto 550 ms). Quedan en las claves `Transicion` y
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
  - Si no avisa en 2 s, se destapa igual.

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
