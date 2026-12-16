# Diseño

Reproductor de música oscuro de tres columnas con barra de reproducción inferior.
Nombre de la app: **Onda**. Sin logos, nombres ni marcas de terceros.

## Referencia base

[francoborrelli/spotify-react-web-client](https://github.com/francoborrelli/spotify-react-web-client) (MIT).
Portar a Slint medidas, estados y estructura de sus estilos en `src/styles/*.scss` y
`src/components/Layout/index.tsx`. No copiar su fuente (`SpotifyMixUI`, propietaria), logos ni marca.
Si un valor de este documento choca con la referencia, manda este documento.

| Elemento | Valor | Fuente en la referencia |
|---|---|---|
| Barra lateral | colapsada 85 px; abierta 22 % (mín. 280 px, máx. 28 %) | Layout/index.tsx, styles/Navbar.scss |
| Panel derecho | 25 % (23–30 %) | Layout/index.tsx |
| Búsqueda | fondo #1F1F1F, padding 11 × 16 px, radio 30 px | styles/Navbar.scss |
| Acceso rápido | alto 48 px, gap 8 px, fondo blanco 10 %, hover 20 % | styles/home.scss |
| Grilla de tarjetas | auto-fill, mín. 200 px, gap 24 px | styles/home.scss |
| Play en tarjeta | opacidad 0 → 1 en hover | styles/home.scss |
| Barra de reproducción | play 32 px blanco, escala 1.1 en hover; portada 56 px; progreso 4 px | styles/PlayingBar.scss |
| Volumen | pista #696969; hover acento | styles/PlayingBar.scss |
| Tipografía | título 14 px 700; artista 12–13 px #B3B3B3; encabezados 24–32 px 700 | styles/home.scss, styles/PlayingBar.scss |
| Chips | estilos en `.chip` | src/App.scss |
| Pantalla completa | por medir | styles/nowPlaying.scss, styles/FullScreen.scss |

Móvil: mapa de pantallas en `mobilePlayer.tsx` de la referencia y en
[wermisek/SpotifyCloneFlutter](https://github.com/wermisek/SpotifyCloneFlutter) (MIT).

## Layout (escritorio, ventana mínima 800 × 600)

```
┌──────────────────────────────────────────────────────────────────────┐
│ Barra superior (56 px)                                               │
│ [⋯] [‹] [›]   [⌂] [🔍 Buscar canciones, artistas o álbumes ]   [—][□][×] │
├────┬───────────────────────────────────────────┬─────────────────────┤
│Bib.│ Centro                                    │ Panel "Reproduciendo"│
│85px│ chips: Todo · Canciones · Álbumes · Artistas │ 280–420 px          │
│    │ grilla 2 col. de accesos rápidos (8 items)│ título de la lista  │
│ ▥  │                                           │ portada grande      │
│ +  │ "Recientes"              Mostrar todo     │ canción  ✓          │
│ ♥  │ tarjetas de 200 px mín., gap 24 px    │ artista             │
│ ▢  │                                           │ tarjeta "Letra"     │
│ ▢  │                                           │                     │
├────┴───────────────────────────────────────────┴─────────────────────┤
│ Barra de reproducción (72 px)                                        │
│ [portada] canción/artista   [⤮][⏮][⏯][⏭][↻]           [cola][🔊━━][⛶] │
│                             0:45 ━━━━━━━━━━━○──── -2:18              │
└──────────────────────────────────────────────────────────────────────┘
```

- Fondo de la ventana negro. Las tres columnas son paneles redondeados con 8 px de separación.
- Barra lateral colapsada: ícono Biblioteca, botón Crear lista, "Me gusta" (degradado violeta-azul
  con corazón blanco) y miniaturas de listas 48 × 48.
- Centro con degradado sutil arriba (color de la portada principal a `superficie`), scroll vertical.
- Acceso rápido: portada 48 × 48 a la izquierda + título en negrita, 2 líneas máx. con elipsis.
  Fondo blanco al 10 %; hover al 20 % y botón play verde a la derecha.
- Tarjetas "Recientes": portada cuadrada redondeada 8 px, título y subtítulo debajo.
- Panel derecho: portada cuadrada a todo el ancho, título 24 px negrita, artista en secundario,
  check verde si está en "Me gusta". Tarjeta "Letra" solo si existe letra.
- Barra de reproducción: botón play/pausa círculo blanco 32 px con ícono negro.
  Íconos activos (aleatorio, repetir) en acento con punto debajo.

## Responsivo

- Ancho < 950 px: se oculta el panel derecho.
- Android (vertical): una columna; barra lateral pasa a barra inferior de pestañas
  (Inicio, Buscar, Biblioteca); minirreproductor encima de las pestañas.

## Tokens

| Token | Valor |
|---|---|
| fondo | #000000 |
| superficie | #121212 |
| superficie-elevada | #1F1F1F |
| hover | #2A2A2A |
| chip | #2A2A2A |
| chip-activo | #FFFFFF (texto #000000) |
| texto | #FFFFFF |
| texto-secundario | #B3B3B3 |
| acento | #1DB954 |
| hover-blanco | blanco 10 % |
| radio-panel | 10 px |
| radio-tarjeta | 8 px |
| radio-fila | 6 px |
| radio-chip | 999 px |

Tipografía: Inter (OFL) embebida. Títulos 24 px 700, cuerpo 14 px 400, secundario 13 px.
Íconos: Lucide (ISC), SVG de línea, 20–24 px, color `texto-secundario`; hover `texto`.

## Textos de interfaz

Español, sentence case, sin segunda persona, sin signos de exclamación.

| Elemento | Texto |
|---|---|
| Búsqueda (placeholder) | Buscar canciones, artistas o álbumes |
| Chips | Todo, Canciones, Álbumes, Artistas |
| Sección | Recientes |
| Enlace | Mostrar todo |
| Tooltips | Inicio, Atrás, Adelante, Biblioteca, Crear lista, Reproducir, Pausar, Anterior, Siguiente, Aleatorio, Repetir, Cola, Silenciar, Pantalla completa |
| Lista especial | Me gusta |
| Tarjeta de letra | Letra |
