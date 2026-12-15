CREATE TABLE guest_refund_transfer_proofs (
  refund_event_id UUID PRIMARY KEY REFERENCES guest_transaction_status_events(id) ON DELETE CASCADE,
  content_type TEXT NOT NULL CHECK (content_type IN ('image/jpeg','image/png','image/webp')),
  image BYTEA NOT NULL CHECK (octet_length(image) BETWEEN 1 AND 5242880)
);
