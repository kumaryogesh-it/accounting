-- 0017_invoice_bill_inventory_links.sql
-- Milestone 2: Link invoice_lines & bill_lines to perpetual inventory items for automated COGS & stock receipts.

ALTER TABLE invoice_lines
    ADD COLUMN IF NOT EXISTS inventory_item_id UUID REFERENCES inventory_items(id) ON DELETE SET NULL;

ALTER TABLE bill_lines
    ADD COLUMN IF NOT EXISTS inventory_item_id UUID REFERENCES inventory_items(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_invoice_lines_inventory ON invoice_lines (inventory_item_id) WHERE inventory_item_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_bill_lines_inventory ON bill_lines (inventory_item_id) WHERE inventory_item_id IS NOT NULL;
