interface UserAgentData {
  getHighEntropyValues(hints: string[]): Promise<{ platformVersion?: string }>;
}

/** Marca la página si Windows dibuja Mica detrás (Windows 11: versión de
    plataforma 13 o más). En Windows 10 la ventana es transparente sin efecto,
    y el fondo debe quedar sólido. */
export async function detectMica(): Promise<void> {
  const data = (navigator as Navigator & { userAgentData?: UserAgentData }).userAgentData;
  const version = (await data?.getHighEntropyValues(["platformVersion"]))?.platformVersion;
  if (Number.parseInt(version ?? "0", 10) >= 13) document.documentElement.dataset.mica = "";
}
