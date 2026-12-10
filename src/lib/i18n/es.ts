/** All user-facing strings (Spanish, Spain). Keep UI text out of components. */
export const es = {
  app: {
    name: "opendocx",
  },
  a11y: {
    skipToContent: "Saltar al contenido",
    close: "Cerrar aviso",
    notifications: "Avisos",
  },
  tabs: {
    label: "Secciones de opendocx",
    facturas: "Facturas y albaranes",
    editor: "Word y Excel",
    ajustes: "Ajustes",
  },
  theme: {
    toggle: "Tema oscuro",
    on: "Sí",
    off: "No",
    nowDark: "Tema oscuro activado",
    nowLight: "Tema claro activado",
  },
  facturas: {
    title: "Facturas y albaranes",
    newInvoice: "Nueva factura",
    intro: "Crea facturas, presupuestos y albaranes y guárdalos en Word o PDF.",
    comingSoon: "Todavía no se pueden crear facturas. Estará disponible en la próxima versión.",
  },
  editor: {
    title: "Word y Excel",
    intro: "El editor de documentos y la hoja de cálculo llegarán en una próxima versión.",
  },
  ajustes: {
    title: "Ajustes",
    appearance: "Apariencia",
    appearanceHelp: "Elige entre tema claro y tema oscuro.",
    legal: "Aviso sobre facturación",
    /** Mandatory notice (docs/COMPLIANCE.md §2). Do not reword. */
    verifactuNotice: "opendocx genera plantillas. Consulta con tu gestor su uso para facturar.",
    legalDetail:
      "Tú revisas y emites cada documento, y eres responsable de lo que emites. opendocx no envía nada a la Agencia Tributaria.",
    privacy: "Privacidad",
    privacyDetail:
      "Tus datos (clientes, facturas, NIF, IBAN) se guardan solo en este dispositivo. opendocx no recoge datos, no tiene publicidad y no se conecta a Internet.",
    about: "Acerca de",
    version: "Versión",
    license: "Licencia",
    licenseDetail: "Software libre, sin garantía. Puedes usarlo, estudiarlo, modificarlo y compartirlo.",
    copyright: "© 2026 autores de opendocx.",
    trademarks: "Word y Excel son marcas de Microsoft. opendocx no está afiliado a Microsoft.",
  },
} as const;
