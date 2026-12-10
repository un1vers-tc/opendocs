-- opendocx schema v1 (docs/PLAN.md §4).
-- Synced tables carry: hlc (hybrid logical clock), local_seq (bumped on every
-- local write or applied remote change) and deleted (tombstone).
-- Synced tables have no foreign keys: rows can arrive in any order.

-- ---------------------------------------------------------------- local only
CREATE TABLE local_meta (
  key   TEXT PRIMARY KEY,
  value                                   -- device_id, seq, hlc
) WITHOUT ROWID;

CREATE TABLE device_settings (            -- theme, font_scale, pin_hash, output_dir, author_name, ai_*
  key        TEXT PRIMARY KEY,
  value_json TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE devices (                    -- paired devices (trust store)
  device_id     TEXT PRIMARY KEY,
  name          TEXT NOT NULL,
  platform      TEXT NOT NULL,
  tag           TEXT NOT NULL DEFAULT '',
  static_pubkey BLOB NOT NULL,
  paired_at     INTEGER NOT NULL,
  last_addrs    TEXT NOT NULL DEFAULT '[]',
  last_seen_at  INTEGER,
  revoked_at    INTEGER
) WITHOUT ROWID;

CREATE TABLE secrets (                    -- device private key, psk:<device_id>, ai_api_key
  name  TEXT PRIMARY KEY,
  value BLOB NOT NULL
) WITHOUT ROWID;

CREATE TABLE sync_state (
  peer_device_id    TEXT PRIMARY KEY,
  last_seq_received INTEGER NOT NULL DEFAULT 0,
  last_seq_acked    INTEGER NOT NULL DEFAULT 0,
  last_sync_at      INTEGER,
  last_error        TEXT
) WITHOUT ROWID;

CREATE TABLE sync_quarantine (            -- remote rows refused by the rules below
  id          INTEGER PRIMARY KEY,
  at          INTEGER NOT NULL,
  peer        TEXT NOT NULL,
  table_name  TEXT NOT NULL,
  row_json    TEXT NOT NULL,
  reason      TEXT NOT NULL,
  seen        INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE recent_docs (                -- "Word y Excel" recent files
  path      TEXT PRIMARY KEY,
  title     TEXT NOT NULL,
  kind      TEXT NOT NULL,
  opened_at INTEGER NOT NULL
) WITHOUT ROWID;

-- -------------------------------------------------------------------- synced
CREATE TABLE settings (                   -- issuer.*, tax.*, invoice.*, installation_id, device_registry
  key        TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  hlc        TEXT NOT NULL,
  local_seq  INTEGER NOT NULL,
  deleted    INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

CREATE TABLE clients (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  nif         TEXT,
  address     TEXT,
  postal_code TEXT,
  city        TEXT,
  province    TEXT,
  country     TEXT NOT NULL DEFAULT 'ES',
  email       TEXT,
  phone       TEXT,
  notes       TEXT,
  erased_at   INTEGER,                    -- GDPR erasure (sticky)
  hlc         TEXT NOT NULL,
  local_seq   INTEGER NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

CREATE TABLE catalogue_items (
  id               TEXT PRIMARY KEY,
  description      TEXT NOT NULL,
  unit             TEXT NOT NULL CHECK (unit IN ('m2', 'ml', 'h', 'ud')),
  unit_price_cents INTEGER NOT NULL,
  active           INTEGER NOT NULL DEFAULT 1,
  hlc              TEXT NOT NULL,
  local_seq        INTEGER NOT NULL,
  deleted          INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

CREATE TABLE documents (
  id                   TEXT PRIMARY KEY,
  kind                 TEXT NOT NULL CHECK (kind IN ('factura', 'rectificativa', 'presupuesto', 'albaran')),
  status               TEXT NOT NULL DEFAULT 'borrador' CHECK (status IN ('borrador', 'emitida')),
  series_code          TEXT,
  year                 INTEGER,
  number               INTEGER,
  display_number       TEXT,
  issue_date           TEXT,              -- YYYY-MM-DD
  operation_date       TEXT,
  due_date             TEXT,
  client_id            TEXT,
  client_snapshot_json TEXT,
  issuer_snapshot_json TEXT,
  iva_mode             TEXT NOT NULL DEFAULT 'general' CHECK (iva_mode IN ('general', 'reducido', 'isp')),
  iva_bp               INTEGER NOT NULL DEFAULT 2100 CHECK (iva_bp BETWEEN 0 AND 10000),
  irpf_bp              INTEGER NOT NULL DEFAULT 0 CHECK (irpf_bp BETWEEN 0 AND 10000),
  lines_json           TEXT NOT NULL DEFAULT '[]',
  base_cents           INTEGER NOT NULL DEFAULT 0,
  iva_cents            INTEGER NOT NULL DEFAULT 0,
  irpf_cents           INTEGER NOT NULL DEFAULT 0,
  total_cents          INTEGER NOT NULL DEFAULT 0,
  legal_text           TEXT NOT NULL DEFAULT '',
  notes                TEXT NOT NULL DEFAULT '',
  payment_status       TEXT NOT NULL DEFAULT 'pendiente' CHECK (payment_status IN ('pendiente', 'pagada')),
  paid_at              TEXT,
  rectifies_id         TEXT,
  rectification_reason TEXT,
  source_id            TEXT,              -- duplicated from / quote turned into invoice
  template_id          TEXT,
  ready_to_issue       INTEGER NOT NULL DEFAULT 0,
  archived             INTEGER NOT NULL DEFAULT 0,
  issued_at            INTEGER,
  issued_by_device     TEXT,
  content_hash         TEXT,
  hlc                  TEXT NOT NULL,
  local_seq            INTEGER NOT NULL,
  deleted              INTEGER NOT NULL DEFAULT 0,
  CHECK (status = 'borrador' OR (number IS NOT NULL AND display_number IS NOT NULL
         AND series_code IS NOT NULL AND year IS NOT NULL AND issue_date IS NOT NULL)),
  CHECK (kind <> 'rectificativa' OR status = 'borrador'
         OR (rectifies_id IS NOT NULL AND rectification_reason IS NOT NULL))
) WITHOUT ROWID;

-- Last guard against duplicated numbers.
CREATE UNIQUE INDEX documents_number ON documents (series_code, year, number) WHERE number IS NOT NULL;
CREATE INDEX documents_list ON documents (kind, status, issue_date);
CREATE INDEX documents_client ON documents (client_id);
CREATE INDEX documents_rectifies ON documents (rectifies_id) WHERE rectifies_id IS NOT NULL;

CREATE TABLE series_counters (            -- id = series_code:year
  id              TEXT PRIMARY KEY,
  series_code     TEXT NOT NULL,
  year            INTEGER NOT NULL,
  last_number     INTEGER NOT NULL DEFAULT 0,
  last_issue_date TEXT,
  hlc             TEXT NOT NULL,
  local_seq       INTEGER NOT NULL,
  UNIQUE (series_code, year)
) WITHOUT ROWID;

CREATE TABLE lease (                      -- the "talonario": single row id = 'fiscal'
  id            TEXT PRIMARY KEY CHECK (id = 'fiscal'),
  holder_device TEXT NOT NULL,
  epoch         INTEGER NOT NULL,
  series_suffix TEXT NOT NULL DEFAULT '',
  hlc           TEXT NOT NULL,
  local_seq     INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE templates (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  kind        TEXT NOT NULL CHECK (kind IN ('builtin', 'docx_import')),
  source_blob TEXT,
  tagged_blob TEXT,
  style_json  TEXT NOT NULL DEFAULT '{}',
  is_default  INTEGER NOT NULL DEFAULT 0,
  hlc         TEXT NOT NULL,
  local_seq   INTEGER NOT NULL,
  deleted     INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

CREATE TABLE blobs (                      -- bytes live in app_data/blobs/<hash>
  hash      TEXT PRIMARY KEY,
  mime      TEXT NOT NULL,
  size      INTEGER NOT NULL,
  local_seq INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE audit_log (
  id           TEXT PRIMARY KEY,
  at           INTEGER NOT NULL,
  device       TEXT NOT NULL,
  action       TEXT NOT NULL,
  entity_id    TEXT,
  details_json TEXT NOT NULL DEFAULT '{}',
  local_seq    INTEGER NOT NULL
) WITHOUT ROWID;

CREATE INDEX clients_seq ON clients (local_seq);
CREATE INDEX catalogue_items_seq ON catalogue_items (local_seq);
CREATE INDEX documents_seq ON documents (local_seq);
CREATE INDEX settings_seq ON settings (local_seq);
CREATE INDEX templates_seq ON templates (local_seq);
CREATE INDEX audit_log_seq ON audit_log (local_seq);

-- ------------------------------------------------------------- immutability
-- An issued invoice or corrective invoice is never edited or deleted. Only the
-- payment status, the paid date and the archive flag may change. Sync applies
-- remote rows through these same triggers.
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
  OR NEW.deleted IS NOT OLD.deleted
)
BEGIN
  SELECT RAISE(ABORT, 'issued_document_immutable');
END;

CREATE TRIGGER documents_issued_no_delete
BEFORE DELETE ON documents
WHEN OLD.status = 'emitida' AND OLD.kind IN ('factura', 'rectificativa')
BEGIN
  SELECT RAISE(ABORT, 'issued_document_immutable');
END;

-- A number, once given to any document (also quotes and delivery notes), never
-- changes and is never reused.
CREATE TRIGGER documents_number_frozen
BEFORE UPDATE ON documents
WHEN OLD.number IS NOT NULL AND (
     NEW.number IS NOT OLD.number
  OR NEW.series_code IS NOT OLD.series_code
  OR NEW.year IS NOT OLD.year
  OR NEW.display_number IS NOT OLD.display_number
  OR NEW.kind IS NOT OLD.kind
  OR NEW.status IS NOT OLD.status
)
BEGIN
  SELECT RAISE(ABORT, 'document_number_frozen');
END;

CREATE TRIGGER documents_numbered_no_delete
BEFORE DELETE ON documents
WHEN OLD.number IS NOT NULL
BEGIN
  SELECT RAISE(ABORT, 'document_number_frozen');
END;

-- Counters only move forward.
CREATE TRIGGER series_counters_forward_only
BEFORE UPDATE ON series_counters
WHEN NEW.last_number < OLD.last_number
  OR NEW.series_code IS NOT OLD.series_code
  OR NEW.year IS NOT OLD.year
BEGIN
  SELECT RAISE(ABORT, 'counter_cannot_go_back');
END;

CREATE TRIGGER series_counters_no_delete
BEFORE DELETE ON series_counters
BEGIN
  SELECT RAISE(ABORT, 'counter_cannot_go_back');
END;

-- The audit log is append-only.
CREATE TRIGGER audit_log_no_update
BEFORE UPDATE ON audit_log
BEGIN
  SELECT RAISE(ABORT, 'audit_log_append_only');
END;

CREATE TRIGGER audit_log_no_delete
BEFORE DELETE ON audit_log
BEGIN
  SELECT RAISE(ABORT, 'audit_log_append_only');
END;
