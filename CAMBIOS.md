# Cambios frente a Bloom 3.11.0 original

Versión modificada de [little-systems/bloom](https://github.com/little-systems/bloom), con la misma licencia GPL-3.0.

## 3.11.2
- **Finalizar tarea en el dock:** clic derecho en un icono → "Finalizar tarea". Cierra el programa a la fuerza, como el Administrador de tareas (no toca el Explorador ni procesos de Windows).

## 3.11.1
- **Botón para ir al escritorio:** una rayita casi invisible al final del dock que muestra el escritorio de golpe.
- **Pestaña Claude en el notch:**
  - Uso del límite de 5 horas y del semanal, con barra y hora de reinicio.
  - Qué está haciendo Claude Code y en qué proyecto.
  - Botón para actualizar al momento.
  - La lectura la hace Bloom: no gasta tokens.
- **Pestaña Sonido en el notch:** lista las salidas de audio y cambia la predeterminada con un toque.
- **Volumen y brillo en los bordes:** ahora esperan unos 0,45 s con el mouse en el borde antes de salir. Se ajusta con el ajuste `bloom-side-edge-delay`, en ms.
- **Actualizaciones:** salen de este repo (GitHub Releases) y no del original. Se buscan en Ajustes → Acerca de.
