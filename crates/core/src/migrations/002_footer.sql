-- The footer printed on an issued document is frozen with it, so a later
-- copy is identical to the one that was sent (RD 1619/2012 art. 19).
ALTER TABLE documents ADD COLUMN footer_text TEXT;

DROP TRIGGER documents_issued_no_update;
CREATE TRIGGER documents_issued_no_update
BEFORE UPDATE ON documents
WHEN OLD.status = 'emitida' AND OLD.kind IN ('factura', 'rectificativa') AND (
     NEW.id IS NOT OLD.id
  OR NEW.kind IS NOT OLD.kind
  OR NEW.status IS NOT OLD.status
  OR NEW.series_code IS NOT OLD.series_code
  OR NEW.year IS NOT OLD.year
  OR NEW.number IS NOT OLD.number
  OR NEW.display_number IS NOT OLD.display_number
  OR NEW.issue_date IS NOT OLD.issue_date
  OR NEW.operation_date IS NOT OLD.operation_date
  OR NEW.due_date IS NOT OLD.due_date
  OR NEW.client_id IS NOT OLD.client_id
  OR NEW.client_snapshot_json IS NOT OLD.client_snapshot_json
  OR NEW.issuer_snapshot_json IS NOT OLD.issuer_snapshot_json
  OR NEW.iva_mode IS NOT OLD.iva_mode
  OR NEW.iva_bp IS NOT OLD.iva_bp
  OR NEW.irpf_bp IS NOT OLD.irpf_bp
  OR NEW.lines_json IS NOT OLD.lines_json
  OR NEW.base_cents IS NOT OLD.base_cents
  OR NEW.iva_cents IS NOT OLD.iva_cents
  OR NEW.irpf_cents IS NOT OLD.irpf_cents
  OR NEW.total_cents IS NOT OLD.total_cents
  OR NEW.legal_text IS NOT OLD.legal_text
  OR NEW.notes IS NOT OLD.notes
  OR NEW.rectifies_id IS NOT OLD.rectifies_id
  OR NEW.rectification_reason IS NOT OLD.rectification_reason
  OR NEW.source_id IS NOT OLD.source_id
  OR NEW.template_id IS NOT OLD.template_id
  OR NEW.ready_to_issue IS NOT OLD.ready_to_issue
  OR NEW.issued_at IS NOT OLD.issued_at
  OR NEW.issued_by_device IS NOT OLD.issued_by_device
  OR NEW.content_hash IS NOT OLD.content_hash
  OR NEW.footer_text IS NOT OLD.footer_text
  OR NEW.deleted IS NOT OLD.deleted
)
BEGIN
  SELECT RAISE(ABORT, 'issued_document_immutable');
END;
