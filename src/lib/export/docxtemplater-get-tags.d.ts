/** Types for the tag lister of docxtemplater (shipped without its own types). */
declare module "docxtemplater/js/get-tags.js" {
  /** Nested tag names of a parsed file: `{ numero: {}, lineas: { descripcion: {} } }`. */
  const module: { getTags(postparsed: unknown[]): Record<string, unknown> };
  export default module;
}
