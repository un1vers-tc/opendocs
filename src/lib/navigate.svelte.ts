/** Opening a document of «Facturas y albaranes» from another section of the app. */
let wanted = $state<string | null>(null);

export function openInTab(documentId: string): void {
  wanted = documentId;
}

/** Read by the shell, to change the section. */
export const wantedDocument = () => wanted;

/** Read once by «Facturas y albaranes», which opens it. */
export function takeWantedDocument(): string | null {
  const id = wanted;
  wanted = null;
  return id;
}
