<p align="center">
  <img src="art/frames.png" width="735" alt="Los 44 marcos, cada uno alrededor de una foto redonda">
</p>

# Norbanner Frames

Marcos redondos animados para tu foto y tu logo en la barra de Norbanner. Finos,
perfectamente redondos y dibujados por la tarjeta gráfica.

[Read it in English](README.md)

## Los 44 marcos

| | |
| --- | --- |
| **Joyas** | Titanio, Oro, Perla, Diamantes, Ópalo, Cronógrafo, Carbono, Obsidiana |
| **Luz** | Neón, Cometa, Eclipse, Órbitas, Aurora, Holográfico, Seda |
| **Materia** | Cristal, Plasma, Lava, Océano, Galaxia |
| **Cine** | Código, Duelo, Runas, Conjuro, Reactor, Horizonte, Hiperespacio, Película, Rejilla, Sangre noble |
| **Juegos** | Serpiente, Bloques, Escudo, Vida y maná, Portales, Ciudad cromo, Cubos, Ritmo, Legendario, Turbo |
| **Anime** | Aura, Sello mágico, Pétalos, Marea |

Todos son dibujos originales. Recuerdan a un tipo de película o de juego, pero no
llevan logos ni personajes de nadie.

## Cómo se usa

Ábrelo y aparece su panel, con tu propia foto en cada marco:

- **Foto** y **Logo** tienen cada uno su marco, o ninguno.
- **Movimiento**: quieto, lento, normal o rápido.
- Las flechas pasan de un marco a otro y `Esc` cierra el panel.

Lo que eliges se ve al momento en la barra. Para volver a abrir el panel, abre
*Norbanner Frames* desde el lanzador o pulsa *Abrir* en *Configuración → Plugins*.

El panel lleva los colores y la letra de tu Norbanner, y habla sus ocho idiomas.

## Qué gasta de tu equipo

Es un programa aparte, así que nunca frena a Norbanner. Dibuja 30 veces por
segundo y solo los cuadritos donde están los marcos. No dibuja nada mientras la
barra no se ve, con un juego o una película a pantalla completa, ni con la pantalla
apagada o bloqueada. Con el ahorro de batería activado, o las animaciones de
Windows apagadas, los marcos se quedan quietos.

No envía nada por internet. Lee la foto de tu cuenta y el logo que elegiste en
Norbanner para mostrarlos en el panel. Sus ajustes están en
`%APPDATA%\Norbanner\plugins\frames.json`.

## Instalar

Necesita **Norbanner 0.2.47 o más nuevo**, y Windows 10 u 11 de 64 bits.

En Norbanner: *Configuración → Plugins → Norbanner Frames → Instalar*. Deja
activado *Abrir con Norbanner* para tener siempre tus marcos. Nunca necesita
permisos de administrador. Al quitarlo, la barra vuelve a ser como era.

## Compilar

```powershell
cd plugins\frames
cargo test
cargo build --release
```

Está escrito en Rust. Cada marco es un pequeño programa para la tarjeta gráfica, en
[`shaders`](shaders). Los primeros dibujos son una página,
[`source/prototype.html`](source/prototype.html), y
[`source/pictures.mjs`](source/pictures.mjs) hace el icono y la imagen de arriba.

## Licencia

El código y los marcos están bajo la [licencia MIT](../../LICENSE). La letra, Rubik,
está bajo la [SIL Open Font License](art/fonts/OFL-Rubik.txt), y los Material
Symbols de Google, bajo la
[licencia Apache](art/fonts/LICENSE-MaterialSymbols.txt).
