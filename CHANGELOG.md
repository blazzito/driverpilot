# Novedades de DriverPilot

Cada sección es una versión. La app muestra la suya al abrirse tras actualizar,
y `scripts/release.ps1` la publica como notas del release, en los dos idiomas.

## 0.2.1

- Comprobar un driver es mucho más rápido, sobre todo los de audio de Realtek,
  que podían quedarse minutos en ese paso.
- Si la comprobación de un driver pasa de 3 minutos, se salta y siguen los demás.
- Botón Omitir para dejar un driver sin instalar y seguir con el resto.
- Cancelar ahora también funciona mientras se comprueba un driver.
- Si Windows tarda mucho en instalar, la app lo avisa.

## 0.2.0

- Al abrirse, DriverPilot avisa si hay una versión nueva. Solo mira en GitHub;
  no descarga nada sin tu permiso. Se apaga en Ajustes.
- Actualiza desde la propia app: descarga la versión nueva, comprueba su firma,
  la instala y se vuelve a abrir.
- En Ajustes puedes buscar actualizaciones y ver las novedades.

Si tienes la 0.1.0, instala esta a mano. Las siguientes ya llegarán solas.

## 0.1.0

Primera versión pública, **de prueba**. Hasta ahora se ha usado en un solo PC,
así que deja activado el punto de restauración y actualiza pocos drivers a la vez.

- Busca drivers en Windows Update y en el Catalog de Microsoft, y los compara
  con los instalados. La primera búsqueda puede tardar más de 10 minutos.
- Instala solo lo que marcas, después de comprobar el origen, la firma y que
  Windows no vaya a cambiar ningún otro dispositivo.
- Antes de instalar crea un punto de restauración y respalda los drivers
  actuales. Desde el historial se puede volver al driver anterior.
- Si Windows Update está deshabilitado, lo activa solo con tu permiso y lo deja
  como estaba.
- Botón para reiniciar el PC cuando haga falta.
- Gráficos y audio HDMI de NVIDIA, firmware y BIOS vienen excluidos.

El instalador no está firmado: si Windows muestra un aviso, elige **Más
información → Ejecutar de todas formas**.
