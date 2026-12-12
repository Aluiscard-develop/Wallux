// Transiciones entre fondos del fondo de Plasma «Wallux» (main.qml). Un solo shader con todos los
// efectos: el efecto es un uniforme, así que la rama es la misma para todos los píxeles y no cuesta.
// Solo corre mientras dura la transición; después el ShaderEffect se oculta y no se pinta nada.
//
// Se compila con qsb (qt6-shadertools) a ../wallux-fondo/contents/shaders/transicion.frag.qsb:
//   qsb --qt6 -o ../wallux-fondo/contents/shaders/transicion.frag.qsb transicion.frag
// El .qsb compilado va en el repositorio (instalar.sh no necesita qt6-shadertools); recompílalo
// tras cambiar este archivo. Prueba fuera de Plasma: doc/08-transiciones.md.
#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 colorSalida;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    // 0 → solo el fondo viejo; 1 → solo el nuevo.
    float progreso;
    // ancho / alto de la pantalla, para que las formas no se estiren.
    float aspecto;
    // Cambia en cada transición: el mismo efecto no se ve dos veces igual.
    float semilla;
    float efecto;
    // Tamaño de un píxel en coordenadas de textura.
    vec2 paso;
};

layout(binding = 1) uniform sampler2D desde;
layout(binding = 2) uniform sampler2D hacia;

const float PI = 3.14159265;

float azar(vec2 p) {
    p = fract(p * vec2(123.34, 456.21) + semilla * 0.137);
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

float ruido(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(azar(i), azar(i + vec2(1.0, 0.0)), u.x),
               mix(azar(i + vec2(0.0, 1.0)), azar(i + vec2(1.0, 1.0)), u.x), u.y);
}

float fbm(vec2 p) {
    float v = 0.0;
    float a = 0.5;
    for (int i = 0; i < 4; i++) {
        v += a * ruido(p);
        p *= 2.03;
        a *= 0.5;
    }
    return v;
}

vec4 viejo(vec2 uv) { return texture(desde, clamp(uv, 0.0, 1.0)); }
vec4 nuevo(vec2 uv) { return texture(hacia, clamp(uv, 0.0, 1.0)); }

// Escala alrededor del centro (s > 1 acerca).
vec2 escalar(vec2 uv, float s) { return (uv - 0.5) / s + 0.5; }

float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }

// 0. Fundido con un leve acercamiento.
vec4 fundido(vec2 uv, float t) {
    float e = smoothstep(0.0, 1.0, t);
    return mix(viejo(escalar(uv, 1.0 + 0.05 * e)), nuevo(escalar(uv, 1.05 - 0.05 * e)), e);
}

// 1. Prisma: abanico de esquirlas que sale del borde derecho; cada esquirla gira y deja ver el
// fondo nuevo, con un filo de luz.
vec4 prisma(vec2 uv, float t) {
    vec2 p = vec2(uv.x * aspecto, uv.y);
    vec2 c = vec2(aspecto + 0.06, 0.5 + 0.08 * (azar(vec2(3.0)) - 0.5));
    vec2 d = c - p;
    float ang = atan(d.y, d.x);                     // -π/2..π/2 hacia la izquierda
    float n = 13.0;
    float a = (ang / PI + 0.5) * n;
    float i = floor(a + 0.35 * (ruido(vec2(length(d) * 2.0, 1.0)) - 0.5));
    float f = fract(a);
    float inicio = azar(vec2(i, 7.0)) * 0.5;
    float local = clamp((t - inicio) / 0.5, 0.0, 1.0);
    local = local * local * (3.0 - 2.0 * local);
    // La hoja barre la esquirla de un lado al otro, alternando sentido.
    float lado = mod(i, 2.0) < 1.0 ? f : 1.0 - f;
    float dentro = step(lado, local);
    // Mientras gira, el trozo nuevo llega algo corrido y se asienta.
    float giro = (1.0 - local) * 0.12 * (mod(i, 2.0) < 1.0 ? 1.0 : -1.0);
    vec2 q = c + mat2(cos(giro), -sin(giro), sin(giro), cos(giro)) * (p - c);
    vec4 col = mix(viejo(uv) * (1.0 - 0.25 * smoothstep(0.0, 0.3, t) * (1.0 - t)),
                   nuevo(vec2(q.x / aspecto, q.y)), dentro);
    // Filo de luz en la hoja y líneas finas entre esquirlas.
    float filo = (1.0 - smoothstep(0.0, 0.025, abs(lado - local))) * local * (1.0 - local) * 4.0;
    float borde = (1.0 - smoothstep(0.0, 0.03, min(f, 1.0 - f))) * sin(t * PI) * 0.5;
    col.rgb += vec3(0.55, 0.95, 0.9) * (filo + borde) * 0.6;
    return col;
}

// 2. Polvo: el fondo viejo se deshace en granos que se lleva el viento, de izquierda a derecha.
float cuandoSeDeshace(vec2 uv) {
    return uv.x * 0.75 + 0.18 * fbm(uv * vec2(5.0, 9.0)) + 0.05 * (1.0 - uv.y);
}

vec4 polvo(vec2 uv, float t) {
    float frente = t * 1.25 - 0.02;
    float td = cuandoSeDeshace(uv);
    float ido = smoothstep(td - 0.01, td + 0.01, frente);
    vec4 col = mix(viejo(uv), nuevo(uv) * (0.75 + 0.25 * t), ido);
    // Granos en vuelo: se busca de qué punto del fondo viejo pudo salir el grano que pasa por aquí.
    vec2 viento = vec2(0.42, -0.22);
    float rejilla = 260.0;
    for (int k = 1; k <= 8; k++) {
        float edad = float(k) * 0.05;
        vec2 o = uv - viento * edad - vec2(0.0, 0.05 * sin(uv.x * 12.0 + edad * 9.0)) * edad;
        vec2 celda = floor(o * rejilla);
        o = (celda + 0.5) / rejilla;
        if (azar(celda) < 0.55) continue;
        float salida = cuandoSeDeshace(o);
        if (abs(frente - edad - salida) < 0.025) {
            float vida = 1.0 - edad / 0.45;
            col.rgb = mix(col.rgb, viejo(o).rgb * 1.15, 0.85 * vida);
        }
    }
    return col;
}

// Bordes del fondo nuevo (Sobel), para el boceto.
float bordes(vec2 uv) {
    float tl = luma(nuevo(uv + paso * vec2(-1, -1)).rgb);
    float tc = luma(nuevo(uv + paso * vec2(0, -1)).rgb);
    float tr = luma(nuevo(uv + paso * vec2(1, -1)).rgb);
    float ml = luma(nuevo(uv + paso * vec2(-1, 0)).rgb);
    float mr = luma(nuevo(uv + paso * vec2(1, 0)).rgb);
    float bl = luma(nuevo(uv + paso * vec2(-1, 1)).rgb);
    float bc = luma(nuevo(uv + paso * vec2(0, 1)).rgb);
    float br = luma(nuevo(uv + paso * vec2(1, 1)).rgb);
    float gx = -tl - 2.0 * ml - bl + tr + 2.0 * mr + br;
    float gy = -tl - 2.0 * tc - tr + bl + 2.0 * bc + br;
    return clamp(length(vec2(gx, gy)) * 2.2, 0.0, 1.0);
}

// 3. Boceto: una franja diagonal dibuja el fondo nuevo a lápiz sobre papel y detrás se colorea.
vec4 boceto(vec2 uv, float t) {
    float d = (uv.x * aspecto + (1.0 - uv.y) * 0.45) / (aspecto + 0.45);
    d += 0.03 * (fbm(uv * 14.0) - 0.5);
    float frente = t * 1.6 - 0.15;
    float ancho = 0.3;
    vec3 papel = vec3(0.95, 0.96, 0.98);
    vec3 lapiz = mix(vec3(0.25, 0.45, 0.85), vec3(0.1, 0.12, 0.2), 0.4);
    vec3 dibujo = mix(papel, lapiz, bordes(uv));
    vec4 col;
    if (d > frente) {
        col = viejo(uv);
    } else if (d > frente - ancho) {
        float k = (frente - d) / ancho;          // 0 en el filo, 1 al final de la franja
        col = vec4(mix(dibujo, nuevo(uv).rgb, smoothstep(0.35, 1.0, k)), 1.0);
    } else {
        col = nuevo(uv);
    }
    col.rgb += vec3(1.0) * (1.0 - smoothstep(0.0, 0.006, abs(d - frente))) * 0.8;
    return col;
}

// 4. Grieta: un rayo parte la pantalla de arriba abajo y la grieta se abre hacia los lados.
vec4 grieta(vec2 uv, float t) {
    float y = uv.y;
    float x0 = 0.5 + 0.18 * (fbm(vec2(y * 3.0, 2.0)) - 0.5) + 0.05 * (ruido(vec2(y * 25.0, 5.0)) - 0.5);
    float dx = (uv.x - x0) * aspecto;
    float crece = smoothstep(0.0, 0.25, t);                   // el rayo baja
    float abre = smoothstep(0.2, 1.0, t);
    float hueco = abre * (aspecto * 0.8 + 0.1) * (1.0 + 0.25 * (fbm(vec2(y * 6.0, 9.0)) - 0.5));
    float dentro = step(abs(dx), hueco) * step(y, crece * 1.05);
    vec4 col = mix(viejo(uv), nuevo(uv), dentro);
    float rayo = (1.0 - smoothstep(0.0, 0.006 + 0.01 * abre, abs(abs(dx) - hueco)));
    rayo *= step(y, crece * 1.05) * (1.0 - abre * abre);
    float parpadeo = 0.7 + 0.3 * sin(t * 80.0 + semilla);
    // Ramas finas que salen del rayo al principio.
    float rama = 1.0 - smoothstep(0.0, 0.004, abs(fbm(uv * vec2(8.0, 3.0) + 4.0) - 0.5));
    rama *= (1.0 - smoothstep(0.0, 0.18, abs(dx))) * smoothstep(0.05, 0.2, t) * (1.0 - smoothstep(0.25, 0.5, t));
    col.rgb += vec3(0.75, 0.88, 1.0) * (rayo + rama * 0.7) * parpadeo * 1.4;
    return col;
}

// 5. Barrido: filas que se estiran como pintura corrida hasta destapar el fondo nuevo.
vec4 barrido(vec2 uv, float t) {
    float fila = floor(uv.y * 90.0);
    float r = 0.65 * azar(vec2(fila, 3.0)) + 0.35 * ruido(vec2(uv.y * 8.0, 1.0));
    float frente = t * 1.7 - r * 0.6;
    if (uv.x > frente) {
        return viejo(uv);
    }
    float lejos = frente - uv.x;
    vec4 corrido = viejo(vec2(frente, uv.y));
    return mix(corrido, nuevo(uv), smoothstep(0.0, 0.35, lejos));
}

// 6. Carta: el fondo nuevo nace como una carta en el centro y crece hasta llenar la pantalla.
vec4 carta(vec2 uv, float t) {
    float e = 1.0 - pow(1.0 - clamp(t, 0.0, 1.0), 3.0);
    vec2 p = vec2((uv.x - 0.5) * aspecto, uv.y - 0.5);
    vec2 medio = mix(vec2(0.22 * aspecto, 0.13), vec2(0.5 * aspecto + 0.02, 0.52), e);
    float radio = mix(0.03, 0.0, e);
    vec2 q = abs(p) - medio + radio;
    float sd = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radio;
    vec4 col = viejo(escalar(uv, 1.0 + 0.04 * e)) * (1.0 - 0.45 * sin(e * PI * 0.5));
    float dentro = 1.0 - smoothstep(-0.002, 0.002, sd);
    // Dentro de la carta, el fondo nuevo recortado a su forma (como la miniatura del selector).
    col = mix(col, nuevo(escalar(uv, 0.9 + 0.1 * e)), dentro);
    float marco = (1.0 - smoothstep(0.0, 0.004, abs(sd))) * (1.0 - e);
    float sombra = (1.0 - smoothstep(0.0, 0.06, sd)) * (1.0 - dentro) * 0.35 * (1.0 - e);
    col.rgb = col.rgb * (1.0 - sombra) + vec3(1.0, 0.85, 0.6) * marco;
    return col;
}

float estrella(vec2 p, float r) {
    // Distancia aproximada a una estrella de 5 puntas de radio r.
    float a = atan(p.x, -p.y);
    float seg = 2.0 * PI / 5.0;
    float m = abs(mod(a + seg * 0.5, seg) - seg * 0.5);
    float onda = mix(0.45, 1.0, pow(1.0 - m / (seg * 0.5), 2.0));
    return length(p) - r * onda;
}

// 7. Estrellas: estrellas que crecen y giran desde el centro y destapan el fondo nuevo.
vec4 estrellas(vec2 uv, float t) {
    vec2 p = vec2((uv.x - 0.5) * aspecto, uv.y - 0.5);
    float lado = 0.16;
    float dentro = 0.0;
    float brillo = 0.0;
    vec2 base = floor(p / lado);
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            vec2 celda = base + vec2(i, j);
            vec2 centro = (celda + 0.5 + 0.3 * (vec2(azar(celda), azar(celda + 9.0)) - 0.5)) * lado;
            float retraso = length(centro) / (0.5 * length(vec2(aspecto, 1.0))) * 0.4 + 0.08 * azar(celda + 3.0);
            float l = clamp((t - retraso) / 0.5, 0.0, 1.0);
            float r = l * l * lado * 1.9;
            float giro = (1.0 - l) * 2.5 * (azar(celda + 5.0) - 0.5);
            vec2 q = mat2(cos(giro), -sin(giro), sin(giro), cos(giro)) * (p - centro);
            float sd = estrella(q, r);
            dentro = max(dentro, 1.0 - smoothstep(-0.002, 0.002, sd));
            brillo = max(brillo, (1.0 - smoothstep(0.0, 0.006, abs(sd))) * step(0.001, l) * (1.0 - l));
        }
    }
    // Al final se cierran los huecos que dejan las puntas.
    dentro = max(dentro, smoothstep(0.75, 0.95, t));
    vec4 col = mix(viejo(uv), nuevo(uv), dentro);
    col.rgb += vec3(1.0, 0.78, 0.3) * brillo;
    return col;
}

// 8. Onda: un anillo sale del centro, dobla el fondo viejo como agua y deja el nuevo detrás.
vec4 onda(vec2 uv, float t) {
    vec2 p = vec2((uv.x - 0.5) * aspecto, uv.y - 0.5);
    float d = length(p);
    float r = t * (0.5 * length(vec2(aspecto, 1.0)) + 0.2);
    float x = d - r;
    float anillo = exp(-x * x * 300.0);
    vec2 dir = d > 0.0001 ? p / d : vec2(0.0);
    vec2 corr = dir * anillo * 0.035 * (1.0 - t);
    corr.x /= aspecto;
    float dentro = 1.0 - smoothstep(-0.01, 0.01, x);
    vec4 col = mix(viejo(uv - corr), nuevo(uv + corr * 0.5), dentro);
    col.rgb += vec3(0.9, 0.95, 1.0) * anillo * 0.25 * (1.0 - t);
    return col;
}

// ——— Efectos añadidos en la 0.3.1 (9 en adelante) ———

vec2 girar(vec2 p, float a) { return mat2(cos(a), -sin(a), sin(a), cos(a)) * p; }

// Lleva un punto en el espacio de la pantalla (x por aspecto, centrado) a coordenadas de textura.
vec2 aTextura(vec2 p) { return vec2(p.x / aspecto + 0.5, p.y + 0.5); }

// 9. Persianas: lamas verticales que giran sobre su eje, de izquierda a derecha.
vec4 persianas(vec2 uv, float t) {
    float n = 14.0;
    float x = uv.x * n;
    float i = floor(x);
    float f = fract(x);
    float retraso = (i / n) * 0.45 + 0.06 * azar(vec2(i, 2.0));
    float l = clamp((t - retraso) / 0.5, 0.0, 1.0);
    l = l * l * (3.0 - 2.0 * l);
    float ancho = abs(cos(l * PI));
    float d = (f - 0.5) / max(ancho, 0.001);
    if (abs(d) > 0.5) {
        return vec4(vec3(0.03, 0.035, 0.05), 1.0);
    }
    vec2 q = vec2((i + d + 0.5) / n, uv.y);
    vec4 col = l < 0.5 ? viejo(q) : nuevo(q);
    // La lama se oscurece al ponerse de canto y brilla un poco en el filo.
    col.rgb *= 0.45 + 0.55 * ancho;
    col.rgb += vec3(0.9, 0.95, 1.0) * (1.0 - smoothstep(0.0, 0.06, 0.5 - abs(d))) * (1.0 - ancho) * 0.35;
    return col;
}

// Celda hexagonal: xy, el punto relativo al centro; zw, el centro.
vec4 hexCelda(vec2 p) {
    vec2 s = vec2(1.0, 1.7320508);
    vec2 h = s * 0.5;
    vec2 a = mod(p, s) - h;
    vec2 b = mod(p - h, s) - h;
    vec2 g = dot(a, a) < dot(b, b) ? a : b;
    return vec4(g, p - g);
}

float hexDist(vec2 v) {
    v = abs(v);
    return max(dot(v, vec2(0.8660254, 0.5)), v.y);
}

// 10. Panal: celdas hexagonales que se voltean en ola desde un punto al azar.
vec4 panal(vec2 uv, float t) {
    vec2 p = vec2((uv.x - 0.5) * aspecto, uv.y - 0.5);
    float lado = 0.085;
    vec4 h = hexCelda(p / lado);
    vec2 centro = h.zw * lado;
    vec2 origen = vec2((azar(vec2(1.0, 4.0)) - 0.5) * aspecto, azar(vec2(6.0, 2.0)) - 0.5);
    float lejos = length(centro - origen) / length(vec2(aspecto, 1.0));
    float l = clamp((t - lejos * 0.55 - 0.05 * azar(h.zw)) / 0.42, 0.0, 1.0);
    l = l * l * (3.0 - 2.0 * l);
    float escala = abs(cos(l * PI));
    vec2 v = vec2(h.x / max(escala, 0.001), h.y);
    // Quietas, las celdas se tocan; mientras giran se separan y se ve la juntura.
    float giro = sin(l * PI);
    float sd = hexDist(v.yx) - mix(0.6, 0.46, smoothstep(0.0, 0.25, giro));
    if (sd > 0.0) {
        return vec4(mix(vec3(0.02, 0.03, 0.05), vec3(0.1, 0.4, 0.45), 0.5 * sin(t * PI)), 1.0);
    }
    vec4 col = l < 0.5 ? viejo(uv) : nuevo(uv);
    col.rgb *= 0.5 + 0.5 * escala;
    col.rgb += vec3(0.4, 0.95, 1.0) * (1.0 - smoothstep(0.0, 0.05, -sd)) * giro * 0.6;
    return col;
}

// 11. Píxeles: el viejo se pixela en bloques cada vez más grandes y el nuevo se afina.
vec4 pixeles(vec2 uv, float t) {
    float m = 1.0 - abs(2.0 * t - 1.0);
    float lado = mix(0.0, 0.075, m * m);
    vec2 tam = max(vec2(lado / aspecto, lado), paso);
    vec2 q = (floor(uv / tam) + 0.5) * tam;
    float cambio = smoothstep(0.4, 0.6, t + 0.12 * (azar(floor(uv / tam)) - 0.5));
    return mix(viejo(q), nuevo(q), cambio);
}

// 12. Remolino: el viejo se retuerce hacia el centro y el nuevo sale desenroscándose.
vec4 remolino(vec2 uv, float t) {
    vec2 p = vec2((uv.x - 0.5) * aspecto, uv.y - 0.5);
    float m = sin(t * PI);
    float r = length(p);
    float giro = m * 7.0 * (1.0 - smoothstep(0.0, 0.75, r)) * (t < 0.5 ? 1.0 : -1.0);
    vec2 q = aTextura(girar(p, giro) * (1.0 + 0.35 * m));
    vec4 col = mix(viejo(q), nuevo(q), smoothstep(0.38, 0.62, t));
    col.rgb *= 1.0 - 0.3 * m * smoothstep(0.2, 0.8, r);
    return col;
}

// 13. Cubo: la pantalla gira como la cara de un cubo y trae al fondo nuevo por la derecha.
vec4 cubo(vec2 uv, float t) {
    float e = t * t * (3.0 - 2.0 * t);
    float b = 1.0 - e;
    float z = 1.0 - 0.18 * sin(e * PI);
    vec3 fondo = mix(vec3(0.01, 0.01, 0.02), vec3(0.06, 0.07, 0.1), uv.y);
    if (uv.x < b) {
        float u = uv.x / max(b, 0.0001);
        float h = mix(z * (1.0 - 0.35 * e), z, u);
        float v = (uv.y - 0.5) / h + 0.5;
        if (v < 0.0 || v > 1.0) return vec4(fondo, 1.0);
        vec4 col = viejo(vec2(u, v));
        col.rgb *= 1.0 - 0.55 * e * (1.0 - u * 0.5);
        return col;
    }
    float u = (uv.x - b) / max(1.0 - b, 0.0001);
    float h = mix(z, z * (1.0 - 0.35 * (1.0 - e)), u);
    float v = (uv.y - 0.5) / h + 0.5;
    if (v < 0.0 || v > 1.0) return vec4(fondo, 1.0);
    vec4 col = nuevo(vec2(u, v));
    col.rgb *= 0.45 + 0.55 * e + 0.25 * (1.0 - e) * (1.0 - u);
    return col;
}

// 14. Página: el fondo viejo se dobla como una hoja desde la esquina de abajo a la derecha.
vec4 pagina(vec2 uv, float t) {
    vec2 n = normalize(vec2(1.0, 0.35));
    vec2 p = vec2(uv.x * aspecto, uv.y);
    float d = dot(p, n);
    float total = dot(vec2(aspecto, 1.0), n);
    float f = mix(total + 0.02, -0.02, t * t * (3.0 - 2.0 * t));
    if (d > f) {
        // Ya pasó la hoja: el fondo nuevo, con la sombra que deja la hoja.
        vec4 col = nuevo(uv);
        col.rgb *= 1.0 - 0.45 * exp(-(d - f) * 18.0) * step(0.001, t);
        return col;
    }
    // Detrás de la hoja levantada se ve su reverso: el viejo en espejo, pálido.
    vec2 m = p + 2.0 * (f - d) * n;
    vec2 mu = vec2(m.x / aspecto, m.y);
    if (mu.x >= 0.0 && mu.x <= 1.0 && mu.y >= 0.0 && mu.y <= 1.0) {
        vec3 reverso = mix(vec3(luma(viejo(mu).rgb)), vec3(0.96, 0.95, 0.92), 0.7);
        float curva = smoothstep(0.0, 0.25, f - d);
        return vec4(reverso * (0.75 + 0.25 * curva), 1.0);
    }
    vec4 col = viejo(uv);
    col.rgb *= 1.0 - 0.3 * exp(-(f - d) * 25.0) * step(0.001, t);
    return col;
}

// 15. Tinta: manchas de tinta que se extienden y traen el fondo nuevo.
vec4 tinta(vec2 uv, float t) {
    vec2 p = vec2(uv.x * aspecto, uv.y);
    float cerca = 10.0;
    for (int k = 0; k < 6; k++) {
        vec2 c = vec2(azar(vec2(float(k), 1.0)) * aspecto, azar(vec2(float(k), 8.0)));
        cerca = min(cerca, length(p - c) - 0.12 * azar(vec2(float(k), 3.0)));
    }
    float v = cerca + 0.22 * (fbm(p * 4.0) - 0.5) + 0.06 * (fbm(p * 18.0) - 0.5);
    float frente = t * (length(vec2(aspecto, 1.0)) * 0.75 + 0.15) - 0.08;
    float x = frente - v;
    if (x < 0.0) return viejo(uv);
    vec4 col = nuevo(uv);
    // Un filo de tinta oscura que se va aclarando hacia dentro.
    float filo = 1.0 - smoothstep(0.0, 0.05, x);
    col.rgb = mix(col.rgb, vec3(0.04, 0.03, 0.08), filo * 0.85);
    return col;
}

// 16. Fuego: el fondo viejo se quema desde varios puntos con un borde de brasas.
vec4 fuego(vec2 uv, float t) {
    float h = fbm(uv * vec2(3.0 * aspecto, 3.0) + semilla * 0.01) * 0.85 + 0.15 * uv.y;
    float frente = t * 1.25 - 0.1;
    float x = frente - h;
    if (x < 0.0) {
        vec4 col = viejo(uv);
        // Se tuesta justo antes de prender.
        col.rgb *= 1.0 - 0.6 * smoothstep(-0.08, 0.0, x);
        return col;
    }
    if (x < 0.035) {
        float k = x / 0.035;
        vec3 brasa = mix(vec3(1.0, 0.95, 0.55), vec3(1.0, 0.35, 0.05), k);
        brasa *= 1.3 + 0.4 * ruido(uv * 90.0 + t * 15.0);
        return vec4(mix(brasa, vec3(0.05, 0.02, 0.0), smoothstep(0.6, 1.0, k)), 1.0);
    }
    vec4 col = nuevo(uv);
    col.rgb *= smoothstep(0.035, 0.12, x) * 0.85 + 0.15;
    return col;
}

// 17. Glitch: bloques corridos, canales de color separados y salto al fondo nuevo.
vec4 glitch(vec2 uv, float t) {
    float m = sin(t * PI);
    float tic = floor(t * 24.0);
    float fila = floor(uv.y * 28.0);
    float corre = step(0.55, azar(vec2(fila, tic))) * (azar(vec2(tic, fila + 2.0)) - 0.5) * 0.25 * m;
    vec2 q = vec2(uv.x + corre, uv.y);
    float bloque = azar(floor(vec2(q.x * 16.0, uv.y * 9.0)) + tic * 0.1);
    bool nuevoAqui = bloque < smoothstep(0.15, 0.85, t);
    vec2 sep = vec2(0.012 * m, 0.0);
    vec4 r = nuevoAqui ? nuevo(q + sep) : viejo(q + sep);
    vec4 g = nuevoAqui ? nuevo(q) : viejo(q);
    vec4 b = nuevoAqui ? nuevo(q - sep) : viejo(q - sep);
    vec3 col = vec3(r.r, g.g, b.b);
    col *= 1.0 - 0.18 * m * step(0.5, fract(uv.y / paso.y * 0.5));
    return vec4(col, 1.0);
}

// 18. Diafragma: un diafragma de cámara de seis láminas se cierra sobre el viejo y abre el nuevo.
vec4 diafragma(vec2 uv, float t) {
    vec2 p = vec2((uv.x - 0.5) * aspecto, uv.y - 0.5);
    float cierre = t < 0.5 ? 1.0 - t * 2.0 : t * 2.0 - 1.0;
    cierre = cierre * cierre * (3.0 - 2.0 * cierre);
    float r = cierre * 0.5 * length(vec2(aspecto, 1.0)) * 1.05;
    float a = t * 2.2;
    vec2 q = girar(p, a);
    float ang = atan(q.y, q.x);
    float seg = PI / 3.0;
    float lado = cos(mod(ang + seg * 0.5, seg) - seg * 0.5) * length(q);
    if (lado < r) {
        return t < 0.5 ? viejo(uv) : nuevo(uv);
    }
    // Lámina de metal: un tono por lámina y líneas de unión.
    float lamina = floor(mod(ang + a * 0.5, 2.0 * PI) / seg);
    vec3 metal = vec3(0.1, 0.11, 0.13) + 0.05 * azar(vec2(lamina, 1.0));
    metal += 0.05 * smoothstep(0.0, 0.4, lado - r);
    float union_ = 1.0 - smoothstep(0.0, 0.01, abs(fract(mod(ang + a * 0.5, 2.0 * PI) / seg) - 0.02));
    metal += vec3(0.25) * union_;
    metal += vec3(0.6, 0.8, 1.0) * (1.0 - smoothstep(0.0, 0.006, lado - r)) * 0.6;
    return vec4(metal, 1.0);
}

// 19. Lluvia: gotas que caen y, al tocar, dejan ver el fondo nuevo a través del agua.
vec4 lluvia(vec2 uv, float t) {
    vec2 p = vec2(uv.x * aspecto, uv.y);
    float lado = 0.12;
    vec2 base = floor(p / lado);
    float dentro = 0.0;
    vec2 corr = vec2(0.0);
    float aro = 0.0;
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            vec2 celda = base + vec2(i, j);
            vec2 centro = (celda + 0.5 + 0.7 * (vec2(azar(celda), azar(celda + 4.0)) - 0.5)) * lado;
            float llega = 0.04 + azar(celda + 11.0) * 0.62;
            float l = clamp((t - llega) / 0.3, 0.0, 1.0);
            float r = (1.0 - pow(1.0 - l, 2.0)) * lado * 1.1;
            vec2 d = p - centro;
            float x = length(d) - r;
            if (x < 0.0 && l > 0.0) {
                dentro = 1.0;
                corr = d * 0.35 * (1.0 - l);
            }
            aro = max(aro, (1.0 - smoothstep(0.0, 0.006, abs(x))) * step(0.001, l) * (1.0 - l));
        }
    }
    dentro = max(dentro, smoothstep(0.85, 1.0, t));
    vec4 col = mix(viejo(uv), nuevo(uv - vec2(corr.x / aspecto, corr.y)), dentro);
    col.rgb += vec3(0.85, 0.95, 1.0) * aro * 0.8;
    return col;
}

// 20. Cuadros: el viejo se parte en cuadros que giran, encogen y se van.
vec4 cuadros(vec2 uv, float t) {
    vec2 n = vec2(floor(9.0 * aspecto + 0.5), 9.0);
    vec2 celda = floor(uv * n);
    vec2 f = fract(uv * n) - 0.5;
    float retraso = (celda.x / n.x) * 0.35 + (1.0 - celda.y / n.y) * 0.15 + 0.15 * azar(celda);
    float l = clamp((t - retraso) / 0.4, 0.0, 1.0);
    l = l * l;
    float s = 1.0 - l;
    vec2 q = girar(f, l * 2.5 * (azar(celda + 2.0) - 0.5)) / max(s, 0.001);
    q.y -= l * 0.6;
    vec4 col = nuevo(uv);
    if (s > 0.0 && abs(q.x) < 0.5 && abs(q.y) < 0.5) {
        vec4 v = viejo((celda + q + 0.5) / n);
        v.rgb *= 1.0 - 0.4 * l;
        col = v;
    } else if (t < 0.999) {
        col.rgb *= 0.7 + 0.3 * l;
    }
    return col;
}

// 21. Caleidoscopio: la imagen se pliega en un caleidoscopio que gira y se abre en el nuevo.
vec4 caleidoscopio(vec2 uv, float t) {
    float m = sin(t * PI);
    vec2 p = vec2((uv.x - 0.5) * aspecto, uv.y - 0.5);
    float r = length(p);
    float a = atan(p.y, p.x) + t * PI;
    float seg = PI / 4.0;
    a = abs(mod(a, 2.0 * seg) - seg);
    vec2 k = vec2(cos(a), sin(a)) * r;
    vec2 q = mix(uv, aTextura(k), smoothstep(0.0, 1.0, m));
    vec4 col = mix(viejo(q), nuevo(q), smoothstep(0.35, 0.65, t));
    col.rgb *= 1.0 + 0.15 * m;
    return col;
}

// 22. Luz: el fondo nuevo aparece primero por sus partes más claras y luego por las oscuras.
vec4 luz(vec2 uv, float t) {
    vec4 b = nuevo(uv);
    float l = luma(b.rgb);
    float umbral = 1.08 - t * 1.2;
    float x = l - umbral;
    vec4 col = mix(viejo(uv) * (1.0 - 0.35 * t), b, smoothstep(-0.04, 0.04, x));
    col.rgb += b.rgb * 1.2 * exp(-x * x * 900.0) * (1.0 - t);
    return col;
}

// 23. Neón: los contornos del fondo nuevo se encienden como tubos de neón y luego se rellena.
vec4 neon(vec2 uv, float t) {
    vec4 b = nuevo(uv);
    float borde = bordes(uv);
    float enciende = smoothstep(1.0 - t * 2.4, 1.05 - t * 2.4, borde);
    vec3 tono = normalize(b.rgb + 0.05) * 1.6;
    float relleno = smoothstep(0.45, 0.95, t + 0.12 * (fbm(uv * 6.0) - 0.5));
    vec3 col = viejo(uv).rgb * (1.0 - 0.65 * smoothstep(0.0, 0.3, t));
    col = mix(col, b.rgb, relleno);
    col += tono * enciende * borde * (1.0 - relleno * 0.85) * (0.85 + 0.15 * sin(t * 60.0));
    return vec4(col, 1.0);
}

float matiz(vec3 c) {
    float mx = max(c.r, max(c.g, c.b));
    float mn = min(c.r, min(c.g, c.b));
    float d = mx - mn;
    if (d < 0.0001) return 0.0;
    float h;
    if (mx == c.r) h = mod((c.g - c.b) / d, 6.0);
    else if (mx == c.g) h = (c.b - c.r) / d + 2.0;
    else h = (c.r - c.g) / d + 4.0;
    return h / 6.0;
}

// 24. Arcoíris: el fondo nuevo llega color por color, siguiendo el círculo de matices.
vec4 arcoiris(vec2 uv, float t) {
    vec4 b = nuevo(uv);
    float mx = max(b.r, max(b.g, b.b));
    float sat = mx > 0.0 ? (mx - min(b.r, min(b.g, b.b))) / mx : 0.0;
    float orden = fract(matiz(b.rgb) - fract(semilla * 0.01));
    // Lo gris va por su claridad, al final.
    orden = mix(0.85 + 0.15 * luma(b.rgb), orden * 0.85, smoothstep(0.08, 0.25, sat));
    float frente = t * 1.15 - 0.05;
    float x = frente - orden;
    vec4 col = mix(viejo(uv) * (1.0 - 0.3 * t), b, smoothstep(-0.03, 0.03, x));
    col.rgb += b.rgb * exp(-x * x * 1200.0) * 0.9 * (1.0 - t);
    return col;
}

// 25. Zoom: el viejo se acerca borroso hacia el centro y el nuevo llega desde lejos.
vec4 zoom(vec2 uv, float t) {
    float m = sin(t * PI);
    float cambio = smoothstep(0.4, 0.6, t);
    vec4 suma = vec4(0.0);
    for (int k = 0; k < 12; k++) {
        float f = 1.0 - m * 0.22 * float(k) / 11.0;
        vec2 q = 0.5 + (uv - 0.5) * f;
        suma += mix(viejo(escalar(q, 1.0 + 0.9 * t)), nuevo(escalar(q, 0.55 + 0.45 * t)), cambio);
    }
    vec4 col = suma / 12.0;
    col.rgb += vec3(1.0) * 0.25 * exp(-pow((t - 0.5) * 9.0, 2.0));
    return col;
}

// 26. Deslizar: el nuevo entra por la derecha con un rebote y empuja al viejo más despacio.
vec4 deslizar(vec2 uv, float t) {
    float c = 1.4;
    float e = 1.0 + (c + 1.0) * pow(t - 1.0, 3.0) + c * pow(t - 1.0, 2.0);
    float borde = 1.0 - e;
    if (uv.x >= borde) {
        vec4 col = nuevo(vec2(uv.x - borde, uv.y));
        col.rgb *= 1.0 - 0.35 * exp(-(uv.x - borde) * 40.0) * (1.0 - t);
        return col;
    }
    vec4 col = viejo(escalar(vec2(uv.x + e * 0.35, uv.y), 1.0 - 0.06 * t));
    col.rgb *= 1.0 - 0.55 * t;
    return col;
}

// 27. Cartas: una rejilla de cartas que se voltean en diagonal, como las del selector.
vec4 cartas(vec2 uv, float t) {
    vec2 n = vec2(floor(5.0 * aspecto + 0.5), 5.0);
    vec2 celda = floor(uv * n);
    vec2 f = fract(uv * n) - 0.5;
    float retraso = ((celda.x / n.x) + (celda.y / n.y)) * 0.3 + 0.05 * azar(celda);
    float l = clamp((t - retraso) / 0.4, 0.0, 1.0);
    l = l * l * (3.0 - 2.0 * l);
    float ancho = abs(cos(l * PI));
    float alto = 1.0 - 0.12 * sin(l * PI);
    vec2 q = vec2(f.x / max(ancho, 0.001), f.y / alto);
    // Quietas, las cartas se tocan; al voltearse se separan.
    float hueco = mix(0.5, 0.46, smoothstep(0.0, 0.25, sin(l * PI)));
    vec3 mesa = mix(vec3(0.02, 0.02, 0.04), vec3(0.08, 0.06, 0.12), uv.y);
    if (abs(q.x) > hueco || abs(q.y) > hueco) {
        return vec4(mesa, 1.0);
    }
    vec2 su = (celda + q + 0.5) / n;
    vec4 col = l < 0.5 ? viejo(su) : nuevo(su);
    col.rgb *= 0.5 + 0.5 * ancho;
    float filo = 1.0 - smoothstep(0.0, 0.015, hueco - max(abs(q.x), abs(q.y)));
    col.rgb += vec3(1.0, 0.85, 0.6) * filo * sin(l * PI) * 0.7;
    return col;
}

void main() {
    vec2 uv = qt_TexCoord0;
    float t = clamp(progreso, 0.0, 1.0);
    int e = int(efecto + 0.5);
    vec4 col;
    if (e == 1) col = prisma(uv, t);
    else if (e == 2) col = polvo(uv, t);
    else if (e == 3) col = boceto(uv, t);
    else if (e == 4) col = grieta(uv, t);
    else if (e == 5) col = barrido(uv, t);
    else if (e == 6) col = carta(uv, t);
    else if (e == 7) col = estrellas(uv, t);
    else if (e == 8) col = onda(uv, t);
    else if (e == 9) col = persianas(uv, t);
    else if (e == 10) col = panal(uv, t);
    else if (e == 11) col = pixeles(uv, t);
    else if (e == 12) col = remolino(uv, t);
    else if (e == 13) col = cubo(uv, t);
    else if (e == 14) col = pagina(uv, t);
    else if (e == 15) col = tinta(uv, t);
    else if (e == 16) col = fuego(uv, t);
    else if (e == 17) col = glitch(uv, t);
    else if (e == 18) col = diafragma(uv, t);
    else if (e == 19) col = lluvia(uv, t);
    else if (e == 20) col = cuadros(uv, t);
    else if (e == 21) col = caleidoscopio(uv, t);
    else if (e == 22) col = luz(uv, t);
    else if (e == 23) col = neon(uv, t);
    else if (e == 24) col = arcoiris(uv, t);
    else if (e == 25) col = zoom(uv, t);
    else if (e == 26) col = deslizar(uv, t);
    else if (e == 27) col = cartas(uv, t);
    else col = fundido(uv, t);
    // Los extremos exactos, sin restos de ningún efecto.
    if (t <= 0.0) col = viejo(uv);
    if (t >= 1.0) col = nuevo(uv);
    colorSalida = vec4(col.rgb, 1.0) * qt_Opacity;
}
