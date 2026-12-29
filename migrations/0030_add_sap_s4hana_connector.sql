-- 0030_add_sap_s4hana_connector.sql
-- Adds SAP S/4HANA Cloud Finance (`sap_s4hana`) as a first-class ERP integration alongside
-- SAP Business One Service Layer (`sap_business_one`) across 17 supported platforms.

ALTER TABLE integrations
    DROP CONSTRAINT IF EXISTS integrations_provider_check;

ALTER TABLE integrations
    ADD CONSTRAINT integrations_provider_check CHECK (provider IN (
        'quickbooks_online',
        'xero',
        'datev',
        'zoho_books',
        'sage',
        'exact_online',
        'freshbooks',
        'wave',
        'dynamics_365',
        'odoo',
        'sap_business_one',
        'sap_s4hana',
        'afas',
        'netsuite',
        'myob',
        'freeagent',
        'tally_prime'
    ));
