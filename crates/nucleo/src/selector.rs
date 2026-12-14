//! Lo que el selector a pantalla completa recuerda (favoritos, fondos puestos hace poco, modo y
//! orden) y cómo arma la vista: filtrar por texto, tipo y favoritos, y ordenar.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::filtro::Filtro;
use crate::metadatos::{Familia, Forma, Metadatos};
use crate::we::{Biblioteca, Fondo, Tipo};
use crate::{Error, Resultado, escribir_atomico};

/// Cuántos fondos puestos se recuerdan para el orden «Usados hace poco».
pub const MAX_RECIENTES: usize = 100;

/// Cómo se muestran las tarjetas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modo {
    /// Tarjetas inclinadas en una fila, la elegida en grande.
    #[default]
    Carrusel,
    /// Varias filas de miniaturas.
    Rejilla,
    /// Una fila que se aleja hacia los lados: las de lejos, más chicas y detrás.
    Profundidad,
    /// Como una mano de cartas, giradas alrededor de un punto bajo la pantalla.
    Abanico,
    /// Un anillo que gira: las de atrás, chicas y oscuras.
    Rueda,
    /// Panal de hexágonos.
    Panal,
    /// Un mazo: las siguientes apiladas detrás, las anteriores se van.
    Pila,
    /// Mosaico de triángulos, uno hacia arriba y otro hacia abajo.
    Triangulos,
    /// Abanico de cuñas que nacen en el borde derecho; la elegida se abre a la izquierda (como
    /// «Slices» de skwd-wall).
    Rebanadas,
    /// Pared de miniaturas 16:9 sin huecos que llena la pantalla («Wall» de skwd-wall).
    Muro,
    /// Estantes: una fila por etiqueta; ↑ ↓ cambian de estante («Collection»).
    Coleccion,
    /// La elegida en grande se arma con granos que caen («Sandy»), con una tira debajo.
    Arena,
    /// Mosaico de rombos («Geometric» con diamantes).
    Diamantes,
}

impl Modo {
    pub const TODOS: [Modo; 13] = [
        Modo::Carrusel,
        Modo::Rejilla,
        Modo::Profundidad,
        Modo::Abanico,
        Modo::Rueda,
        Modo::Panal,
        Modo::Pila,
        Modo::Triangulos,
        Modo::Rebanadas,
        Modo::Muro,
        Modo::Coleccion,
        Modo::Arena,
        Modo::Diamantes,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Modo::Carrusel => "Carrusel",
            Modo::Rejilla => "Rejilla",
            Modo::Profundidad => "Profundidad",
            Modo::Abanico => "Abanico",
            Modo::Rueda => "Rueda",
            Modo::Panal => "Panal",
            Modo::Pila => "Pila",
            Modo::Triangulos => "Triángulos",
            Modo::Rebanadas => "Rebanadas",
            Modo::Muro => "Muro",
            Modo::Coleccion => "Colección",
            Modo::Arena => "Arena",
            Modo::Diamantes => "Diamantes",
        }
    }

    /// Filas y columnas: ↑ ↓ mueven una fila en vez de cambiar de lista.
    pub fn es_cuadricula(self) -> bool {
        matches!(
            self,
            Modo::Rejilla | Modo::Panal | Modo::Triangulos | Modo::Muro | Modo::Diamantes
        )
    }

    /// Posición en `TODOS`, que es el número que usa la interfaz.
    pub fn indice(self) -> usize {
        Self::TODOS.iter().position(|&m| m == self).unwrap_or(0)
    }

    /// Los que recorre la tecla M si no se eligieron otros en «Ajustes».
    pub const DE_FABRICA: [Modo; 5] = [
        Modo::Carrusel,
        Modo::Rejilla,
        Modo::Abanico,
        Modo::Rebanadas,
        Modo::Muro,
    ];

    /// El siguiente (`paso` > 0) o el anterior dentro de `lista`; si este no está en ella, el
    /// primero (o el último hacia atrás).
    #[must_use]
    pub fn mover_entre(self, lista: &[Modo], paso: i32) -> Self {
        match lista.iter().position(|&m| m == self) {
            Some(_) => mover_en(lista, &self, paso),
            None if paso < 0 => lista.last().copied().unwrap_or(self),
            None => lista.first().copied().unwrap_or(self),
        }
    }

    /// El siguiente (`paso` > 0) o el anterior, dando la vuelta.
    #[must_use]
    pub fn mover(self, paso: i32) -> Self {
        mover_en(&Self::TODOS, &self, paso)
    }
}

/// Curva de los modos en cuadrícula (como el modo «Geometric» de skwd-wall): cómo se desplazan
/// las columnas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Curva {
    #[default]
    Plana,
    /// Las del centro, más arriba.
    Arco,
    /// Ondas que suben y bajan.
    Cinta,
    /// Baja a la izquierda y sube a la derecha.
    Ese,
    /// Como un cilindro: las de los lados, más chicas.
    Cilindro,
}

impl Curva {
    pub const TODAS: [Curva; 5] = [
        Curva::Plana,
        Curva::Arco,
        Curva::Cinta,
        Curva::Ese,
        Curva::Cilindro,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Curva::Plana => "plana",
            Curva::Arco => "arco",
            Curva::Cinta => "cinta",
            Curva::Ese => "curva S",
            Curva::Cilindro => "cilindro",
        }
    }

    pub fn indice(self) -> usize {
        Self::TODAS.iter().position(|&c| c == self).unwrap_or(0)
    }

    #[must_use]
    pub fn mover(self, paso: i32) -> Self {
        mover_en(&Self::TODAS, &self, paso)
    }
}

/// Ordena los ids en estantes por su primera etiqueta (los estantes por nombre y los sin etiqueta
/// al final), respetando el orden de dentro. Devuelve los ids y, por estante, su nombre y dónde
/// empieza.
pub fn agrupar(ids: &[String], biblioteca: &Biblioteca) -> (Vec<String>, Vec<(String, usize)>) {
    let mut grupos: BTreeMap<(bool, String), (String, Vec<String>)> = BTreeMap::new();
    for id in ids {
        let etiqueta = biblioteca
            .por_id(id)
            .and_then(|f| f.etiquetas.first())
            .cloned();
        let clave = (
            etiqueta.is_none(),
            etiqueta
                .as_deref()
                .map(crate::filtro::normalizar)
                .unwrap_or_default(),
        );
        grupos
            .entry(clave)
            .or_insert_with(|| (etiqueta.unwrap_or_default(), Vec::new()))
            .1
            .push(id.clone());
    }
    let mut salida = Vec::with_capacity(ids.len());
    let mut estantes = Vec::with_capacity(grupos.len());
    for (nombre, miembros) in grupos.into_values() {
        estantes.push((nombre, salida.len()));
        salida.extend(miembros);
    }
    (salida, estantes)
}

/// Cómo llegan las tarjetas al abrir el selector, cambiar de modo o de lista.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Entrada {
    /// Una distinta cada vez.
    #[default]
    Azar,
    /// Suben un poco desde abajo.
    Subir,
    /// Caen desde arriba una tras otra.
    Cascada,
    /// Salen de un mazo en el centro, giradas, y se reparten.
    Barajar,
    /// Salen girando del centro en espiral.
    Espiral,
    /// Se reparten desde abajo como una mano de cartas.
    Repartir,
    /// Llegan desde delante, grandes y transparentes.
    Acercar,
}

impl Entrada {
    pub const TODAS: [Entrada; 7] = [
        Entrada::Azar,
        Entrada::Subir,
        Entrada::Cascada,
        Entrada::Barajar,
        Entrada::Espiral,
        Entrada::Repartir,
        Entrada::Acercar,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Entrada::Azar => "al azar",
            Entrada::Subir => "subir",
            Entrada::Cascada => "cascada",
            Entrada::Barajar => "barajar",
            Entrada::Espiral => "espiral",
            Entrada::Repartir => "repartir",
            Entrada::Acercar => "acercar",
        }
    }

    #[must_use]
    pub fn mover(self, paso: i32) -> Self {
        mover_en(&Self::TODAS, &self, paso)
    }

    /// La animación que toca ahora (`Azar` elige una distinta de `anterior`); número de 0 a 5
    /// para la interfaz, en el orden de `TODAS` sin `Azar`.
    pub fn elegir(self, anterior: Option<usize>, semilla: u64) -> usize {
        elegir_estilo(&Self::TODAS, self, anterior, semilla)
    }
}

/// Animación al poner el fondo elegido, antes de cerrar el selector. Por defecto ninguna: el
/// selector se cierra enseguida y se ve solo la transición del escritorio (motor Wallux), para no
/// encadenar dos animaciones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlPoner {
    #[default]
    Ninguna,
    Azar,
    /// La tarjeta crece hasta llenar la pantalla.
    Expandir,
    /// Un destello blanco y el fondo debajo.
    Destello,
    /// Dos mitades que se cierran desde los lados.
    Cortina,
    /// Un círculo que se abre desde el centro.
    Circulo,
    /// Tiras horizontales que se abren una tras otra.
    Persiana,
}

impl AlPoner {
    pub const TODAS: [AlPoner; 7] = [
        AlPoner::Ninguna,
        AlPoner::Azar,
        AlPoner::Expandir,
        AlPoner::Destello,
        AlPoner::Cortina,
        AlPoner::Circulo,
        AlPoner::Persiana,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            AlPoner::Ninguna => "ninguna (solo la del escritorio)",
            AlPoner::Azar => "al azar",
            AlPoner::Expandir => "expandir",
            AlPoner::Destello => "destello",
            AlPoner::Cortina => "cortina",
            AlPoner::Circulo => "círculo",
            AlPoner::Persiana => "persiana",
        }
    }

    #[must_use]
    pub fn mover(self, paso: i32) -> Self {
        mover_en(&Self::TODAS, &self, paso)
    }

    /// `None` si no hay animación; si no, como [`Entrada::elegir`]: número de 0 a 4 en el orden
    /// de `TODAS` sin `Ninguna` ni `Azar`.
    pub fn elegir(self, semilla: u64) -> Option<usize> {
        (self != AlPoner::Ninguna).then(|| elegir_estilo(&Self::TODAS[1..], self, None, semilla))
    }
}

/// El estilo fijo (su posición sin contar el primero, que es «al azar») o uno al azar distinto de
/// `anterior`.
fn elegir_estilo<T: Copy + PartialEq>(
    todos: &[T],
    elegido: T,
    anterior: Option<usize>,
    semilla: u64,
) -> usize {
    let n = todos.len() - 1;
    match todos.iter().position(|&t| t == elegido) {
        Some(i) if i > 0 => i - 1,
        _ => match anterior {
            Some(a) if a < n && n > 1 => {
                let salto = usize::try_from(semilla % (n as u64 - 1)).unwrap_or(0);
                (a + 1 + salto) % n
            }
            _ => usize::try_from(semilla % n as u64).unwrap_or(0),
        },
    }
}

/// En qué orden se ven los fondos de la lista.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orden {
    /// El de la lista: por título en la biblioteca, el de la playlist en una playlist.
    #[default]
    Lista,
    Nombre,
    /// Los instalados más recientemente primero.
    Instalados,
    /// Los puestos desde el selector más recientemente primero; luego el resto, por la lista.
    Recientes,
    /// Por el tono que domina la vista previa, como un arcoíris; los casi grises al final, de
    /// claro a oscuro (`tema::clave_color`).
    Color,
    /// Más píxeles primero; los de resolución desconocida al final.
    Resolucion,
    /// Más contraste de luz primero.
    Contraste,
    /// Más colorido primero.
    Colorido,
    /// Menos detalle primero.
    Minimalista,
    /// Los que más veces se han puesto desde Wallux primero.
    Aplicados,
}

impl Orden {
    pub const TODOS: [Orden; 10] = [
        Orden::Lista,
        Orden::Nombre,
        Orden::Instalados,
        Orden::Recientes,
        Orden::Color,
        Orden::Resolucion,
        Orden::Contraste,
        Orden::Colorido,
        Orden::Minimalista,
        Orden::Aplicados,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Orden::Lista => "el de la lista",
            Orden::Nombre => "nombre",
            Orden::Instalados => "recién instalados",
            Orden::Recientes => "usados hace poco",
            Orden::Color => "color",
            Orden::Resolucion => "mayor resolución",
            Orden::Contraste => "contraste",
            Orden::Colorido => "colorido",
            Orden::Minimalista => "minimalista",
            Orden::Aplicados => "más usados",
        }
    }

    /// Si necesita las medidas de cada fondo ([`Metadatos`]).
    pub fn usa_metadatos(self) -> bool {
        matches!(
            self,
            Orden::Color
                | Orden::Resolucion
                | Orden::Contraste
                | Orden::Colorido
                | Orden::Minimalista
        )
    }

    #[must_use]
    pub fn mover(self, paso: i32) -> Self {
        mover_en(&Self::TODOS, &self, paso)
    }
}

fn mover_en<T: Clone + PartialEq>(todos: &[T], actual: &T, paso: i32) -> T {
    let n = i64::try_from(todos.len()).unwrap_or(1);
    let i = todos.iter().position(|t| t == actual).unwrap_or(0);
    let nuevo = (i64::try_from(i).unwrap_or(0) + i64::from(paso)).rem_euclid(n);
    todos[usize::try_from(nuevo).unwrap_or(0)].clone()
}

/// Filtro de tipo que recorre Tab: todos, y luego cada tipo.
pub fn mover_tipo(actual: Option<Tipo>, paso: i32) -> Option<Tipo> {
    let opciones: Vec<Option<Tipo>> = std::iter::once(None)
        .chain(Tipo::TODOS.iter().copied().map(Some))
        .collect();
    mover_en(&opciones, &actual, paso)
}

/// Lo que el selector guarda entre usos, en `selector.toml` de la configuración de Wallux.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preferencias {
    #[serde(default)]
    pub modo: Modo,
    #[serde(default)]
    pub orden: Orden,
    #[serde(default)]
    pub favoritos: BTreeSet<String>,
    /// El más reciente primero, sin repetidos.
    #[serde(default)]
    pub recientes: Vec<String>,
    #[serde(default)]
    pub entrada: Entrada,
    #[serde(default)]
    pub al_poner: AlPoner,
    /// Cuánto deja ver el escritorio la ventana y el selector, en % (0 = opacos). La comparten las
    /// dos: también se lee de aquí al abrir la ventana.
    #[serde(default)]
    pub transparencia: u8,
    /// Veces que se ha puesto cada fondo desde Wallux.
    #[serde(default)]
    pub veces: BTreeMap<String, u32>,
    /// Perfiles de biblioteca: qué carpetas y etiquetas se esconden.
    #[serde(default, rename = "perfil")]
    pub perfiles: Vec<Perfil>,
    /// Nombre del perfil en uso (`None` = todo).
    #[serde(default)]
    pub perfil_activo: Option<String>,
    /// No mostrar las insignias de tipo (IMG, VID, WE, WEB) en las tarjetas.
    #[serde(default)]
    pub sin_insignias: bool,
    /// Curva de los modos en cuadrícula.
    #[serde(default)]
    pub curva: Curva,
    /// No animar las tarjetas de la ventana al dejar el ratón encima.
    #[serde(default)]
    pub sin_previa_al_pasar: bool,
    /// Dónde y de qué tamaño se dibuja el selector.
    #[serde(default)]
    pub disposicion: Disposicion,
    /// Modos que recorre la tecla M, en el orden de [`Modo::TODOS`]. Vacío = [`Modo::DE_FABRICA`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modos: Vec<Modo>,
    /// Teclas cambiadas (acción → tecla); ver [`crate::teclas`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub teclas: BTreeMap<String, String>,
}

/// Cómo se organiza el selector en pantalla (idea de skwd-wall): tamaño de las tarjetas, altura
/// del centro, la barra de lista y filtros arriba o abajo, y si se ve la ayuda de teclas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Disposicion {
    /// Tamaño de las tarjetas, en % (60–140).
    pub tamano: u8,
    /// Altura del centro de las tarjetas, en % del alto de la pantalla (25–65).
    pub altura: u8,
    pub barra_abajo: bool,
    pub sin_ayuda: bool,
}

impl Default for Disposicion {
    fn default() -> Self {
        Self {
            tamano: 100,
            altura: 45,
            barra_abajo: false,
            sin_ayuda: false,
        }
    }
}

impl Disposicion {
    pub const TAMANO: (u8, u8) = (60, 140);
    pub const ALTURA: (u8, u8) = (25, 65);

    /// Con los valores dentro de sus márgenes.
    #[must_use]
    pub fn acotada(self) -> Self {
        Self {
            tamano: self.tamano.clamp(Self::TAMANO.0, Self::TAMANO.1),
            altura: self.altura.clamp(Self::ALTURA.0, Self::ALTURA.1),
            ..self
        }
    }
}

/// Un perfil de biblioteca (como los de skwd-wall): esconde fondos de ciertas carpetas o con
/// ciertas etiquetas en el selector y la ventana. No cambia playlists ni rotación.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Perfil {
    pub nombre: String,
    /// Carpetas (y lo que cuelga de ellas) que no se muestran.
    #[serde(default)]
    pub ocultar_carpetas: BTreeSet<PathBuf>,
    /// Etiquetas cuyos fondos no se muestran (sin distinguir mayúsculas ni tildes).
    #[serde(default)]
    pub ocultar_etiquetas: BTreeSet<String>,
}

impl Perfil {
    pub fn muestra(&self, fondo: &Fondo) -> bool {
        !self
            .ocultar_carpetas
            .iter()
            .any(|c| fondo.carpeta.starts_with(c))
            && !fondo.etiquetas.iter().any(|e| {
                let e = crate::filtro::normalizar(e);
                self.ocultar_etiquetas
                    .iter()
                    .any(|o| crate::filtro::normalizar(o) == e)
            })
    }
}

/// Tope de [`Preferencias::transparencia`]: más allá el texto deja de leerse sobre el fondo.
pub const MAX_TRANSPARENCIA: u8 = 80;

impl Preferencias {
    /// Lee el archivo; si no existe, valores por defecto.
    pub fn leer(ruta: &Path) -> Resultado<Self> {
        match std::fs::read_to_string(ruta) {
            Ok(texto) => toml::from_str(&texto)
                .map_err(|e| Error::usuario(format!("{} no es válido: {e}", ruta.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::io(ruta, &e)),
        }
    }

    pub fn guardar(&self, ruta: &Path) -> Resultado<()> {
        let texto = toml::to_string_pretty(self).map_err(|e| {
            Error::sistema(format!(
                "no se pudieron escribir los ajustes del selector: {e}"
            ))
        })?;
        escribir_atomico(ruta, texto.as_bytes())
    }

    /// La opacidad del fondo de la ventana y del selector (1 = opaco), con el tope aplicado.
    #[must_use]
    pub fn opacidad(&self) -> f32 {
        1.0 - f32::from(self.transparencia.min(MAX_TRANSPARENCIA)) / 100.0
    }

    /// Los modos que recorre la tecla M.
    pub fn modos_en_uso(&self) -> Vec<Modo> {
        if self.modos.is_empty() {
            Modo::DE_FABRICA.to_vec()
        } else {
            self.modos.clone()
        }
    }

    /// Añade o quita un modo de los que recorre M (siempre queda al menos uno). Devuelve si
    /// cambió algo.
    pub fn alternar_modo(&mut self, modo: Modo, usar: bool) -> bool {
        let mut modos = self.modos_en_uso();
        let esta = modos.contains(&modo);
        if usar == esta || (!usar && modos.len() == 1) {
            return false;
        }
        if usar {
            modos.push(modo);
        } else {
            modos.retain(|&m| m != modo);
        }
        modos.sort_by_key(|m| m.indice());
        self.modos = if modos == Modo::DE_FABRICA {
            Vec::new()
        } else {
            modos
        };
        true
    }

    /// Marca o desmarca un favorito. Devuelve si quedó marcado.
    pub fn alternar_favorito(&mut self, id: &str) -> bool {
        if self.favoritos.remove(id) {
            false
        } else {
            self.favoritos.insert(id.to_owned());
            true
        }
    }

    pub fn es_favorito(&self, id: &str) -> bool {
        self.favoritos.contains(id)
    }

    /// Anota un fondo recién puesto al principio de los recientes y le suma una vez.
    pub fn anotar_reciente(&mut self, id: &str) {
        self.recientes.retain(|r| r != id);
        self.recientes.insert(0, id.to_owned());
        self.recientes.truncate(MAX_RECIENTES);
        let veces = self.veces.entry(id.to_owned()).or_default();
        *veces = veces.saturating_add(1);
    }

    pub fn veces(&self, id: &str) -> u32 {
        self.veces.get(id).copied().unwrap_or(0)
    }

    /// El perfil en uso, si existe.
    pub fn perfil(&self) -> Option<&Perfil> {
        let nombre = self.perfil_activo.as_deref()?;
        self.perfiles.iter().find(|p| p.nombre == nombre)
    }

    /// Crea (o reemplaza, si ya hay uno con ese nombre) un perfil.
    pub fn guardar_perfil(&mut self, perfil: Perfil) -> Resultado<()> {
        let nombre = perfil.nombre.trim();
        if nombre.is_empty() {
            return Err(Error::usuario("el perfil necesita un nombre"));
        }
        let perfil = Perfil {
            nombre: nombre.to_owned(),
            ..perfil
        };
        match self.perfiles.iter_mut().find(|p| p.nombre == perfil.nombre) {
            Some(p) => *p = perfil,
            None => self.perfiles.push(perfil),
        }
        Ok(())
    }

    /// Borra un perfil; si era el activo, vuelve a «todo».
    pub fn borrar_perfil(&mut self, nombre: &str) -> bool {
        let antes = self.perfiles.len();
        self.perfiles.retain(|p| p.nombre != nombre);
        if self.perfil_activo.as_deref() == Some(nombre) {
            self.perfil_activo = None;
        }
        antes != self.perfiles.len()
    }

    /// Pasa al perfil siguiente (`paso` > 0) o anterior; «todo» va entre el último y el primero.
    pub fn cambiar_perfil(&mut self, paso: i32) {
        let opciones: Vec<Option<String>> = std::iter::once(None)
            .chain(self.perfiles.iter().map(|p| Some(p.nombre.clone())))
            .collect();
        let actual = self.perfil().map(|p| p.nombre.clone());
        self.perfil_activo = mover_en(&opciones, &actual, paso);
    }
}

/// Qué se ve de la lista: búsqueda, tipo, solo favoritos y orden.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vista {
    /// Como en [`Filtro::texto`]: título, id o etiquetas; `-palabra` excluye; admite condiciones
    /// de metadatos ([`crate::filtro::Condicion`]).
    pub texto: String,
    pub tipo: Option<Tipo>,
    pub solo_favoritos: bool,
    pub orden: Orden,
    pub forma: Option<Forma>,
    pub familia: Option<Familia>,
    /// Solo los fondos de esta carpeta (Workshop, proyectos propios, incluidos o agregados).
    pub carpeta: Option<PathBuf>,
    /// Etiquetas elegidas en la nube: todas (`todas_las_etiquetas`) o cualquiera.
    pub etiquetas: Vec<String>,
    pub todas_las_etiquetas: bool,
    /// El perfil de biblioteca en uso.
    pub perfil: Option<Perfil>,
}

impl Vista {
    /// Los ids de `ids` que pasan el filtro, en el orden pedido. `instalado` da la fecha de
    /// instalación de un fondo (se inyecta para que el núcleo no lea metadatos por su cuenta).
    pub fn aplicar(
        &self,
        ids: &[String],
        biblioteca: &Biblioteca,
        preferencias: &Preferencias,
        instalado: impl Fn(&Fondo) -> Option<SystemTime>,
    ) -> Vec<String> {
        self.aplicar_con(ids, biblioteca, preferencias, instalado, |_| None)
    }

    /// Como `aplicar`, con las medidas de cada fondo para los órdenes y filtros que las usan
    /// (color, resolución, forma…); los que no las tienen van al final o no pasan.
    pub fn aplicar_con(
        &self,
        ids: &[String],
        biblioteca: &Biblioteca,
        preferencias: &Preferencias,
        instalado: impl Fn(&Fondo) -> Option<SystemTime>,
        medidas: impl Fn(&Fondo) -> Option<Metadatos>,
    ) -> Vec<String> {
        let filtro = Filtro {
            texto: self.texto.clone(),
            tipos: self.tipo.into_iter().collect(),
            etiquetas: Vec::new(),
        };
        let elegidas: Vec<String> = self
            .etiquetas
            .iter()
            .map(|e| crate::filtro::normalizar(e))
            .collect();
        let por_etiquetas = |f: &Fondo| {
            if elegidas.is_empty() {
                return true;
            }
            let tiene = |e: &String| {
                f.etiquetas
                    .iter()
                    .any(|t| crate::filtro::normalizar(t) == *e)
            };
            if self.todas_las_etiquetas {
                elegidas.iter().all(tiene)
            } else {
                elegidas.iter().any(tiene)
            }
        };
        let mut fondos: Vec<(&Fondo, Option<Metadatos>)> = ids
            .iter()
            .filter_map(|id| biblioteca.por_id(id))
            .filter(|f| !self.solo_favoritos || preferencias.es_favorito(&f.id))
            .filter(|f| self.perfil.as_ref().is_none_or(|p| p.muestra(f)))
            .filter(|f| {
                self.carpeta
                    .as_ref()
                    .is_none_or(|c| f.carpeta.starts_with(c))
            })
            .filter(|f| por_etiquetas(f))
            .map(|f| (f, medidas(f)))
            .filter(|(f, m)| filtro.coincide_con(f, m.as_ref()))
            .filter(|(_, m)| {
                self.forma
                    .is_none_or(|forma| m.and_then(|m| m.forma()) == Some(forma))
            })
            .filter(|(_, m)| {
                self.familia
                    .is_none_or(|familia| m.is_some_and(|m| m.familia() == familia))
            })
            .collect();
        // Las ordenaciones son estables: a igualdad queda el orden de la lista. Los que no
        // tienen medida van al final.
        match self.orden {
            Orden::Lista => {}
            Orden::Nombre => {
                fondos.sort_by_cached_key(|(f, _)| crate::filtro::normalizar(&f.titulo));
            }
            Orden::Instalados => fondos.sort_by_cached_key(|(f, _)| Reverse(instalado(f))),
            Orden::Recientes => fondos.sort_by_cached_key(|(f, _)| {
                preferencias
                    .recientes
                    .iter()
                    .position(|r| *r == f.id)
                    .unwrap_or(usize::MAX)
            }),
            Orden::Color => fondos.sort_by_key(|(_, m)| m.map_or(u16::MAX, |m| m.color)),
            Orden::Resolucion => fondos.sort_by_key(|(_, m)| Reverse(m.map_or(0, |m| m.pixeles()))),
            Orden::Contraste => {
                fondos.sort_by_key(|(_, m)| Reverse(m.map_or(0, |m| u16::from(m.contraste) + 1)));
            }
            Orden::Colorido => {
                fondos.sort_by_key(|(_, m)| Reverse(m.map_or(0, |m| u16::from(m.colorido) + 1)));
            }
            Orden::Minimalista => {
                fondos.sort_by_key(|(_, m)| m.map_or(u16::MAX, |m| u16::from(m.detalle)));
            }
            Orden::Aplicados => fondos.sort_by_key(|(f, _)| Reverse(preferencias.veces(&f.id))),
        }
        fondos.into_iter().map(|(f, _)| f.id.clone()).collect()
    }
}

/// Un índice al azar entre `0..total` distinto de `actual` (si hay más de uno).
pub fn otro_al_azar(total: usize, actual: usize, semilla: u64) -> usize {
    if total < 2 {
        return 0;
    }
    let n = u64::try_from(total - 1).unwrap_or(u64::MAX);
    let elegido = usize::try_from(semilla % n).unwrap_or(0);
    if elegido >= actual {
        elegido + 1
    } else {
        elegido
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::PathBuf;
    use std::time::Duration;

    fn fondo(id: &str, titulo: &str, tipo: Tipo, etiquetas: &[&str]) -> Fondo {
        Fondo {
            id: id.into(),
            titulo: titulo.into(),
            tipo,
            carpeta: PathBuf::from("/w"),
            archivo: "x".into(),
            vista_previa: None,
            etiquetas: etiquetas.iter().map(|&e| e.to_owned()).collect(),
        }
    }

    #[test]
    fn la_tecla_m_recorre_solo_los_modos_elegidos() {
        let mut p = Preferencias::default();
        assert_eq!(p.modos_en_uso(), Modo::DE_FABRICA.to_vec());
        let lista = p.modos_en_uso();
        assert_eq!(Modo::Carrusel.mover_entre(&lista, 1), Modo::Rejilla);
        assert_eq!(Modo::Muro.mover_entre(&lista, 1), Modo::Carrusel);
        assert_eq!(Modo::Panal.mover_entre(&lista, 1), Modo::Carrusel);
        assert_eq!(Modo::Panal.mover_entre(&lista, -1), Modo::Muro);

        assert!(p.alternar_modo(Modo::Panal, true));
        assert!(!p.alternar_modo(Modo::Panal, true), "ya estaba");
        assert_eq!(Modo::Abanico.mover_entre(&p.modos_en_uso(), 1), Modo::Panal);
        assert!(p.alternar_modo(Modo::Panal, false));
        assert!(
            p.modos.is_empty(),
            "de vuelta a los de fábrica no se guarda nada"
        );

        for m in Modo::DE_FABRICA {
            p.alternar_modo(m, false);
        }
        assert_eq!(p.modos_en_uso().len(), 1, "siempre queda uno");
        let texto = toml::to_string_pretty(&p).unwrap();
        let leido: Preferencias = toml::from_str(&texto).unwrap();
        assert_eq!(leido.modos_en_uso(), p.modos_en_uso());
    }

    fn biblioteca() -> Biblioteca {
        Biblioteca::nueva(vec![
            fondo("1", "Ciudad", Tipo::Video, &["Cyberpunk"]),
            fondo("2", "Bosque", Tipo::Scene, &["Anime"]),
            fondo("3", "Reloj", Tipo::Web, &[]),
            fondo("4", "Arena", Tipo::Scene, &["Anime"]),
        ])
    }

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|&s| s.to_owned()).collect()
    }

    #[test]
    fn filtra_y_ordena() {
        let b = biblioteca();
        let lista = ids(&["1", "2", "3", "4"]);
        let mut p = Preferencias::default();
        let fecha = |f: &Fondo| {
            let n: u64 = f.id.parse().unwrap();
            Some(SystemTime::UNIX_EPOCH + Duration::from_secs(n))
        };

        let todo = Vista::default();
        assert_eq!(todo.aplicar(&lista, &b, &p, fecha), lista);

        let nombre = Vista {
            orden: Orden::Nombre,
            ..Vista::default()
        };
        assert_eq!(
            nombre.aplicar(&lista, &b, &p, fecha),
            ids(&["4", "2", "1", "3"])
        );

        let instalados = Vista {
            orden: Orden::Instalados,
            ..Vista::default()
        };
        assert_eq!(
            instalados.aplicar(&lista, &b, &p, fecha),
            ids(&["4", "3", "2", "1"])
        );

        p.anotar_reciente("3");
        p.anotar_reciente("2");
        p.anotar_reciente("3");
        assert_eq!(p.recientes, ids(&["3", "2"]));
        let recientes = Vista {
            orden: Orden::Recientes,
            ..Vista::default()
        };
        assert_eq!(
            recientes.aplicar(&lista, &b, &p, fecha),
            ids(&["3", "2", "1", "4"])
        );

        let escenas = Vista {
            tipo: Some(Tipo::Scene),
            ..Vista::default()
        };
        assert_eq!(escenas.aplicar(&lista, &b, &p, fecha), ids(&["2", "4"]));

        assert!(p.alternar_favorito("4"));
        assert!(p.alternar_favorito("1"));
        assert!(!p.alternar_favorito("1"));
        let favoritos = Vista {
            solo_favoritos: true,
            ..Vista::default()
        };
        assert_eq!(favoritos.aplicar(&lista, &b, &p, fecha), ids(&["4"]));

        let sin_anime = Vista {
            texto: "-anime".into(),
            ..Vista::default()
        };
        assert_eq!(sin_anime.aplicar(&lista, &b, &p, fecha), ids(&["1", "3"]));

        let color = Vista {
            orden: Orden::Color,
            ..Vista::default()
        };
        // «3» no tiene clave: va al final; sin claves queda el orden de la lista.
        let clave = |f: &Fondo| match f.id.as_str() {
            "1" => Some(200),
            "2" => Some(10),
            "4" => Some(410),
            _ => None,
        };
        let medidas = |f: &Fondo| {
            clave(f).map(|color| Metadatos {
                color,
                ..Metadatos::default()
            })
        };
        assert_eq!(
            color.aplicar_con(&lista, &b, &p, fecha, medidas),
            ids(&["2", "1", "4", "3"])
        );
        assert_eq!(color.aplicar(&lista, &b, &p, fecha), lista);
    }

    #[test]
    fn elige_animaciones_fijas_o_al_azar_sin_repetir() {
        assert_eq!(Entrada::Subir.elegir(Some(0), 3), 0);
        assert_eq!(Entrada::Acercar.elegir(None, 3), 5);
        assert_eq!(AlPoner::Persiana.elegir(9), Some(4));
        assert_eq!(AlPoner::Ninguna.elegir(9), None);
        for semilla in 0..40 {
            let e = Entrada::Azar.elegir(Some(2), semilla);
            assert!(e < 6 && e != 2, "semilla {semilla}: {e}");
            assert!(AlPoner::Azar.elegir(semilla).is_some_and(|e| e < 5));
        }
    }

    #[test]
    fn lee_preferencias_viejas_sin_animaciones() {
        let p: Preferencias = toml::from_str("modo = \"rejilla\"\norden = \"nombre\"\n").unwrap();
        assert_eq!(p.modo, Modo::Rejilla);
        assert_eq!(p.entrada, Entrada::Azar);
        assert_eq!(p.al_poner, AlPoner::Ninguna);
        let p: Preferencias = toml::from_str("modo = \"panal\"\nentrada = \"espiral\"").unwrap();
        assert_eq!((p.modo, p.entrada), (Modo::Panal, Entrada::Espiral));
    }

    #[test]
    fn transparencia_con_tope_y_opaca_por_defecto() {
        let p: Preferencias = toml::from_str("modo = \"rejilla\"").unwrap();
        assert_eq!(p.transparencia, 0);
        assert!((p.opacidad() - 1.0).abs() < f32::EPSILON);
        let p: Preferencias = toml::from_str("transparencia = 30").unwrap();
        assert!((p.opacidad() - 0.7).abs() < 1e-6);
        let p = Preferencias {
            transparencia: 100,
            ..Preferencias::default()
        };
        assert!((p.opacidad() - 0.2).abs() < 1e-6);
    }

    #[test]
    fn recientes_con_tope() {
        let mut p = Preferencias::default();
        for i in 0..=MAX_RECIENTES {
            p.anotar_reciente(&i.to_string());
        }
        assert_eq!(p.recientes.len(), MAX_RECIENTES);
        assert_eq!(p.recientes[0], MAX_RECIENTES.to_string());
    }

    #[test]
    fn recorre_modos_ordenes_y_tipos() {
        assert_eq!(Modo::Carrusel.mover(1), Modo::Rejilla);
        assert_eq!(Modo::Carrusel.mover(-1), Modo::Diamantes);
        assert_eq!(Modo::Rebanadas.indice(), 8);
        assert_eq!(Modo::Diamantes.indice(), 12);
        assert!(Modo::Triangulos.es_cuadricula() && !Modo::Rebanadas.es_cuadricula());
        assert!(Modo::Muro.es_cuadricula() && !Modo::Arena.es_cuadricula());
        assert_eq!(Curva::Plana.mover(-1), Curva::Cilindro);
        assert_eq!(Curva::Cilindro.indice(), 4);
        assert_eq!(Modo::Pila.indice(), 6);
        assert!(Modo::Panal.es_cuadricula() && !Modo::Rueda.es_cuadricula());
        assert_eq!(Entrada::Acercar.mover(1), Entrada::Azar);
        assert_eq!(AlPoner::Ninguna.mover(-1), AlPoner::Persiana);
        assert_eq!(Orden::Lista.mover(-1), Orden::Aplicados);
        assert_eq!(Orden::Recientes.mover(1), Orden::Color);
        assert_eq!(Orden::Aplicados.mover(1), Orden::Lista);
        assert_eq!(mover_tipo(None, 1), Some(Tipo::Scene));
        assert_eq!(mover_tipo(None, -1), Some(Tipo::Web));
        assert_eq!(mover_tipo(Some(Tipo::Web), 1), None);
    }

    #[test]
    fn azar_nunca_repite_el_actual() {
        assert_eq!(otro_al_azar(0, 0, 7), 0);
        assert_eq!(otro_al_azar(1, 0, 7), 0);
        for semilla in 0..50 {
            for actual in 0..5 {
                let i = otro_al_azar(5, actual, semilla);
                assert!(i < 5 && i != actual);
            }
        }
    }

    #[test]
    fn guarda_y_lee() {
        let dir = std::env::temp_dir().join(format!("wallux-selector-{}", std::process::id()));
        let ruta = dir.join("selector.toml");
        assert_eq!(Preferencias::leer(&ruta).unwrap(), Preferencias::default());
        let mut p = Preferencias {
            modo: Modo::Rejilla,
            orden: Orden::Instalados,
            ..Preferencias::default()
        };
        p.alternar_favorito("9");
        p.anotar_reciente("9");
        p.guardar(&ruta).unwrap();
        assert_eq!(Preferencias::leer(&ruta).unwrap(), p);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ordenes_y_filtros_con_medidas() {
        let b = biblioteca();
        let lista = ids(&["1", "2", "3", "4"]);
        let mut p = Preferencias::default();
        let medidas = |f: &Fondo| match f.id.as_str() {
            "1" => Some(Metadatos {
                ancho: 3840,
                alto: 2160,
                color: 220,
                contraste: 90,
                colorido: 10,
                detalle: 80,
                ..Metadatos::default()
            }),
            "2" => Some(Metadatos {
                ancho: 1080,
                alto: 1920,
                color: 100,
                contraste: 20,
                colorido: 200,
                detalle: 5,
                ..Metadatos::default()
            }),
            "4" => Some(Metadatos {
                ancho: 1920,
                alto: 1080,
                color: 5,
                contraste: 50,
                colorido: 60,
                detalle: 30,
                ..Metadatos::default()
            }),
            _ => None,
        };
        let ver = |v: &Vista, p: &Preferencias| v.aplicar_con(&lista, &b, p, |_| None, medidas);
        let orden = |o| Vista {
            orden: o,
            ..Vista::default()
        };
        assert_eq!(
            ver(&orden(Orden::Resolucion), &p),
            ids(&["1", "2", "4", "3"])
        );
        assert_eq!(
            ver(&orden(Orden::Contraste), &p),
            ids(&["1", "4", "2", "3"])
        );
        assert_eq!(ver(&orden(Orden::Colorido), &p), ids(&["2", "4", "1", "3"]));
        assert_eq!(
            ver(&orden(Orden::Minimalista), &p),
            ids(&["2", "4", "1", "3"])
        );
        p.anotar_reciente("4");
        p.anotar_reciente("3");
        p.anotar_reciente("4");
        assert_eq!(p.veces("4"), 2);
        assert_eq!(
            ver(&orden(Orden::Aplicados), &p),
            ids(&["4", "3", "1", "2"])
        );

        let anchas = Vista {
            forma: Some(Forma::Ancha),
            ..Vista::default()
        };
        assert_eq!(ver(&anchas, &p), ids(&["1", "4"]));
        let verdes = Vista {
            familia: Some(Familia::Verde),
            ..Vista::default()
        };
        assert_eq!(ver(&verdes, &p), ids(&["2"]));
        let busqueda = Vista {
            texto: "ancho:>=1920 -color:rojo".into(),
            ..Vista::default()
        };
        assert_eq!(ver(&busqueda, &p), ids(&["1"]));

        let cualquiera = Vista {
            etiquetas: vec!["anime".into(), "cyberpunk".into()],
            ..Vista::default()
        };
        assert_eq!(ver(&cualquiera, &p), ids(&["1", "2", "4"]));
        let todas = Vista {
            todas_las_etiquetas: true,
            ..cualquiera
        };
        assert_eq!(ver(&todas, &p), Vec::<String>::new());
        let carpeta = Vista {
            carpeta: Some(PathBuf::from("/otra")),
            ..Vista::default()
        };
        assert_eq!(ver(&carpeta, &p), Vec::<String>::new());
    }

    #[test]
    fn perfiles_esconden_y_se_recorren() {
        let b = biblioteca();
        let lista = ids(&["1", "2", "3", "4"]);
        let mut p = Preferencias {
            perfiles: vec![
                Perfil {
                    nombre: "Sin anime".into(),
                    ocultar_etiquetas: ["ANIME".to_owned()].into(),
                    ..Perfil::default()
                },
                Perfil {
                    nombre: "Nada".into(),
                    ocultar_carpetas: [PathBuf::from("/w")].into(),
                    ..Perfil::default()
                },
            ],
            ..Preferencias::default()
        };
        assert!(p.perfil().is_none());
        p.cambiar_perfil(1);
        assert_eq!(p.perfil().unwrap().nombre, "Sin anime");
        let vista = Vista {
            perfil: p.perfil().cloned(),
            ..Vista::default()
        };
        assert_eq!(vista.aplicar(&lista, &b, &p, |_| None), ids(&["1", "3"]));
        p.cambiar_perfil(1);
        let vista = Vista {
            perfil: p.perfil().cloned(),
            ..Vista::default()
        };
        assert_eq!(
            vista.aplicar(&lista, &b, &p, |_| None),
            Vec::<String>::new()
        );
        p.cambiar_perfil(1);
        assert!(p.perfil().is_none());
        p.cambiar_perfil(-1);
        assert_eq!(p.perfil().unwrap().nombre, "Nada");

        let texto = toml::to_string_pretty(&p).unwrap();
        let releido: Preferencias = toml::from_str(&texto).unwrap();
        assert_eq!(releido, p);

        assert!(p.guardar_perfil(Perfil::default()).is_err());
        p.guardar_perfil(Perfil {
            nombre: " Nada ".into(),
            ..Perfil::default()
        })
        .unwrap();
        assert_eq!(p.perfiles.len(), 2);
        assert!(p.perfiles[1].ocultar_carpetas.is_empty());
        assert!(p.borrar_perfil("Nada"));
        assert!(p.perfil().is_none() && p.perfil_activo.is_none());
        assert!(!p.borrar_perfil("Nada"));
    }

    #[test]
    fn agrupa_por_la_primera_etiqueta() {
        let b = biblioteca();
        let (ids_, estantes) = agrupar(&ids(&["3", "1", "2", "4"]), &b);
        assert_eq!(ids_, ids(&["2", "4", "1", "3"]));
        assert_eq!(
            estantes,
            [
                ("Anime".to_owned(), 0),
                ("Cyberpunk".to_owned(), 2),
                (String::new(), 3)
            ]
        );
        assert_eq!(agrupar(&[], &b), (Vec::new(), Vec::new()));
    }

    #[test]
    fn disposicion_acotada_y_por_defecto() {
        let p: Preferencias = toml::from_str("[disposicion]\ntamano = 250\n").unwrap();
        assert_eq!(p.disposicion.altura, 45);
        let d = p.disposicion.acotada();
        assert_eq!((d.tamano, d.altura), (140, 45));
        assert!(!d.barra_abajo && !d.sin_ayuda);
    }
}
