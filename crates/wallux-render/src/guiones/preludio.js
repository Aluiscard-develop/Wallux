// Entorno de SceneScript para los guiones de Wallpaper Engine: clases de vectores, `engine`,
// `thisLayer`, `thisScene`, `input`, `shared` y el registro de guiones que usa Wallux.
'use strict';

function comoNumeros(v) {
  if (typeof v === 'number') return [v];
  if (typeof v === 'string') return v.split(/[\s,]+/).filter((t) => t.length).map(Number);
  if (Array.isArray(v)) return v.map(Number);
  if (v && typeof v === 'object') return [v.x, v.y, v.z].filter((n) => n !== undefined);
  return [];
}

class Vec2 {
  constructor(x, y) {
    if (typeof x === 'object' || typeof x === 'string') [x, y] = comoNumeros(x);
    this.x = x === undefined ? 0 : Number(x);
    this.y = y === undefined ? this.x : Number(y);
  }
  static otro(o) { return typeof o === 'number' ? new Vec2(o, o) : new Vec2(o); }
  copy() { return new Vec2(this.x, this.y); }
  add(o) { o = Vec2.otro(o); return new Vec2(this.x + o.x, this.y + o.y); }
  subtract(o) { o = Vec2.otro(o); return new Vec2(this.x - o.x, this.y - o.y); }
  multiply(o) { o = Vec2.otro(o); return new Vec2(this.x * o.x, this.y * o.y); }
  divide(o) { o = Vec2.otro(o); return new Vec2(this.x / o.x, this.y / o.y); }
  length() { return Math.hypot(this.x, this.y); }
  lengthSqr() { return this.x * this.x + this.y * this.y; }
  normalize() { const l = this.length() || 1; return new Vec2(this.x / l, this.y / l); }
  dot(o) { return this.x * o.x + this.y * o.y; }
  mix(o, t) { return new Vec2(this.x + (o.x - this.x) * t, this.y + (o.y - this.y) * t); }
  equals(o) { return this.x === o.x && this.y === o.y; }
  toString() { return `${this.x} ${this.y}`; }
}

class Vec3 {
  constructor(x, y, z) {
    if (typeof x === 'object' || typeof x === 'string') [x, y, z] = comoNumeros(x);
    this.x = x === undefined ? 0 : Number(x);
    this.y = y === undefined ? this.x : Number(y);
    this.z = z === undefined ? (y === undefined ? this.x : 0) : Number(z);
  }
  static otro(o) { return typeof o === 'number' ? new Vec3(o, o, o) : new Vec3(o); }
  copy() { return new Vec3(this.x, this.y, this.z); }
  add(o) { o = Vec3.otro(o); return new Vec3(this.x + o.x, this.y + o.y, this.z + o.z); }
  subtract(o) { o = Vec3.otro(o); return new Vec3(this.x - o.x, this.y - o.y, this.z - o.z); }
  multiply(o) { o = Vec3.otro(o); return new Vec3(this.x * o.x, this.y * o.y, this.z * o.z); }
  divide(o) { o = Vec3.otro(o); return new Vec3(this.x / o.x, this.y / o.y, this.z / o.z); }
  length() { return Math.hypot(this.x, this.y, this.z); }
  lengthSqr() { return this.x * this.x + this.y * this.y + this.z * this.z; }
  normalize() { const l = this.length() || 1; return new Vec3(this.x / l, this.y / l, this.z / l); }
  dot(o) { return this.x * o.x + this.y * o.y + this.z * o.z; }
  cross(o) {
    return new Vec3(this.y * o.z - this.z * o.y, this.z * o.x - this.x * o.z,
      this.x * o.y - this.y * o.x);
  }
  mix(o, t) {
    return new Vec3(this.x + (o.x - this.x) * t, this.y + (o.y - this.y) * t,
      this.z + (o.z - this.z) * t);
  }
  equals(o) { return this.x === o.x && this.y === o.y && this.z === o.z; }
  toString() { return `${this.x} ${this.y} ${this.z}`; }
}
globalThis.Vec2 = Vec2;
globalThis.Vec3 = Vec3;

// Propiedades de guion: cada `add…` guarda el valor por defecto; `finish` da el objeto final.
globalThis.createScriptProperties = function () {
  const valores = {};
  const constructor = {
    finish() { return valores; },
  };
  for (const tipo of ['Checkbox', 'Slider', 'Combo', 'TextInput', 'Color', 'File',
    'Directory', 'Text']) {
    constructor['add' + tipo] = (o) => { if (o && o.name) valores[o.name] = o.value; return constructor; };
  }
  return constructor;
};

const temporizadores = [];
function temporizador(f, espera, cada) {
  const t = { f, cuando: engine.runtime + espera, cada };
  temporizadores.push(t);
  return () => { t.f = null; };
}
const bufAudio = [];
// Llena un búfer de `n` bandas con el promedio de las 64 de Wallux.
function llenar(destino, origen) {
  const n = destino.length, grupo = Math.max(1, Math.floor(origen.length / n));
  for (let i = 0; i < n; i++) {
    let s = 0;
    for (let j = 0; j < grupo; j++) s += origen[i * grupo + j] || 0;
    destino[i] = s / grupo;
  }
}
globalThis.engine = {
  runtime: 0,
  frametime: 0,
  timeOfDay: 0,
  screenResolution: new Vec2(1920, 1080),
  canvasSize: new Vec2(1920, 1080),
  userProperties: {},
  isDesktopDevice: () => true,
  isMobileDevice: () => false,
  isWallpaper: () => true,
  isScreensaver: () => false,
  isRunningInEditor: () => false,
  isLandscape: () => engine.screenResolution.x >= engine.screenResolution.y,
  isPortrait: () => engine.screenResolution.x < engine.screenResolution.y,
  AUDIO_RESOLUTION_16: 16, AUDIO_RESOLUTION_32: 32, AUDIO_RESOLUTION_64: 64,
  registerAsset: (archivo) => archivo,
  openUserShortcut() {},
  registerAudioBuffers(n) {
    n = Math.max(1, Math.min(64, n | 0));
    const b = { left: new Float32Array(n), right: new Float32Array(n), average: new Float32Array(n) };
    bufAudio.push(b);
    globalThis.__wallux.usaAudio = true;
    return b;
  },
  // Devuelven la función que los cancela.
  setTimeout: (f, ms) => temporizador(f, (ms || 0) / 1000, 0),
  setInterval(f, ms) {
    const s = Math.max((ms || 0) / 1000, 0.001);
    return temporizador(f, s, s);
  },
};
globalThis.input = {
  cursorWorldPosition: new Vec3(0, 0, 0),
  cursorScreenPosition: new Vec2(0, 0),
  cursorLeftDown: false,
};
globalThis.shared = {};
globalThis.console = { log() {}, info() {}, warn() {}, error() {} };

// Lo que guarda un guion dura lo que la escena.
const guardado = new Map();
globalThis.localStorage = {
  LOCATION_GLOBAL: 'global', LOCATION_SCREEN: 'screen',
  get: (clave, sitio) => guardado.get(`${sitio}/${clave}`),
  set(clave, valor, sitio) { guardado.set(`${sitio}/${clave}`, valor); },
  delete: (clave, sitio) => guardado.delete(`${sitio}/${clave}`),
  remove: (clave, sitio) => guardado.delete(`${sitio}/${clave}`),
  clear() { guardado.clear(); },
};
globalThis.MediaPlaybackEvent = { PLAYBACK_STOPPED: 0, PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2 };

// Capas que ven los guiones, en el orden de la escena. Cada cuadro se mira qué cambió en ellas.
const capas = [];
const PROPIEDADES = ['text', 'origin', 'scale', 'angles', 'alpha', 'color', 'visible'];
const animacionVacia = () => ({
  rate: 1, fps: 30, frameCount: 1, duration: 0, blend: 1, visible: true, name: '',
  play() {}, stop() {}, pause() {}, isPlaying: () => false, getFrame: () => 0, setFrame() {},
  addEndedCallback() {}, removeEndedCallback() {},
});
// Tipo con el que ve el guion el valor de Wallux.
function aGuion(tipo, v) {
  switch (tipo) {
    case 'text': return String(v);
    case 'alpha': return Number(v);
    case 'visible': return Boolean(v);
    default: return new Vec3(v);
  }
}
// Y al revés: lo que entiende Wallux.
function aWallux(tipo, v) {
  if (tipo === 'text') return String(v);
  if (tipo === 'alpha') return Number(v);
  if (tipo === 'visible') return Boolean(v);
  const n = comoNumeros(v);
  return [n[0] || 0, n[1] === undefined ? n[0] || 0 : n[1], n[2] || 0];
}
const iguales = (a, b) => (Array.isArray(a) ? a.every((x, i) => x === b[i]) : a === b);

function nuevaCapa(nombre, valores) {
  const c = {
    name: nombre, text: '', alpha: 1, visible: true, opaquebackground: false, pointsize: 32,
    origin: new Vec3(0, 0, 0), scale: new Vec3(1, 1, 1), angles: new Vec3(0, 0, 0),
    color: new Vec3(1, 1, 1), parallaxDepth: new Vec2(1, 1), size: new Vec2(0, 0),
    solid: true, volume: 1,
    getAnimation: animacionVacia, getTextureAnimation: animacionVacia,
    getVideoTexture: animacionVacia, getAnimationLayer: animacionVacia,
    getAnimationLayerCount: () => 0, createAnimationLayer: animacionVacia,
    playSingleAnimation: animacionVacia, destroyAnimationLayer() {},
    getEffect: () => ({ visible: true, getMaterial: () => ({}), setMaterialProperty() {} }),
    getEffectCount: () => 0, getMaterial: () => ({}),
    getParent: () => null, setParent() {}, getChildren: () => [],
    getBoneCount: () => 0, getBoneIndex: () => -1, getAttachmentIndex: () => -1,
    isObjectValid: () => true,
    play() { __wallux.sonidos.push([nombre, true]); },
    stop() { __wallux.sonidos.push([nombre, false]); },
    pause() { __wallux.sonidos.push([nombre, false]); },
    isPlaying: () => false,
    setParticleEmissionRate() {}, emitParticles() {},
  };
  for (const k of Object.keys(valores || {})) c[k] = aGuion(k, valores[k]);
  c.originalOrigin = c.origin.copy();
  return c;
}
// Las que pinta Wallux llevan su número; de ellas se avisan los cambios.
function usar(c) {
  if (c && c.__numero !== undefined && !c.__visto) {
    c.__visto = {};
    for (const p of PROPIEDADES) c.__visto[p] = aWallux(p, c[p]);
  }
  return c;
}
globalThis.thisScene = {
  getLayer: (n) => usar(typeof n === 'number' ? capas[n] : capas.find((c) => c.name === n)) || null,
  enumerateLayers: () => capas.map(usar),
  getLayerCount: () => capas.length,
  getLayerIndex: (c) => capas.findIndex((x) => x === c || x.name === c),
  sortLayer() {},
  createLayer: (o) => nuevaCapa((o && o.name) || ''),
  destroyLayer() {},
  getInitialLayerConfig: () => ({}),
  getCameraTransforms: () => ({ eye: new Vec3(0, 0, 1), center: new Vec3(0, 0, 0), up: new Vec3(0, 1, 0) }),
  setCameraTransforms() {},
  on() {}, off() {},
  bloom: false, bloomstrength: 0, bloomthreshold: 0, bloomStrength: 0, bloomThreshold: 0,
  clearcolor: new Vec3(0, 0, 0), clearColor: new Vec3(0, 0, 0), fov: 50,
};

const guiones = [];

// ----- Clics y música -----
// Wallpaper Engine avisa a la capa que está bajo el cursor (la de más arriba). Aquí cuentan solo
// las capas con algún guion que escuche al ratón, y el rectángulo de la capa sin su giro.
const EVENTOS_CURSOR = ['cursorEnter', 'cursorLeave', 'cursorMove', 'cursorDown', 'cursorUp',
  'cursorClick'];
const MEDIOS = {
  status: 'mediaStatusChanged', properties: 'mediaPropertiesChanged',
  playback: 'mediaPlaybackChanged', timeline: 'mediaTimelineChanged',
  thumbnail: 'mediaThumbnailChanged',
};
let encima = null;    // capa bajo el cursor
let apretada = null;  // capa donde se apretó el botón
let ultimoPunto = null;

function escuchaRaton(c) {
  return guiones.some((g) => g.vivo && g.c === c
    && EVENTOS_CURSOR.some((n) => typeof g.ns[n] === 'function'));
}
function dentro(c, w) {
  const mx = Math.abs(c.size.x * c.scale.x) / 2, my = Math.abs(c.size.y * c.scale.y) / 2;
  return c.visible !== false && mx > 0 && my > 0 && Math.abs(w.x - c.origin.x) <= mx
    && Math.abs(w.y - c.origin.y) <= my;
}
function capaEn(w) {
  for (let i = capas.length - 1; i >= 0; i--) {
    if (dentro(capas[i], w) && escuchaRaton(capas[i])) return capas[i];
  }
  return null;
}
// Llama a `nombre` en los guiones de la capa `c` (o en todos, sin capa).
function avisar(c, nombre, evento, fallos) {
  for (const g of guiones) {
    if (!g.vivo || (c && g.c !== c) || typeof g.ns[nombre] !== 'function') continue;
    globalThis.thisLayer = globalThis.thisObject = g.c;
    try {
      g.ns[nombre](evento);
    } catch (e) {
      g.vivo = false;
      fallos.push(`${nombre} de «${g.c.name}»: ${e}`);
    }
  }
}
const eventoCursor = (c, w) => ({
  worldPosition: w, localPosition: new Vec3(w.x - c.origin.x, w.y - c.origin.y, 0),
});
function moverCursor(w, fallos) {
  const otra = capaEn(w);
  if (otra !== encima) {
    if (encima) avisar(encima, 'cursorLeave', eventoCursor(encima, w), fallos);
    encima = otra;
    if (encima) avisar(encima, 'cursorEnter', eventoCursor(encima, w), fallos);
  }
  const movido = !ultimoPunto || ultimoPunto.x !== w.x || ultimoPunto.y !== w.y;
  ultimoPunto = w;
  // Con el botón apretado, solo la capa donde empezó sigue el ratón.
  const sigue = apretada || encima;
  if (movido && sigue) avisar(sigue, 'cursorMove', eventoCursor(sigue, w), fallos);
}
function boton(abajo, w, fallos) {
  moverCursor(w, fallos);
  input.cursorLeftDown = abajo;
  if (abajo) {
    apretada = encima;
    if (apretada) avisar(apretada, 'cursorDown', eventoCursor(apretada, w), fallos);
    return;
  }
  const empezo = apretada;
  apretada = null;
  if (encima) avisar(encima, 'cursorUp', eventoCursor(encima, w), fallos);
  if (empezo && empezo !== encima) avisar(empezo, 'cursorUp', eventoCursor(empezo, w), fallos);
  if (empezo && empezo === encima) avisar(empezo, 'cursorClick', eventoCursor(empezo, w), fallos);
}
function medio(tipo, datos, fallos) {
  const nombre = MEDIOS[tipo];
  if (!nombre || !datos || typeof datos !== 'object') return;
  const evento = Object.assign({}, datos);
  for (const k of Object.keys(evento)) {
    if (Array.isArray(evento[k]) && evento[k].length === 3) evento[k] = new Vec3(evento[k]);
  }
  avisar(null, nombre, evento, fallos);
}

const propio = (p) => (typeof p === 'string' && /^[-\d.]+ [-\d.]+ [-\d.]+$/.test(p) ? new Vec3(p) : p);

globalThis.__wallux = {
  usaAudio: false,
  // Sonidos que los guiones arrancaron o pararon: [nombre, sí o no].
  sonidos: [],
  // Todo lo que hay en la escena, antes de cargar ningún guion.
  escena(propiedades, dibujadas, otros) {
    for (const k of Object.keys(propiedades)) engine.userProperties[k] = propio(propiedades[k]);
    for (const { nombre, tam, padre, ...valores } of dibujadas) {
      const c = nuevaCapa(nombre, valores);
      c.size = new Vec2(tam);
      Object.defineProperty(c, '__numero', { value: capas.length });
      Object.defineProperty(c, '__visto', { value: null, writable: true });
      // Los docks y menús miran si su grupo (la capa padre) está a la vista.
      if (padre !== null && padre !== undefined) {
        c.getParent = () => usar(capas[padre]) || null;
      }
      Object.defineProperty(c, '__padre', { value: padre ?? null });
      capas.push(c);
    }
    for (const c of capas) {
      c.getChildren = () => capas.filter((h) => h.__padre === c.__numero).map(usar);
    }
    for (const n of otros) if (!capas.some((c) => c.name === n)) capas.push(nuevaCapa(n));
  },
  registrar(ns, tipo, numero, ajustes) {
    if (ns.scriptProperties && ajustes && typeof ajustes === 'object') {
      for (const k of Object.keys(ajustes)) {
        const v = ajustes[k];
        ns.scriptProperties[k] = v && typeof v === 'object' && 'value' in v ? v.value : v;
      }
    }
    const c = usar(capas[numero]);
    const g = { ns, tipo, c, vivo: true };
    globalThis.thisLayer = globalThis.thisObject = c;
    if (typeof ns.init === 'function') {
      const r = ns.init(c[tipo]);
      if (r !== undefined) c[tipo] = r;
    }
    if (typeof ns.applyUserProperties === 'function') ns.applyUserProperties(engine.userProperties);
    guiones.push(g);
  },
  // Avanza un cuadro: temporizadores y `update` de cada guion. Devuelve lo que cambió en las
  // capas, [capa, propiedad, valor] (texto, número, booleano o [x, y, z]), y los fallos.
  cuadro(tiempo, medidas, izquierda, derecha, avisos) {
    const [segundos, dt, dia] = tiempo;
    const [ancho, alto, anchoEscena, altoEscena, px, py] = medidas;
    input.cursorScreenPosition = new Vec2(px * ancho, py * alto);
    input.cursorWorldPosition = new Vec3(px * anchoEscena, (1 - py) * altoEscena, 0);
    const cambios = [], fallos = [];
    const mundo = (x, y) => new Vec3(x * anchoEscena, (1 - y) * altoEscena, 0);
    for (const a of JSON.parse(avisos || '[]')) {
      if (a[0] === 'boton') boton(a[1], mundo(a[2], a[3]), fallos);
      else if (a[0] === 'medio') medio(a[1], a[2], fallos);
    }
    if (guiones.some((g) => g.vivo && EVENTOS_CURSOR.some((n) => typeof g.ns[n] === 'function'))) {
      moverCursor(input.cursorWorldPosition, fallos);
    }
    if (izquierda.length) {
      for (const b of bufAudio) {
        llenar(b.left, izquierda);
        llenar(b.right, derecha);
        for (let i = 0; i < b.average.length; i++) b.average[i] = (b.left[i] + b.right[i]) / 2;
      }
    }
    engine.runtime = segundos;
    engine.frametime = dt;
    engine.timeOfDay = dia;
    engine.screenResolution = new Vec2(ancho, alto);
    for (let i = 0; i < temporizadores.length; i++) {
      const t = temporizadores[i];
      if (t.f === null) {
        temporizadores.splice(i, 1);
        i--;
      } else if (segundos >= t.cuando) {
        try { t.f(); } catch (e) { /* un temporizador roto no para la escena */ }
        if (t.cada > 0) t.cuando = segundos + t.cada;
        else { temporizadores.splice(i, 1); i--; }
      }
    }
    for (const g of guiones) {
      if (!g.vivo || typeof g.ns.update !== 'function') continue;
      globalThis.thisLayer = globalThis.thisObject = g.c;
      try {
        const r = g.ns.update(g.c[g.tipo]);
        if (r !== undefined) g.c[g.tipo] = r;
      } catch (e) {
        g.vivo = false;
        fallos.push(`${g.tipo} de «${g.c.name}»: ${e}${e && e.stack ? ' ' + e.stack : ''}`);
      }
    }
    for (const c of capas) {
      if (!c.__visto) continue;
      PROPIEDADES.forEach((p, i) => {
        const v = aWallux(p, c[p]);
        if (!iguales(v, c.__visto[p])) {
          c.__visto[p] = v;
          cambios.push([c.__numero, i, v]);
        }
      });
    }
    const sonidos = this.sonidos;
    this.sonidos = [];
    return { cambios, fallos, sonidos };
  },
};
